//! Spotify Web API + OAuth 2.0 PKCE client for Raycast Rune.
//!
//! Uses `win32::http_request` (native WinHTTP) and a local loopback callback on
//! `http://127.0.0.1:27182/callback` — zero extra Cargo dependencies.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use launcher::{
    SpotifyAlbum, SpotifyArtist, SpotifyDevice, SpotifyPlayback, SpotifyPlaylist, SpotifyState,
    SpotifyTrack,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const REDIRECT_URI: &str = "http://127.0.0.1:27182/callback";
const CALLBACK_ADDR: &str = "127.0.0.1:27182";
const SCOPES: &str = "user-read-playback-state user-modify-playback-state user-read-currently-playing user-library-read user-library-modify playlist-read-private playlist-read-collaborative";
const STORE_FILE: &str = "spotify.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StoredAuth {
    pub client_id: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
}

impl StoredAuth {
    pub fn is_connected(&self) -> bool {
        !self.client_id.is_empty() && !self.refresh_token.is_empty()
    }
}

pub struct SpotifyClient {
    auth: Mutex<StoredAuth>,
    art_cache: Mutex<HashMap<String, Vec<u8>>>,
}

impl SpotifyClient {
    pub fn load() -> Arc<Self> {
        let auth = load_auth().unwrap_or_default();
        Arc::new(Self {
            auth: Mutex::new(auth),
            art_cache: Mutex::new(HashMap::new()),
        })
    }

    pub fn initial_state(&self) -> SpotifyState {
        let auth = self.auth.lock().map(|g| g.clone()).unwrap_or_default();
        SpotifyState {
            connected: auth.is_connected(),
            client_id: auth.client_id,
            ..Default::default()
        }
    }

    pub fn is_connected(&self) -> bool {
        self.auth.lock().map(|g| g.is_connected()).unwrap_or(false)
    }

    pub fn disconnect(&self) {
        if let Ok(mut g) = self.auth.lock() {
            g.access_token.clear();
            g.refresh_token.clear();
            g.expires_at = 0;
            let _ = save_auth(&g);
        }
    }

    /// Runs OAuth 2.0 PKCE login in the user's browser and stores tokens.
    pub fn connect(&self, client_id_raw: &str) -> Result<String, String> {
        let client_id = client_id_raw.trim();
        let client_id = if client_id.is_empty() {
            let existing = self.auth.lock().map(|g| g.client_id.clone()).unwrap_or_default();
            if existing.is_empty() {
                return Err("Paste your Spotify Client ID first (from developer.spotify.com/dashboard)".into());
            }
            existing
        } else {
            client_id.to_string()
        };

        let verifier = random_verifier();
        let challenge = b64url(&sha256(verifier.as_bytes()));
        let state = random_verifier()[..16].to_string();

        let listener = TcpListener::bind(CALLBACK_ADDR)
            .map_err(|e| format!("Could not listen on {CALLBACK_ADDR}: {e}"))?;
        let _ = listener.set_nonblocking(false);

        let authorize_url = format!(
            "https://accounts.spotify.com/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&state={}&code_challenge_method=S256&code_challenge={}",
            url_encode(&client_id),
            url_encode(SCOPES),
            url_encode(REDIRECT_URI),
            url_encode(&state),
            url_encode(&challenge),
        );
        win32::open_url(&authorize_url).map_err(|e| format!("Could not open browser: {e}"))?;

        let code = wait_for_callback(listener, &state)?;
        let body = format!(
            "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}",
            url_encode(&code),
            url_encode(REDIRECT_URI),
            url_encode(&client_id),
            url_encode(&verifier),
        );
        let resp = win32::http_request(
            "POST",
            "https://accounts.spotify.com/api/token",
            &[("Content-Type", "application/x-www-form-urlencoded")],
            Some(body.as_bytes()),
        )
        .map_err(|e| format!("Token request failed: {e}"))?;

        if resp.status < 200 || resp.status >= 300 {
            return Err(format!("Spotify auth error ({}): {}", resp.status, api_error(&resp.text())));
        }
        let v: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid Spotify token response: {e}"))?;
        let access_token = v["access_token"].as_str().unwrap_or_default().to_string();
        let refresh_token = v["refresh_token"].as_str().unwrap_or_default().to_string();
        let expires_in = v["expires_in"].as_u64().unwrap_or(3600);
        if access_token.is_empty() {
            return Err("Spotify returned an empty access token".into());
        }
        let stored = StoredAuth {
            client_id: client_id.clone(),
            access_token,
            refresh_token,
            expires_at: now_secs() + expires_in.saturating_sub(60),
        };
        if let Ok(mut g) = self.auth.lock() {
            *g = stored.clone();
        }
        save_auth(&stored)?;
        Ok("Connected to Spotify".into())
    }

