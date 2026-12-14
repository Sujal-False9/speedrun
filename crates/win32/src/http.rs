//! Minimal native HTTPS/HTTP client built on WinHTTP (zero external crates).

use std::ffi::c_void;

use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WinHttpSetOption, WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
};
use windows::core::PCWSTR;

use crate::error::{Error, Result};

/// Result of a synchronous HTTP(S) request.
#[derive(Clone, Debug)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: handle was returned by WinHttpOpen / WinHttpConnect / WinHttpOpenRequest.
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn parse_url(url: &str) -> Result<(bool, String, u16, String)> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(Error::BlockedUrl);
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return Err(Error::InvalidUrl);
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => {
            let port = p.parse::<u16>().map_err(|_| Error::InvalidUrl)?;
            (h.to_string(), port)
        }
        None => (authority.to_string(), if secure { 443 } else { 80 }),
    };
    if host.is_empty() {
        return Err(Error::InvalidUrl);
    }
    Ok((secure, host, port, path.to_string()))
}

/// Sends a synchronous HTTP/HTTPS request using Windows WinHTTP. Call on a worker thread.
pub fn http_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> Result<HttpResponse> {
    let mut out = Vec::new();
    let status = request(method, url, headers, body, false, |_, bytes| {
        out.extend_from_slice(bytes);
        true
    })?;
    Ok(HttpResponse { status, body: out })
}

/// Streams bytes to a blocking worker. Returning false stops reading. Redirects are disabled
/// because callers use this for credentials and supply the destination explicitly.
pub fn http_stream(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    receive: impl FnMut(u16, &[u8]) -> bool,
) -> Result<u16> {
    if !url.starts_with("https://") { return Err(Error::BlockedUrl); }
    request(method, url, headers, body, true, receive)
}

fn request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    no_redirects: bool,
    mut receive: impl FnMut(u16, &[u8]) -> bool,
) -> Result<u16> {
    let (secure, host, port, path) = parse_url(url)?;
    let agent = wide("RaycastRune/1.0");
    let host_w = wide(&host);
    let method_w = wide(method);
    let path_w = wide(&path);

    // SAFETY: WinHTTP handles are checked for null and closed by `Handle::drop`.
    unsafe {
        let session = Handle(WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err(Error::from(windows::core::Error::from_thread()));
        }
        let _ = WinHttpSetTimeouts(session.0, 8_000, 8_000, 10_000, 15_000);

        let connect = Handle(WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), port, 0));
        if connect.0.is_null() {
            return Err(Error::from(windows::core::Error::from_thread()));
        }

        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let req = Handle(WinHttpOpenRequest(
            connect.0,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null_mut(),
            flags,
        ));
        if req.0.is_null() {
            return Err(Error::from(windows::core::Error::from_thread()));
        }
        if no_redirects {
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
            WinHttpSetOption(Some(req.0.cast_const()), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy))?;
        }

        if !headers.is_empty() {
            let mut joined = String::new();
            for (k, v) in headers {
                joined.push_str(k);
                joined.push_str(": ");
                joined.push_str(v);
                joined.push_str("\r\n");
            }
            let hdr_w = wide(&joined);
            WinHttpAddRequestHeaders(
                req.0,
                &hdr_w[..hdr_w.len() - 1],
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            )?;
        }

        let (ptr, len) = match body {
            Some(b) if !b.is_empty() => (Some(b.as_ptr() as *const c_void), b.len() as u32),
            _ => (None, 0),
        };
        WinHttpSendRequest(req.0, None, ptr, len, len, 0)?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut())?;

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32) as *mut c_void),
            &mut status_len,
            std::ptr::null_mut(),
        )?;

        let status = status as u16;
        let mut buf = [0u8; 8192];
        loop {
            let mut available = 0;
            WinHttpQueryDataAvailable(req.0, &mut available)?;
            if available == 0 { break; }
            let mut read: u32 = 0;
            WinHttpReadData(req.0, buf.as_mut_ptr().cast(), available.min(buf.len() as u32), &mut read)?;
            if read == 0 || !receive(status, &buf[..read as usize]) {
                break;
            }
        }

        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_https_and_http_urls() {
        assert_eq!(
            parse_url("https://api.spotify.com/v1/me/player?market=US").unwrap(),
            (true, "api.spotify.com".into(), 443, "/v1/me/player?market=US".into())
        );
        assert_eq!(
            parse_url("http://127.0.0.1:27182/callback").unwrap(),
            (false, "127.0.0.1".into(), 27182, "/callback".into())
        );
        assert!(parse_url("ftp://example.com/a").is_err());
    }
}
