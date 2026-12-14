//! Native ACP client. Rune only provides the chat UI and declines permission requests.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const AUTH_REQUIRED: i64 = -32000;
pub(super) const SIGN_IN_REQUIRED: &str =
    "Antigravity needs browser sign-in. Choose Continue with Google, then retry.";

struct Server {
    child: Child,
    input: ChildStdin,
    output: Receiver<Value>,
    cwd: PathBuf,
    next: u64,
}

impl Server {
    fn start() -> Result<Self, String> {
        let cwd = app_core::store::data_path("ask-ai-antigravity")
            .ok_or("Rune's chat directory is unavailable.")?;
        std::fs::create_dir_all(&cwd)
            .map_err(|_| "Could not create the Antigravity chat directory.")?;
        let installed = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|path| path.join("agy/bin/agy.exe"))
            .filter(|path| path.is_file());
        let binary = installed.unwrap_or_else(|| PathBuf::from("agy.exe"));
        let mut child = Command::new(binary)
            .args([
                "acp",
                "--stdio",
                "--sandbox",
                "--disable-telemetry",
                "--include-default-customizations=false",
            ])
            .current_dir(&cwd)
            .env_remove("GEMINI_API_KEY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(super::NO_CONSOLE)
            .spawn()
            .map_err(|_| "Antigravity could not start. Check that agy is installed.")?;
        let Some(input) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Could not attach Antigravity input.".into());
        };
        let Some(output) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Could not attach Antigravity output.".into());
        };
        let (send, output_channel) = mpsc::sync_channel(128);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                let mut line = Vec::new();
                let Ok(count) =
                    std::io::Read::take(&mut reader, 2 * 1024 * 1024).read_until(b'\n', &mut line)
                else {
                    break;
                };
                if count == 0 || line.last() != Some(&b'\n') {
                    break;
                }
                if let Ok(value) = serde_json::from_slice(&line)
                    && send.send(value).is_err()
                {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            output: output_channel,
            cwd,
            next: 0,
        })
    }

    fn write(&mut self, value: Value) -> Result<(), String> {
        serde_json::to_writer(&mut self.input, &value)
            .map_err(|_| "Could not send an Antigravity request.")?;
        self.input
            .write_all(b"\n")
            .and_then(|()| self.input.flush())
            .map_err(|_| "Antigravity disconnected.".into())
    }

    fn call(
        &mut self,
        method: &str,
        params: Value,
        stop: &AtomicBool,
        session: Option<&str>,
        mut update: impl FnMut(&Value),
    ) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        self.write(json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params}))?;
        let deadline = Instant::now()
            + Duration::from_secs(if method == "session/prompt" { 600 } else { 180 });
        let mut cancelled_at = None;
        loop {
            if stop.load(Ordering::Relaxed) && cancelled_at.is_none() {
                let Some(session) = session else {
                    return Err("Cancelled.".into());
                };
                self.write(json!({"jsonrpc":"2.0", "method":"session/cancel", "params":{"sessionId":session}}))?;
                cancelled_at = Some(Instant::now());
            }
            if cancelled_at.is_some_and(|since| since.elapsed() > Duration::from_secs(2)) {
                return Err("Reply cancelled.".into());
            }
            if Instant::now() >= deadline {
                return Err("Antigravity timed out. Retry when ready.".into());
            }
            let message = match self.output.recv_timeout(Duration::from_millis(80)) {
                Ok(message) => message,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("Antigravity disconnected. Retry when ready.".into());
                }
            };
            if let Some(method) = message["method"].as_str() {
                if let Some(request_id) = message.get("id") {
                    let answer = if method == "session/request_permission" {
                        json!({"jsonrpc":"2.0", "id":request_id, "result":{"outcome":{"outcome":"cancelled"}}})
                    } else {
                        json!({"jsonrpc":"2.0", "id":request_id, "error":{"code":-32601,"message":"Rune does not provide this tool."}})
                    };
                    self.write(answer)?;
                } else if method == "session/update"
                    && cancelled_at.is_none()
                    && session.is_some()
                    && message["params"]["sessionId"].as_str() == session
                {
                    update(&message["params"]["update"]);
                }
                continue;
            }
            if message["id"] != id {
                continue;
            }
            if cancelled_at.is_some() {
                return Err("Reply cancelled.".into());
            }
            if let Some(error) = message.get("error") {
                return Err(match error["code"].as_i64() {
                    Some(AUTH_REQUIRED) => SIGN_IN_REQUIRED.into(),
                    Some(-32002) => "Antigravity could not find this saved session. Start a new thread to continue.".into(),
                    code => {
                        let detail = error["message"].as_str().unwrap_or("Antigravity declined the request.");
                        let hint = detail.to_ascii_lowercase();
                        if hint.contains("quota") || hint.contains("rate limit") || code == Some(429) {
                            "Antigravity usage limit reached. Retry when your plan has capacity.".into()
                        } else {
                            format!("Antigravity could not complete the request{}.", code.map_or(String::new(), |code| format!(" (error {code})")))
                        }
                    }
                });
            }
            return message
                .get("result")
                .cloned()
                .ok_or_else(|| "Antigravity returned an invalid result.".into());
        }
    }

    fn initialize(&mut self, stop: &AtomicBool) -> Result<Value, String> {
        self.call("initialize", json!({"protocolVersion":1, "clientCapabilities":{},
            "clientInfo":{"name":"raycast-rune", "title":"Raycast Rune", "version":env!("CARGO_PKG_VERSION")}}),
            stop, None, |_| {})
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "uses the signed-in local Antigravity subscription"]
    fn live_two_turn_session() {
        let stop = AtomicBool::new(false);
        let mut session = None;
        let mut first = String::new();
        respond(None, "This is a chat connectivity test. Remember the code PINE-743. Reply with only that code.",
            &stop, |id| session = Some(id), |delta| first.push_str(delta)).unwrap();
        assert!(first.contains("PINE-743"));
        assert!(session.is_some());
        let mut second = String::new();
        respond(
            session,
            "Reply with only the code I asked you to remember in the previous message.",
            &stop,
            |_| panic!("follow-up unexpectedly allocated a new session"),
            |delta| second.push_str(delta),
        )
        .unwrap();
        assert!(second.contains("PINE-743"));
    }
}

