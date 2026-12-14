//! Windows Hex dictation control. The transcript comes back on stdout, never through paste.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static OWNER: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn run(args: &[&str]) -> Result<Output, String> {
    let binary = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|dir| dir.join("hex/bin/hex.com"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("hex.com"));
    Command::new(binary)
        .args(args)
        .stdin(Stdio::null())
        .creation_flags(super::NO_CONSOLE)
        .output()
        .map_err(|_| "Hex is unavailable. Open Hex before starting dictation.".into())
}

fn error(output: &Output) -> String {
    if output.status.code() == Some(3) {
        "Hex is not running. Open Hex and try again.".into()
    } else {
        "Hex could not complete dictation. Your draft is still available.".into()
    }
}

pub(super) fn start(token: &Arc<AtomicBool>) -> Result<(), String> {
    let mut owner = OWNER.lock().unwrap_or_else(|e| e.into_inner());
    if token.load(Ordering::Relaxed) {
        return Err("Dictation cancelled.".into());
    }
    if owner.is_some() {
        return Err("A Rune dictation is already in progress.".into());
    }
    let output = run(&["dictation", "start", "--raw", "--json"])?;
    if !output.status.success() {
        return Err(error(&output));
    }
    started_recording(&output.stdout)?;
    *owner = Some(token.clone());
    Ok(())
}

fn started_recording(reply: &[u8]) -> Result<(), String> {
    let invalid = "Hex did not report a recording. Check Hex before trying again.";
    let value: serde_json::Value = serde_json::from_slice(reply).map_err(|_| invalid)?;
    match (value["status"].as_str(), value["changed"].as_bool()) {
        (Some("done"), Some(true)) => Ok(()),
        (Some("done"), Some(false)) | (Some("unchanged"), _) => {
            Err("Hex already has a recording. Finish it in Hex first.".into())
        }
        _ => Err(invalid.into()),
    }
}

pub(super) fn stop(token: &Arc<AtomicBool>) -> Result<String, String> {
    let mut owner = OWNER.lock().unwrap_or_else(|e| e.into_inner());
    if !owner
        .as_ref()
        .is_some_and(|active| Arc::ptr_eq(active, token))
    {
        return Err("Rune no longer has an active Hex recording.".into());
    }
    *owner = None;
    let output = run(&["dictation", "stop", "--print"])?;
    if output.status.code() == Some(4) {
        return Err("No speech was detected.".into());
    }
    if !output.status.success() {
        return Err(error(&output));
    }
    let text =
        String::from_utf8(output.stdout).map_err(|_| "Hex returned an unreadable transcript.")?;
    if text.trim().is_empty() {
        return Err("No speech was detected.".into());
    }
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}

pub(super) fn cancel(token: &Arc<AtomicBool>) {
    let mut owner = OWNER.lock().unwrap_or_else(|e| e.into_inner());
    if owner
        .as_ref()
        .is_some_and(|active| Arc::ptr_eq(active, token))
    {
        let _ = run(&["dictation", "cancel"]);
        *owner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::started_recording;

    #[test]
    fn only_a_new_hex_recording_can_be_owned_by_rune() {
        assert!(started_recording(br#"{"version":6,"status":"done","changed":true}"#).is_ok());
        assert!(started_recording(br#"{"version":6,"status":"done","changed":false}"#).is_err());
        assert!(started_recording(br#"{"version":6,"status":"unchanged"}"#).is_err());
        assert!(started_recording(br#"{"version":6,"status":"error"}"#).is_err());
    }
}
