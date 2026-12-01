//! A local stand-in for the engine's side of the channel for reports: its latest release, served
//! over HTTP on this machine as GitHub's API would, and a test repository's issues with the labels
//! the engine's intake would set. Used by `cargo xtask fixtures` and `cargo xtask dry-run`.
//!
//! What it proves is the studio's side only. The issues, their labels, who set them and the intake
//! are played here, in this file, because the engine's side does not exist yet.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// One issue of the test repository.
#[derive(Debug, Clone)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub body: String,
    /// True when it came through the studio's channel (GitHub records `performed_via_github_app`).
    pub via_app: bool,
    /// Each label with who set it.
    pub labels: Vec<(String, String)>,
}

#[derive(Default)]
struct State {
    /// The latest release: its tag for `If-None-Match`, and GitHub's JSON of it.
    release: Option<(String, String)>,
    /// Each request's first line and whether it carried a tag.
    requests: Vec<(String, bool)>,
    issues: Vec<Issue>,
}

pub struct StandIn {
    /// `http://127.0.0.1:PORT/repos/OWNER/NAME/releases/latest`.
    pub releases: String,
    state: Arc<Mutex<State>>,
}

impl StandIn {
    pub fn start(repository: &str) -> Result<StandIn, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| format!("the stand-in: {error}"))?;
        let port = listener.local_addr().map_err(|error| error.to_string())?.port();
        let path = format!("/repos/{repository}/releases/latest");
        let state = Arc::new(Mutex::new(State::default()));
        let served = state.clone();
        let wanted = path.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                answer(stream, &wanted, &served);
            }
        });
        Ok(StandIn { releases: format!("http://127.0.0.1:{port}{path}"), state })
    }

    /// Publish a release with notes a program reads.
    pub fn publish(
        &self,
        repository: &str,
        version: &str,
        fixes: &[u64],
        adds: &[&str],
        changes_state_hashes: bool,
    ) {
        let adds: Vec<String> = adds.iter().map(|add| format!("{add:?}")).collect();
        let body = format!(
            "What changed, for people.\n\n```toml rwgpu-release\nversion = \"{version}\"\nfixes = {fixes:?}\nadds = [{}]\n\
             changes_state_hashes = {changes_state_hashes}\nmigrations = []\n```\n",
            adds.join(", ")
        );
        let json = serde_json::json!({
            "tag_name": format!("v{version}"),
            "html_url": format!("https://github.com/{repository}/releases/tag/v{version}"),
            "body": body,
        });
        if let Ok(mut state) = self.state.lock() {
            state.release = Some((format!("\"{version}\""), json.to_string()));
        }
    }

    /// The requests for the latest release so far: how many, and how many carried a tag.
    pub fn requests(&self) -> (usize, usize) {
        let state = self.state.lock().map(|state| state.requests.clone()).unwrap_or_default();
        (state.len(), state.iter().filter(|(_, tagged)| *tagged).count())
    }

    /// File an issue. `via_app` stands for GitHub's own record that the studio's App filed it.
    pub fn file(&self, title: &str, body: &str, via_app: bool) -> u64 {
        let mut state = self.state.lock().expect("the stand-in's state");
        let number = state.issues.len() as u64 + 1;
        state.issues.push(Issue {
            number,
            title: title.into(),
            body: body.into(),
            via_app,
            labels: Vec::new(),
        });
        number
    }

    pub fn issue(&self, number: u64) -> Option<Issue> {
        self.state.lock().ok()?.issues.iter().find(|issue| issue.number == number).cloned()
    }

    pub fn label(&self, number: u64, label: &str, by: &str) {
        if let Ok(mut state) = self.state.lock()
            && let Some(issue) = state.issues.iter_mut().find(|issue| issue.number == number)
        {
            issue.labels.push((label.into(), by.into()));
        }
    }
}

fn answer(mut stream: std::net::TcpStream, wanted: &str, state: &Mutex<State>) {
    let mut request = Vec::new();
    let mut byte = [0u8; 1];
    while !request.ends_with(b"\r\n\r\n") && request.len() < 16_384 {
        match stream.read(&mut byte) {
            Ok(1) => request.push(byte[0]),
            _ => return,
        }
    }
    let text = String::from_utf8_lossy(&request);
    let first = text.lines().next().unwrap_or("").to_owned();
    let tag =
        text.lines().find_map(|line| line.strip_prefix("If-None-Match:").map(|tag| tag.trim().to_owned()));
    let mut state = match state.lock() {
        Ok(state) => state,
        Err(_) => return,
    };
    state.requests.push((first.clone(), tag.is_some()));
    let reply = if first != format!("GET {wanted} HTTP/1.1") {
        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
    } else {
        match &state.release {
            None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
            Some((etag, _)) if tag.as_deref() == Some(etag.as_str()) => {
                format!("HTTP/1.1 304 Not Modified\r\nETag: {etag}\r\nConnection: close\r\n\r\n")
            }
            Some((etag, json)) => format!(
                "HTTP/1.1 200 OK\r\nETag: {etag}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
                json.len()
            ),
        }
    };
    drop(state);
    let _ = stream.write_all(reply.as_bytes());
}