pub(super) fn sign_in(stop: &AtomicBool) -> Result<(), String> {
    let mut server = Server::start()?;
    let init = server.initialize(stop)?;
    if !init["authMethods"]
        .as_array()
        .is_some_and(|methods| methods.iter().any(|m| m["id"] == "oauth-personal"))
    {
        return Err("This Antigravity version did not offer browser sign-in.".into());
    }
    server.call(
        "authenticate",
        json!({"methodId":"oauth-personal"}),
        stop,
        None,
        |_| {},
    )?;
    Ok(())
}

pub(super) fn respond(
    session: Option<String>,
    prompt: &str,
    stop: &AtomicBool,
    session_created: impl FnOnce(String),
    mut text: impl FnMut(&str),
) -> Result<(), String> {
    let mut server = Server::start()?;
    let init = server.initialize(stop)?;
    let cwd = server.cwd.clone();
    let id = if let Some(id) = session {
        if init["agentCapabilities"]["loadSession"] != true {
            return Err("This Antigravity version cannot resume saved sessions.".into());
        }
        server.call(
            "session/load",
            json!({"cwd":cwd, "mcpServers":[], "sessionId":id}),
            stop,
            None,
            |_| {},
        )?;
        id
    } else {
        let result = server.call(
            "session/new",
            json!({"cwd":cwd, "mcpServers":[]}),
            stop,
            None,
            |_| {},
        )?;
        let id = result["sessionId"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or("Antigravity did not return a session ID.")?
            .to_owned();
        session_created(id.clone());
        id
    };
    server.call(
        "session/set_mode",
        json!({"sessionId":id, "modeId":"default"}),
        stop,
        None,
        |_| {},
    )?;
    let result = server.call(
        "session/prompt",
        json!({"sessionId":id, "prompt":[{"type":"text", "text":prompt}]}),
        stop,
        Some(&id),
        |delta| {
            if delta["sessionUpdate"] == "agent_message_chunk"
                && delta["content"]["type"] == "text"
                && let Some(value) = delta["content"]["text"].as_str()
            {
                text(value);
            }
        },
    )?;
    match result["stopReason"].as_str() {
        Some("end_turn" | "stop_sequence") => Ok(()),
        Some("max_tokens" | "max_turn_requests") => {
            Err("Antigravity reached a turn limit. Retry when ready.".into())
        }
        Some("cancelled" | "refusal") => {
            Err("Antigravity ended the turn without a completed reply.".into())
        }
        _ => Err("Antigravity did not confirm a completed reply.".into()),
    }
}
