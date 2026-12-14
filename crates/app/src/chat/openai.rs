//! OpenAI's public-client Sign in with ChatGPT and Responses API.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use win32::chat_security as security;

use super::{Message, Role};

const ISSUER: &str = "https://auth.openai.com";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const RESOURCE: &str = "https://api.openai.com/v1";
const PERMISSION: &str = "chatgpt.tokens.use.direct";
const VAULT: &str = "Raycast Rune/Ask AI/ChatGPT";
const CALLBACK_PATH: &str = "/auth/callback";

type Outcome<T> = Result<T, String>;

#[derive(Default, Deserialize, Serialize)]
struct Registration {
    client: String,
    host: String,
    session: Option<Session>,
}

#[derive(Deserialize, Serialize)]
struct Session {
    subject: String,
    access: String,
    refresh: String,
    scope: String,
    expires: i64,
}

#[derive(Deserialize)]
struct TokenReply {
    access_token: String,
    refresh_token: Option<String>,
    id_token: Option<String>,
    scope: Option<String>,
    expires_in: i64,
}

fn now() -> i64 {
    app_core::clock::now_ms() / 1000
}

fn read() -> Outcome<Registration> {
    match security::read_secret(VAULT)
        .map_err(|_| "Windows Credential Manager could not read your ChatGPT connection.")?
    {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| "The stored ChatGPT connection is unreadable.".into()),
        None => Ok(Registration::default()),
    }
}

fn save(registration: &Registration) -> Outcome<()> {
    let bytes = serde_json::to_vec(registration)
        .map_err(|_| "Could not serialize the ChatGPT connection.")?;
    security::write_secret(VAULT, &bytes)
        .map_err(|_| "Windows Credential Manager could not save your ChatGPT connection.".into())
}

fn enabled(scope: &str) -> bool {
    scope
        .split_ascii_whitespace()
        .any(|item| item == PERMISSION)
}

pub(super) fn account() -> Outcome<Option<String>> {
    let reg = read()?;
    Ok(reg
        .session
        .as_ref()
        .filter(|s| enabled(&s.scope))
        .map(|s| format!("{}:{}", reg.client, s.subject)))
}

fn random<const N: usize>() -> Outcome<[u8; N]> {
    let mut bytes = [0; N];
    security::random(&mut bytes).map_err(|_| "Could not create a secure ChatGPT sign-in.")?;
    Ok(bytes)
}

fn host_id() -> Outcome<String> {
    let mut bytes = random::<16>()?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

fn form(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(key, val)| format!("{key}={}", utf8_percent_encode(val, NON_ALPHANUMERIC)))
        .collect::<Vec<_>>()
        .join("&")
}

fn query_value(query: &str, key: &str) -> Option<String> {
    let mut matches = query
        .split('&')
        .filter_map(|item| item.split_once('='))
        .filter(|(k, _)| *k == key);
    let value = matches.next()?.1.replace('+', " ");
    if matches.next().is_some() {
        return None;
    }
    Some(percent_decode_str(&value).decode_utf8().ok()?.into_owned())
}

fn callback(
    listener: TcpListener,
    state: &str,
    stop: &AtomicBool,
) -> Outcome<(String, Option<String>)> {
    let deadline = Instant::now() + Duration::from_secs(180);
    while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
        let (mut peer, _) = match listener.accept() {
            Ok(connection) => connection,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(60));
                continue;
            }
            Err(_) => return Err("The ChatGPT callback listener stopped.".into()),
        };
        let _ = peer.set_read_timeout(Some(Duration::from_secs(1)));
        let _ = peer.set_write_timeout(Some(Duration::from_secs(1)));
        let mut line = String::new();
        if BufReader::new(&mut peer)
            .take(8192)
            .read_line(&mut line)
            .is_err()
        {
            continue;
        }
        let Some(target) = line
            .strip_prefix("GET ")
            .and_then(|request| request.split_ascii_whitespace().next())
        else {
            continue;
        };
        let Some((path, query)) = target.split_once('?') else {
            continue;
        };
        if path != CALLBACK_PATH || query_value(query, "state").as_deref() != Some(state) {
            let _ = peer.write_all(
                b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
            );
            continue;
        }
        let message = "Return to Raycast Rune to finish ChatGPT sign-in.";
        let _ = write!(
            peer,
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{message}",
            message.len()
        );
        if query_value(query, "error").is_some() {
            return Err("ChatGPT sign-in or plan access was declined.".into());
        }
        let code = query_value(query, "code")
            .filter(|code| !code.is_empty())
            .ok_or("ChatGPT did not return an authorization code.")?;
        return Ok((code, query_value(query, "client_id")));
    }
    Err(if stop.load(Ordering::Relaxed) {
        "Sign-in cancelled."
    } else {
        "ChatGPT sign-in timed out. Try again."
    }
    .into())
}