    fn access_token(&self) -> Result<String, String> {
        let current = self.auth.lock().map(|g| g.clone()).unwrap_or_default();
        if !current.is_connected() {
            return Err("Connect Spotify first (run 'Spotify: Connect Account')".into());
        }
        if !current.access_token.is_empty() && now_secs() < current.expires_at {
            return Ok(current.access_token);
        }
        let body = format!(
            "grant_type=refresh_token&refresh_token={}&client_id={}",
            url_encode(&current.refresh_token),
            url_encode(&current.client_id),
        );
        let resp = win32::http_request(
            "POST",
            "https://accounts.spotify.com/api/token",
            &[("Content-Type", "application/x-www-form-urlencoded")],
            Some(body.as_bytes()),
        )
        .map_err(|e| format!("Token refresh failed: {e}"))?;
        if resp.status < 200 || resp.status >= 300 {
            return Err(format!("Spotify session expired ({}): reconnect Spotify", resp.status));
        }
        let v: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid refresh response: {e}"))?;
        let access_token = v["access_token"].as_str().unwrap_or_default().to_string();
        let refresh_token = v["refresh_token"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or(current.refresh_token);
        let expires_in = v["expires_in"].as_u64().unwrap_or(3600);
        let updated = StoredAuth {
            client_id: current.client_id,
            access_token: access_token.clone(),
            refresh_token,
            expires_at: now_secs() + expires_in.saturating_sub(60),
        };
        if let Ok(mut g) = self.auth.lock() {
            *g = updated.clone();
        }
        let _ = save_auth(&updated);
        Ok(access_token)
    }

    fn api(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Option<Value>, String> {
        let token = self.access_token()?;
        let url = format!("https://api.spotify.com/v1{path}");
        let auth_hdr = format!("Bearer {token}");
        let payload = body.map(|b| serde_json::to_vec(b).unwrap_or_default());
        let mut headers = vec![("Authorization", auth_hdr.as_str())];
        if payload.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        let resp = win32::http_request(method, &url, &headers, payload.as_deref())
            .map_err(|e| format!("Spotify request failed: {e}"))?;
        if resp.status == 204 || resp.body.is_empty() {
            if resp.status >= 200 && resp.status < 300 {
                return Ok(None);
            }
            return Err(format!("Spotify error ({})", resp.status));
        }
        if resp.status < 200 || resp.status >= 300 {
            return Err(api_error(&resp.text()));
        }
        let v: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid Spotify JSON: {e}"))?;
        Ok(Some(v))
    }

    pub fn now_playing(&self) -> Result<Option<SpotifyPlayback>, String> {
        let Some(v) = self.api("GET", "/me/player", None)? else {
            return Ok(None);
        };
        let mut track = v.get("item").and_then(parse_track);
        let mut art_bytes = None;
        if let Some(ref mut t) = track {
            if !t.id.is_empty() {
                if let Ok(Some(arr)) = self.api("GET", &format!("/me/tracks/contains?ids={}", url_encode(&t.id)), None) {
                    t.is_liked = arr.get(0).and_then(Value::as_bool).unwrap_or(false);
                }
            }
            if let Some(url) = &t.art_url {
                art_bytes = self.fetch_art(url);
            }
        }
        Ok(Some(SpotifyPlayback {
            track,
            is_playing: v["is_playing"].as_bool().unwrap_or(false),
            progress_ms: v["progress_ms"].as_u64().unwrap_or(0),
            device: v["device"]["name"].as_str().map(str::to_string),
            shuffle: v["shuffle_state"].as_bool().unwrap_or(false),
            repeat: v["repeat_state"].as_str().unwrap_or("off").to_string(),
            volume_percent: v["device"]["volume_percent"].as_u64().map(|n| n.min(100) as u8),
            art_bytes,
        }))
    }

    pub fn fetch_cover(&self, url: &str) -> Option<Vec<u8>> {
        if let Ok(cache) = self.art_cache.lock() {
            if let Some(bytes) = cache.get(url) {
                return Some(bytes.clone());
            }
        }
        let resp = win32::http_request("GET", url, &[], None).ok()?;
        if resp.status != 200 || resp.body.is_empty() {
            return None;
        }
        if let Ok(mut cache) = self.art_cache.lock() {
            if cache.len() > 256 {
                cache.clear();
            }
            cache.insert(url.to_string(), resp.body.clone());
        }
        Some(resp.body)
    }

    fn fetch_art(&self, url: &str) -> Option<Vec<u8>> {
        self.fetch_cover(url)
    }

    pub fn play_pause(&self) -> Result<String, String> {
        let playing = self.now_playing()?.is_some_and(|p| p.is_playing);
        if playing {
            self.api("PUT", "/me/player/pause", None)?;
            Ok("Paused Spotify".into())
        } else {
            self.api("PUT", "/me/player/play", None)?;
            Ok("Resumed Spotify".into())
        }
    }

    pub fn next(&self) -> Result<String, String> {
        self.api("POST", "/me/player/next", None)?;
        Ok("Skipped to next track".into())
    }

    pub fn previous(&self) -> Result<String, String> {
        self.api("POST", "/me/player/previous", None)?;
        Ok("Returned to previous track".into())
    }

    pub fn play_track(&self, uri: &str) -> Result<String, String> {
        self.api("PUT", "/me/player/play", Some(&json!({ "uris": [uri] })))?;
        Ok("Playing track".into())
    }

    pub fn play_context(&self, uri: &str) -> Result<String, String> {
        self.api("PUT", "/me/player/play", Some(&json!({ "context_uri": uri })))?;
        Ok("Playing playlist".into())
    }

    pub fn add_to_queue(&self, uri: &str) -> Result<String, String> {
        self.api("POST", &format!("/me/player/queue?uri={}", url_encode(uri)), None)?;
        Ok("Added to Spotify queue".into())
    }

    pub fn toggle_like(&self, track_id: &str, currently_liked: bool) -> Result<String, String> {
        let path = format!("/me/tracks?ids={}", url_encode(track_id));
        if currently_liked {
            self.api("DELETE", &path, None)?;
            Ok("Removed from Liked Songs".into())
        } else {
            self.api("PUT", &path, None)?;
            Ok("Saved to Liked Songs".into())
        }
    }

    pub fn like_current(&self) -> Result<String, String> {
        let pb = self.now_playing()?.ok_or_else(|| "Nothing is playing on Spotify".to_string())?;
        let track = pb.track.ok_or_else(|| "No active track".to_string())?;
        self.toggle_like(&track.id, track.is_liked)
    }

    pub fn toggle_shuffle(&self) -> Result<String, String> {
        let next = !self.now_playing()?.is_some_and(|p| p.shuffle);
        self.api("PUT", &format!("/me/player/shuffle?state={next}"), None)?;
        Ok(if next { "Shuffle enabled" } else { "Shuffle disabled" }.into())
    }

    pub fn cycle_repeat(&self) -> Result<String, String> {
        let cur = self.now_playing()?.map(|p| p.repeat).unwrap_or_else(|| "off".into());
        let next = match cur.as_str() {
            "off" => "context",
            "context" => "track",
            _ => "off",
        };
        self.api("PUT", &format!("/me/player/repeat?state={next}"), None)?;
        Ok(format!("Repeat: {next}"))
    }

    pub fn volume_delta(&self, delta: i16) -> Result<String, String> {
        let cur = self.now_playing()?.and_then(|p| p.volume_percent).unwrap_or(50) as i16;
        let next = (cur + delta).clamp(0, 100);
        self.api("PUT", &format!("/me/player/volume?volume_percent={next}"), None)?;
        Ok(format!("Spotify volume: {next}%"))
    }

    pub fn search(
        &self,
        query: &str,
    ) -> Result<(Vec<SpotifyArtist>, Vec<SpotifyTrack>, Vec<SpotifyAlbum>, Vec<SpotifyPlaylist>), String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
        }
        let path = format!("/search?q={}&type=artist,track,album,playlist&limit=6", url_encode(q));
        let Some(v) = self.api("GET", &path, None)? else {
            return Ok((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
        };
        let artists = v["artists"]["items"]
            .as_array()
            .map(|a| a.iter().filter_map(parse_artist).collect())
            .unwrap_or_default();
        let tracks = v["tracks"]["items"]
            .as_array()
            .map(|a| a.iter().filter_map(parse_track).collect())
            .unwrap_or_default();
        let albums = v["albums"]["items"]
            .as_array()
            .map(|a| a.iter().filter_map(parse_album).collect())
            .unwrap_or_default();
        let playlists = v["playlists"]["items"]
            .as_array()
            .map(|a| a.iter().filter_map(parse_playlist).collect())
            .unwrap_or_default();
        Ok((artists, tracks, albums, playlists))
    }

    pub fn library(&self) -> Result<(Vec<SpotifyPlaylist>, Vec<SpotifyTrack>), String> {
        let playlists = self
            .api("GET", "/me/playlists?limit=20", None)?
            .and_then(|v| v["items"].as_array().cloned())
            .map(|a| a.iter().filter_map(parse_playlist).collect())
            .unwrap_or_default();
        let liked = self
            .api("GET", "/me/tracks?limit=20", None)?
            .and_then(|v| v["items"].as_array().cloned())
            .map(|a| {
                a.iter()
                    .filter_map(|item| {
                        let mut t = parse_track(&item["track"])?;
                        t.is_liked = true;
                        Some(t)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok((playlists, liked))
    }

    pub fn queue(&self) -> Result<Vec<SpotifyTrack>, String> {
        let Some(v) = self.api("GET", "/me/player/queue", None)? else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        if let Some(cur) = v.get("currently_playing").and_then(parse_track) {
            out.push(cur);
        }
        if let Some(arr) = v["queue"].as_array() {
            out.extend(arr.iter().filter_map(parse_track).take(20));
        }
        Ok(out)
    }

    pub fn devices(&self) -> Result<Vec<SpotifyDevice>, String> {
        let Some(v) = self.api("GET", "/me/player/devices", None)? else {
            return Ok(Vec::new());
        };
        let devices = v["devices"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|d| {
                        let id = d["id"].as_str()?.to_string();
                        Some(SpotifyDevice {
                            id,
                            name: d["name"].as_str().unwrap_or("Device").to_string(),
                            kind: d["type"].as_str().unwrap_or("Speaker").to_string(),
                            is_active: d["is_active"].as_bool().unwrap_or(false),
                            volume_percent: d["volume_percent"].as_u64().map(|n| n.min(100) as u8),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(devices)
    }

    pub fn transfer_device(&self, device_id: &str) -> Result<String, String> {
        self.api("PUT", "/me/player", Some(&json!({ "device_ids": [device_id], "play": true })))?;
        Ok("Switched playback device".into())
    }
}

fn parse_track(v: &Value) -> Option<SpotifyTrack> {
    let uri = v["uri"].as_str()?.to_string();
    let name = v["name"].as_str()?.to_string();
    let id = v["id"].as_str().unwrap_or_default().to_string();
    let artist = v["artists"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let album = v["album"]["name"].as_str().unwrap_or_default().to_string();
    let duration_ms = v["duration_ms"].as_u64().unwrap_or(0);
    let art_url = v["album"]["images"]
        .as_array()
        .and_then(|imgs| imgs.last().or_else(|| imgs.first()))
        .and_then(|img| img["url"].as_str())
        .map(str::to_string);
    let external_url = v["external_urls"]["spotify"].as_str().map(str::to_string);
    Some(SpotifyTrack { id, uri, name, artist, album, duration_ms, art_url, external_url, is_liked: false })
}

fn pick_thumb(v: &Value) -> Option<String> {
    v.as_array()
        .and_then(|imgs| imgs.last().or_else(|| imgs.first()))
        .and_then(|img| img["url"].as_str())
        .map(str::to_string)
}

fn parse_artist(v: &Value) -> Option<SpotifyArtist> {
    if v.is_null() {
        return None;
    }
    let uri = v["uri"].as_str()?.to_string();
    let name = v["name"].as_str()?.to_string();
    let id = v["id"].as_str().unwrap_or_default().to_string();
    let art_url = pick_thumb(&v["images"]);
    let external_url = v["external_urls"]["spotify"].as_str().map(str::to_string);
    Some(SpotifyArtist { id, uri, name, art_url, external_url })
}

fn parse_album(v: &Value) -> Option<SpotifyAlbum> {
    if v.is_null() {
        return None;
    }
    let uri = v["uri"].as_str()?.to_string();
    let name = v["name"].as_str()?.to_string();
    let id = v["id"].as_str().unwrap_or_default().to_string();
    let artist = v["artists"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|a| a["name"].as_str()).collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    let year = v["release_date"]
        .as_str()
        .and_then(|d| d.get(..4))
        .unwrap_or_default()
        .to_string();
    let total_tracks = v["total_tracks"].as_u64().unwrap_or(0) as u32;
    let art_url = pick_thumb(&v["images"]);
    let external_url = v["external_urls"]["spotify"].as_str().map(str::to_string);
    Some(SpotifyAlbum { id, uri, name, artist, year, total_tracks, art_url, external_url })
}

fn parse_playlist(v: &Value) -> Option<SpotifyPlaylist> {
    if v.is_null() {
        return None;
    }
    let uri = v["uri"].as_str()?.to_string();
    let name = v["name"].as_str()?.to_string();
    let id = v["id"].as_str().unwrap_or_default().to_string();
    let owner = v["owner"]["display_name"].as_str().unwrap_or("Spotify").to_string();
    let tracks_total = v["tracks"]["total"].as_u64().unwrap_or(0) as u32;
    let art_url = pick_thumb(&v["images"]);
    let external_url = v["external_urls"]["spotify"].as_str().map(str::to_string);
    Some(SpotifyPlaylist { id, uri, name, owner, tracks_total, art_url, external_url })
}

fn api_error(text: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        if let Some(msg) = v["error"]["message"].as_str() {
            return msg.to_string();
        }
        if let Some(msg) = v["error_description"].as_str() {
            return msg.to_string();
        }
    }
    let trimmed = text.trim();
    if trimmed.is_empty() { "Spotify request failed".into() } else { trimmed.chars().take(120).collect() }
}

fn wait_for_callback(listener: TcpListener, expected_state: &str) -> Result<String, String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    let _ = listener.set_nonblocking(true);
    loop {
        if std::time::Instant::now() >= deadline {
            return Err("Timed out waiting for Spotify login callback".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or_default();
                let target = first_line.split_whitespace().nth(1).unwrap_or_default();
                let query = target.split_once('?').map(|(_, q)| q).unwrap_or_default();
                let mut code = None;
                let mut state = None;
                let mut error = None;
                for pair in query.split('&') {
                    if let Some((k, v)) = pair.split_once('=') {
                        match k {
                            "code" => code = Some(url_decode(v)),
                            "state" => state = Some(url_decode(v)),
                            "error" => error = Some(url_decode(v)),
                            _ => {}
                        }
                    }
                }
                let ok = error.is_none() && code.is_some() && state.as_deref() == Some(expected_state);
                let html = if ok {
                    "<html><body style=\"background:#121315;color:#f1f1f1;font-family:system-ui;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\"><div><h2>Connected to Raycast Rune</h2><p style=\"color:#a6a6ab\">You can close this tab and return to Raycast Rune.</p></div></body></html>"
                } else {
                    "<html><body style=\"background:#121315;color:#ff6363;font-family:system-ui;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\"><div><h2>Spotify authorization failed</h2><p>Please try again from Raycast Rune.</p></div></body></html>"
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(),
                    html
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                if let Some(err) = error {
                    return Err(format!("Spotify login denied: {err}"));
                }
                if state.as_deref() != Some(expected_state) {
                    return Err("Spotify OAuth state mismatch".into());
                }
                return code.ok_or_else(|| "Missing Spotify authorization code".to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => return Err(format!("Callback accept error: {e}")),
        }
    }
}

fn auth_path() -> Option<PathBuf> {
    app_core::store::data_path(STORE_FILE)
}

fn load_auth() -> Option<StoredAuth> {
    let bytes = std::fs::read(auth_path()?).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn save_auth(auth: &StoredAuth) -> Result<(), String> {
    let path = auth_path().ok_or_else(|| "Could not locate app data directory".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(auth).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn random_verifier() -> String {
    let mut seed = now_secs()
        ^ (u64::from(std::process::id()) << 32)
        ^ (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0)
            << 13);
    let mut bytes = [0u8; 48];
    for b in &mut bytes {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        *b = (seed & 0xff) as u8;
    }
    b64url(&bytes)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn b64url(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((input.len() * 4 + 2) / 3);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        }
        if i + 2 < input.len() {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        }
        i += 3;
    }
    out
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_sha256_and_base64url_match_rfc7636() {
        // RFC 7636 Appendix B test vector.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = b64url(&sha256(verifier.as_bytes()));
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
}
