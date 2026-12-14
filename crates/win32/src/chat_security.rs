//! Platform crypto and Windows Credential Manager for the native chat client.

use std::ffi::c_void;
use std::sync::Mutex;
use windows::Win32::Security::{Credentials::*, Cryptography::*};
use windows::core::{HRESULT, PCWSTR, PWSTR};

use crate::error::{Error, Result};

const CHUNK: usize = 2_000;
const MAX_CHUNKS: usize = 16;
static VAULT: Mutex<()> = Mutex::new(());

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_blob(target: &str) -> Result<Option<Vec<u8>>> {
    let target = wide(target);
    let mut raw = std::ptr::null_mut();
    // SAFETY: The name is NUL-terminated. Credential Manager owns the returned buffer until CredFree.
    unsafe {
        match CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut raw) {
            Err(e) if e.code() == HRESULT::from_win32(1168) => return Ok(None),
            Err(e) => return Err(e.into()),
            Ok(()) => {}
        }
        if raw.is_null() {
            return Err(Error::InvalidArgument);
        }
        let item = &*raw;
        let bytes = if item.CredentialBlobSize == 0 || item.CredentialBlob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(item.CredentialBlob, item.CredentialBlobSize as usize)
                .to_vec()
        };
        CredFree(raw.cast());
        Ok(Some(bytes))
    }
}

fn write_blob(target: &str, bytes: &[u8]) -> Result<()> {
    let mut target = wide(target);
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: All pointers are to buffers live until CredWriteW returns.
    unsafe {
        CredWriteW(&credential, 0)?;
    }
    Ok(())
}

fn manifest(target: &str) -> Result<Option<(u8, usize)>> {
    let Some(bytes) = read_blob(target)? else {
        return Ok(None);
    };
    match bytes.as_slice() {
        [slot @ 0..=1, count @ 1..=16] => Ok(Some((*slot, usize::from(*count)))),
        _ => Err(Error::InvalidArgument),
    }
}

pub fn read_secret(target: &str) -> Result<Option<Vec<u8>>> {
    let _guard = VAULT.lock().unwrap_or_else(|e| e.into_inner());
    let Some((slot, count)) = manifest(target)? else {
        return Ok(None);
    };
    let mut secret = Vec::new();
    for index in 0..count {
        secret
            .extend(read_blob(&format!("{target}/{slot}/{index}"))?.ok_or(Error::InvalidArgument)?);
    }
    Ok(Some(secret))
}

/// Credentials can exceed the generic credential size limit. Stage the new records in the
/// other slot, then switch the manifest with a single write so an interrupted refresh is safe.
/// The caller serializes reads and writes.
pub fn write_secret(target: &str, bytes: &[u8]) -> Result<()> {
    let _guard = VAULT.lock().unwrap_or_else(|e| e.into_inner());
    let count = bytes.len().div_ceil(CHUNK);
    if !(1..=MAX_CHUNKS).contains(&count) {
        return Err(Error::InvalidArgument);
    }
    let old = manifest(target)?;
    let slot = old.map_or(0, |(previous, _)| 1 - previous);
    for (index, chunk) in bytes.chunks(CHUNK).enumerate() {
        write_blob(&format!("{target}/{slot}/{index}"), chunk)?;
    }
    write_blob(target, &[slot, count as u8])?;
    if let Some((previous, count)) = old {
        for index in 0..count {
            let name = wide(&format!("{target}/{previous}/{index}"));
            // SAFETY: The target name is NUL-terminated and lives for the call.
            unsafe {
                let _ = CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None);
            }
        }
    }
    Ok(())
}

pub fn random(bytes: &mut [u8]) -> Result<()> {
    // SAFETY: BCryptGenRandom writes to the supplied slice and retains no pointers.
    unsafe {
        BCryptGenRandom(None, bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok()?;
    }
    Ok(())
}

struct Algorithm(BCRYPT_ALG_HANDLE);

impl Algorithm {
    fn open(name: PCWSTR) -> Result<Self> {
        let mut handle = BCRYPT_ALG_HANDLE::default();
        // SAFETY: The name is a CNG constant and the out pointer is valid.
        unsafe {
            BCryptOpenAlgorithmProvider(&mut handle, name, PCWSTR::null(), Default::default())
                .ok()?;
        }
        Ok(Self(handle))
    }
}

impl Drop for Algorithm {
    fn drop(&mut self) {
        // SAFETY: This handle was opened by BCryptOpenAlgorithmProvider.
        unsafe {
            let _ = BCryptCloseAlgorithmProvider(self.0, 0);
        }
    }
}

pub fn sha256(bytes: &[u8]) -> Result<[u8; 32]> {
    let provider = Algorithm::open(BCRYPT_SHA256_ALGORITHM)?;
    let mut digest = [0; 32];
    // SAFETY: Both slices are live for the one-shot hash.
    unsafe {
        BCryptHash(provider.0, None, bytes, &mut digest).ok()?;
    }
    Ok(digest)
}

/// Verify an RS256 signature using a JWK's big-endian modulus and exponent.
pub fn verify_rs256(modulus: &[u8], exponent: &[u8], data: &[u8], signature: &[u8]) -> Result<()> {
    if !(256..=1024).contains(&modulus.len()) || !(1..=8).contains(&exponent.len()) {
        return Err(Error::InvalidArgument);
    }
    let digest = sha256(data)?;
    let provider = Algorithm::open(BCRYPT_RSA_ALGORITHM)?;
    let mut blob = Vec::new();
    for word in [
        BCRYPT_RSAPUBLIC_MAGIC.0,
        (modulus.len() * 8) as u32,
        exponent.len() as u32,
        modulus.len() as u32,
        0,
        0,
    ] {
        blob.extend_from_slice(&word.to_le_bytes());
    }
    blob.extend_from_slice(exponent);
    blob.extend_from_slice(modulus);
    let mut key = BCRYPT_KEY_HANDLE::default();
    let padding = BCRYPT_PKCS1_PADDING_INFO {
        pszAlgId: BCRYPT_SHA256_ALGORITHM,
    };
    // SAFETY: The key blob and padding match CNG's documented RSA public key and PKCS1 layouts.
    unsafe {
        BCryptImportKeyPair(provider.0, None, BCRYPT_RSAPUBLIC_BLOB, &mut key, &blob, 0).ok()?;
        let checked = BCryptVerifySignature(
            key,
            Some((&padding as *const BCRYPT_PKCS1_PADDING_INFO).cast::<c_void>()),
            &digest,
            signature,
            BCRYPT_PAD_PKCS1,
        );
        let _ = BCryptDestroyKey(key);
        checked.ok()?;
    }
    Ok(())
}