pub(super) fn sign_in(stop: &AtomicBool) -> Outcome<String> {
    let mut reg = read()?;
    if reg.host.is_empty() {
        reg.host = host_id()?;
        save(&reg)?;
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|_| "Could not open a local ChatGPT sign-in callback.")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "Could not configure the local callback.")?;
    let redirect = format!(
        "http://127.0.0.1:{}{CALLBACK_PATH}",
        listener
            .local_addr()
            .map_err(|_| "Could not get the callback address.")?
            .port()
    );
    let state = URL_SAFE_NO_PAD.encode(random::<32>()?);
    let nonce = URL_SAFE_NO_PAD.encode(random::<32>()?);
    let verifier = URL_SAFE_NO_PAD.encode(random::<32>()?);
    let challenge = URL_SAFE_NO_PAD.encode(
        security::sha256(verifier.as_bytes())
            .map_err(|_| "Could not secure the ChatGPT callback.")?,
    );
    let mut args = vec![
        (
            "client_id",
            if reg.client.is_empty() {
                "dynamic_agent_client"
            } else {
                reg.client.as_str()
            },
        ),
        ("response_type", "code"),
        ("redirect_uri", redirect.as_str()),
        (
            "scope",
            "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
        ),
        ("resource", RESOURCE),
        ("state", state.as_str()),
        ("nonce", nonce.as_str()),
        ("code_challenge_method", "S256"),
        ("code_challenge", challenge.as_str()),
        ("ext_agent_host_id", reg.host.as_str()),
    ];
    if reg.client.is_empty() {
        args.push(("agent_name_hint", "Raycast Rune"));
    }
    if reg
        .session
        .as_ref()
        .is_some_and(|session| !enabled(&session.scope))
    {
        args.push(("prompt", "consent"));
    }
    win32::open_url(&format!("{ISSUER}/api/accounts/authorize?{}", form(&args)))
        .map_err(|_| "Could not open the ChatGPT sign-in page.")?;
    let (code, client) = callback(listener, &state, stop)?;
    if reg.client.is_empty() {
        reg.client = client
            .filter(|id| id.starts_with("oaiapp_") && id.len() <= 256)
            .ok_or("ChatGPT did not issue a client registration.")?;
        save(&reg)?;
    } else if client.as_ref().is_some_and(|id| id != &reg.client) {
        return Err("ChatGPT returned a different client registration.".into());
    }
    let reply = token(&[
        ("grant_type", "authorization_code"),
        ("client_id", &reg.client),
        ("code", &code),
        ("code_verifier", &verifier),
        ("redirect_uri", &redirect),
        ("resource", RESOURCE),
    ])?;
    let subject = verify_identity(
        reply
            .id_token
            .as_deref()
            .ok_or("ChatGPT did not return a verifiable identity.")?,
        &reg.client,
        &nonce,
    )?;
    if reg
        .session
        .as_ref()
        .is_some_and(|previous| previous.subject != subject)
    {
        return Err("Sign in with the ChatGPT account already connected to Rune.".into());
    }
    if stop.load(Ordering::Relaxed) {
        return Err("Sign-in cancelled.".into());
    }
    let allowed = reply.scope.as_deref().is_some_and(enabled);
    reg.session = Some(Session {
        subject: subject.clone(),
        scope: reply.scope.unwrap_or_default(),
        access: reply.access_token,
        refresh: reply.refresh_token.unwrap_or_default(),
        expires: now().saturating_add(reply.expires_in),
    });
    save(&reg)?;
    if !allowed {
        return Err(
            "ChatGPT plan access was not granted. Continue with ChatGPT to review permissions."
                .into(),
        );
    }
    Ok(format!("{}:{subject}", reg.client))
}

fn verify_identity(id_token: &str, client: &str, nonce: &str) -> Outcome<String> {
    let invalid = "ChatGPT returned an invalid identity token.";
    let (signed, signature) = id_token.rsplit_once('.').ok_or(invalid)?;
    let (header, claims) = signed.split_once('.').ok_or(invalid)?;
    let decode = |raw| URL_SAFE_NO_PAD.decode(raw).map_err(|_| invalid);
    let header: Value = serde_json::from_slice(&decode(header)?).map_err(|_| invalid)?;
    let kid = header["kid"].as_str().ok_or(invalid)?;
    if header["alg"] != "RS256" {
        return Err(invalid.into());
    }
    let keys = fetch_json("GET", &format!("{ISSUER}/.well-known/jwks.json"), &[], None)?;
    let key = keys["keys"]
        .as_array()
        .and_then(|keys| {
            keys.iter().find(|key| {
                key["kid"] == kid
                    && key["kty"] == "RSA"
                    && key["alg"].as_str().is_none_or(|a| a == "RS256")
            })
        })
        .ok_or(invalid)?;
    security::verify_rs256(
        &decode(key["n"].as_str().ok_or(invalid)?)?,
        &decode(key["e"].as_str().ok_or(invalid)?)?,
        signed.as_bytes(),
        &decode(signature)?,
    )
    .map_err(|_| invalid)?;
    let claims: Value = serde_json::from_slice(&decode(claims)?).map_err(|_| invalid)?;
    let audience = claims["aud"].as_str() == Some(client)
        || claims["aud"].as_array().is_some_and(|items| {
            items.iter().any(|item| item.as_str() == Some(client))
                && (items.len() == 1 || claims["azp"] == client)
        });
    if claims["iss"] != ISSUER
        || !audience
        || claims["nonce"] != nonce
        || claims["exp"].as_i64().is_none_or(|exp| exp <= now())
    {
        return Err(invalid.into());
    }
    claims["sub"]
        .as_str()
        .filter(|sub| !sub.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| invalid.into())
}

fn fetch_json(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> Outcome<Value> {
    let mut bytes = Vec::new();
    let status = win32::http_stream(method, url, headers, body, |_, chunk| {
        bytes.extend_from_slice(chunk);
        bytes.len() <= 1024 * 1024
    })
    .map_err(|_| "Could not reach ChatGPT. Check your connection and retry.")?;
    if !(200..300).contains(&status) {
        return Err(http_error(status));
    }
    serde_json::from_slice(&bytes).map_err(|_| "ChatGPT returned an unreadable response.".into())
}

fn token(fields: &[(&str, &str)]) -> Outcome<TokenReply> {
    let form = form(fields);
    let json = fetch_json(
        "POST",
        TOKEN,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(form.as_bytes()),
    )?;
    serde_json::from_value(json).map_err(|_| "ChatGPT did not return the expected session.".into())
}

fn access(expected: &str) -> Outcome<String> {
    let mut reg = read()?;
    let session = reg
        .session
        .as_mut()
        .ok_or("Continue with ChatGPT before sending.")?;
    if expected != format!("{}:{}", reg.client, session.subject) {
        return Err("This thread belongs to a different ChatGPT account.".into());
    }
    if !enabled(&session.scope) {
        return Err("This connection has no ChatGPT plan permission.".into());
    }
    if session.expires > now() + 30 {
        return Ok(session.access.clone());
    }
    if session.refresh.is_empty() {
        return Err("Your ChatGPT session expired. Continue with ChatGPT again.".into());
    }
    let refreshed = token(&[
        ("grant_type", "refresh_token"),
        ("client_id", &reg.client),
        ("refresh_token", &session.refresh),
        ("resource", RESOURCE),
    ])
    .map_err(|_| "Could not renew ChatGPT access. Check your connection or sign in again.")?;
    if let Some(scope) = refreshed.scope {
        session.scope = scope;
    }
    if let Some(refresh) = refreshed.refresh_token {
        session.refresh = refresh;
    }
    session.access = refreshed.access_token;
    session.expires = now().saturating_add(refreshed.expires_in);
    let allowed = enabled(&session.scope);
    let access = session.access.clone();
    save(&reg)?;
    if allowed {
        Ok(access)
    } else {
        Err("ChatGPT plan access was revoked. Sign in again to enable it.".into())
    }
}

fn http_error(status: u16) -> String {
    match status {
        401 => "ChatGPT access expired. Continue with ChatGPT again.".into(),
        403 => "ChatGPT denied this request. Check your plan eligibility and permissions.".into(),
        429 => "ChatGPT usage limit reached. Retry when your plan has capacity.".into(),
        _ => format!("ChatGPT returned HTTP {status}. Retry when ready."),
    }
}

#[derive(Default)]
struct Events {
    pending: Vec<u8>,
    data: Vec<u8>,
    completed: bool,
    failure: Option<&'static str>,
}

impl Events {
    fn push(&mut self, bytes: &[u8], mut text: impl FnMut(&str)) -> bool {
        self.pending.extend_from_slice(bytes);
        let mut consumed = 0;
        for part in self.pending.split_inclusive(|b| *b == b'\n') {
            if part.last() != Some(&b'\n') {
                break;
            }
            consumed += part.len();
            let line = part.strip_suffix(b"\n").unwrap_or(part);
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() {
                if let Ok(event) = serde_json::from_slice::<Value>(&self.data) {
                    match event["type"].as_str() {
                        Some("response.output_text.delta" | "response.refusal.delta") => {
                            if let Some(delta) = event["delta"].as_str() {
                                text(delta);
                            }
                        }
                        Some("response.completed") => self.completed = true,
                        Some("error" | "response.failed" | "response.incomplete") => {
                            let code = event["response"]["error"]["code"]
                                .as_str()
                                .or_else(|| event["error"]["code"].as_str())
                                .or_else(|| event["code"].as_str());
                            self.failure = Some(match code {
                                Some(
                                    "subscription_sharing_usage_limit_exceeded"
                                    | "rate_limit_exceeded",
                                ) => {
                                    "ChatGPT usage limit reached. Retry when your plan has capacity."
                                }
                                Some("subscription_sharing_usage_unavailable") => {
                                    "ChatGPT plan usage is unavailable. Check usage in ChatGPT settings."
                                }
                                _ => {
                                    "ChatGPT stopped before completing the reply. Retry when ready."
                                }
                            });
                        }
                        _ => {}
                    }
                }
                self.data.clear();
                if self.completed || self.failure.is_some() {
                    break;
                }
            } else if let Some(value) = line.strip_prefix(b"data:") {
                if !self.data.is_empty() {
                    self.data.push(b'\n');
                }
                self.data
                    .extend_from_slice(value.strip_prefix(b" ").unwrap_or(value));
            }
        }
        self.pending.drain(..consumed);
        !self.completed
            && self.failure.is_none()
            && self.pending.len() + self.data.len() <= 2 * 1024 * 1024
    }
}

pub(super) fn respond(
    account: &str,
    messages: &[Message],
    stop: &AtomicBool,
    mut text: impl FnMut(&str),
) -> Outcome<()> {
    let access = format!("Bearer {}", access(account)?);
    let headers = [("Authorization", access.as_str())];
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let models = fetch_json("GET", &format!("{RESOURCE}/models"), &headers, None)?;
    let model = models["models"]
        .as_array()
        .and_then(|models| {
            models
                .iter()
                .filter(|model| model["visibility"] == "list")
                .find_map(|model| model["slug"].as_str())
        })
        .ok_or("Your ChatGPT connection has no eligible chat models.")?;
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let input: Vec<_> = messages
        .iter()
        .map(|m| {
            json!({
                "role": if m.role == Role::User { "user" } else { "assistant" }, "content": m.text,
            })
        })
        .collect();
    let body = json!({"model": model, "input": input, "store": false, "stream": true}).to_string();
    let mut events = Events::default();
    let status = win32::http_stream(
        "POST",
        &format!("{RESOURCE}/responses"),
        &[
            headers[0],
            ("Content-Type", "application/json"),
            ("Accept", "text/event-stream"),
        ],
        Some(body.as_bytes()),
        |status, bytes| {
            (200..300).contains(&status)
                && !stop.load(Ordering::Relaxed)
                && events.push(bytes, &mut text)
        },
    )
    .map_err(|_| "The ChatGPT stream was interrupted. Retry when ready.")?;
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    if !(200..300).contains(&status) {
        return Err(http_error(status));
    }
    if events.completed {
        Ok(())
    } else {
        Err(events
            .failure
            .unwrap_or("ChatGPT stopped before completing the reply. Retry when ready.")
            .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_sse_events_preserve_text_and_require_completion() {
        let mut events = Events::default();
        let stream = "data: {\"type\":\"response.output_text.delta\",\"delta\":\"café\"}\r\n\r\ndata: {\"type\":\"response.completed\"}\n\n";
        let mut reply = String::new();
        for chunk in stream.as_bytes().chunks(3) {
            events.push(chunk, |delta| reply.push_str(delta));
        }
        assert_eq!(reply, "café");
        assert!(events.completed);
        assert!(events.failure.is_none());
    }

    #[test]
    fn sse_quota_errors_do_not_complete_a_turn() {
        let mut events = Events::default();
        assert!(!events.push(b"data: {\"type\":\"response.failed\",\"response\":{\"error\":{\"code\":\"subscription_sharing_usage_limit_exceeded\"}}}\n\n", |_| {}));
        assert!(!events.completed);
        assert!(events.failure.unwrap().contains("usage limit"));
    }

    #[test]
    fn callback_validates_state_before_using_the_code() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let send = std::thread::spawn(move || {
            for (state, code) in [("other", "ignore"), ("expected", "return")] {
                let mut peer = std::net::TcpStream::connect(address).unwrap();
                write!(
                    peer,
                    "GET {CALLBACK_PATH}?state={state}&code={code} HTTP/1.1\r\n\r\n"
                )
                .unwrap();
            }
        });
        let (code, _) = callback(listener, "expected", &AtomicBool::new(false)).unwrap();
        assert_eq!(code, "return");
        send.join().unwrap();
    }

    #[test]
    #[ignore = "uses a linked ChatGPT subscription"]
    fn live_two_turn_chatgpt() {
        let account = account()
            .unwrap()
            .expect("Connect ChatGPT using the browser before running this check");
        let stop = AtomicBool::new(false);
        let mut context = vec![Message { role: Role::User,
            text: "This is a connectivity test. Remember the code FERN-261. Reply with only that code.".into() }];
        let mut first = String::new();
        respond(&account, &context, &stop, |text| first.push_str(text)).unwrap();
        assert!(first.contains("FERN-261"));
        context.push(Message {
            role: Role::Assistant,
            text: first,
        });
        context.push(Message {
            role: Role::User,
            text: "Reply with only the code from the previous message.".into(),
        });
        let mut second = String::new();
        respond(&account, &context, &stop, |text| second.push_str(text)).unwrap();
        assert!(second.contains("FERN-261"));
    }
}
