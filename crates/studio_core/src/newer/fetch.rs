//! One request for the latest release.
//!
//! The request carries the tag of the answer the studio already has (`If-None-Match`), so that
//! "nothing new" is a `304` with no body. It carries nothing about the user or the project: the
//! address, `Host`, `User-Agent: GameStudio16x`, `Accept`, that tag and `Connection: close`.
//!
//! The engine has no releases yet, so no way names a source and nothing is asked. `LocalHttp`
//! speaks plain HTTP to this machine only: enough for the stand-in of the tests and the dry run.
//! A source on the network needs TLS, chosen when the engine's first release exists (record 0009).

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::model::{Failure, FailureKind};

/// What a release source answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetched {
    /// The same as the answer whose tag was sent.
    Same,
    /// A new answer, with its tag.
    New { etag: Option<String>, text: String },
}

pub trait Fetch: Send + Sync {
    fn get(&self, address: &str, etag: Option<&str>) -> Result<Fetched, Failure>;
}

/// The largest answer read: 1 MiB. A release's notes are a few KB.
const LIMIT: usize = 1024 * 1024;

/// Plain HTTP/1.1 to this machine: `http://127.0.0.1:…`, `http://localhost:…`, `http://[::1]:…`.
pub struct LocalHttp;

impl Fetch for LocalHttp {
    fn get(&self, address: &str, etag: Option<&str>) -> Result<Fetched, Failure> {
        let (host, path) = local(address)?;
        let target = host
            .to_socket_addrs()
            .map_err(|error| failed(format!("The release source `{host}` could not be found: {error}.")))?
            .next()
            .ok_or_else(|| failed(format!("The release source `{host}` could not be found.")))?;
        let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(5))
            .map_err(|error| failed(format!("The release source did not answer: {error}.")))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        let tag = etag.map(|etag| format!("If-None-Match: {etag}\r\n")).unwrap_or_default();
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: GameStudio16x\r\nAccept: application/json\r\n{tag}Connection: close\r\n\r\n"
        );
        stream
            .write_all(request.as_bytes())
            .map_err(|error| failed(format!("The request could not be sent: {error}.")))?;
        let mut answer = Vec::new();
        stream
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut answer)
            .map_err(|error| failed(format!("The release source's answer could not be read: {error}.")))?;
        if answer.len() > LIMIT {
            return Err(failed("The release source's answer is larger than 1 MiB.".into()));
        }
        read(&answer)
    }
}

/// Whether an address is on this machine: plain HTTP to `127.0.0.1`, `localhost` or `[::1]`. The
/// watch asks any other source only when the person turned on asking over the network.
pub fn on_this_machine(address: &str) -> bool {
    local(address).is_ok()
}

/// `host:port` and the path of a local address. Anything else is refused.
fn local(address: &str) -> Result<(String, String), Failure> {
    let refused = || Failure {
        kind: FailureKind::BadRequest,
        message: format!(
            "The release source `{address}` is not on this machine. The studio asks only a local source over \
             plain HTTP until the engine has releases."
        ),
        hint: None,
    };
    let rest = address.strip_prefix("http://").ok_or_else(refused)?;
    let (host, path) =
        rest.split_once('/').map(|(host, path)| (host, format!("/{path}"))).unwrap_or((rest, "/".into()));
    let name = if host.starts_with('[') {
        host.split(']').next().map(|h| format!("{h}]"))
    } else {
        host.split(':').next().map(str::to_owned)
    };
    if !matches!(name.as_deref(), Some("127.0.0.1" | "localhost" | "[::1]"))
        || path.contains(['\r', '\n', ' '])
    {
        return Err(refused());
    }
    Ok((host.to_owned(), path))
}

/// The status, the tag and the body of an HTTP/1.1 answer.
fn read(answer: &[u8]) -> Result<Fetched, Failure> {
    let split = answer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| failed("The release source's answer has no end of headers.".into()))?;
    let head = String::from_utf8_lossy(&answer[..split]);
    let mut body = answer[split + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let status: u16 = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| failed("The release source's answer has no status.".into()))?;
    let mut etag = None;
    let mut chunked = false;
    let mut length = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "etag" => etag = Some(value.to_owned()),
            "transfer-encoding" => chunked = value.to_ascii_lowercase().contains("chunked"),
            "content-length" => length = value.parse::<usize>().ok(),
            _ => {}
        }
    }
    match status {
        304 => return Ok(Fetched::Same),
        200 => {}
        other => return Err(failed(format!("The release source answered {other}."))),
    }
    if chunked {
        body = unchunk(&body)?;
    } else if let Some(length) = length {
        body.truncate(length);
    }
    let text =
        String::from_utf8(body).map_err(|_| failed("The release source's answer is not text.".into()))?;
    Ok(Fetched::New { etag, text })
}

fn unchunk(mut body: &[u8]) -> Result<Vec<u8>, Failure> {
    let mut out = Vec::new();
    loop {
        let end = body
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or_else(|| failed("A chunk of the release source's answer is cut off.".into()))?;
        let size_text = String::from_utf8_lossy(&body[..end]);
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| failed("A chunk of the release source's answer has no size.".into()))?;
        body = &body[end + 2..];
        if size == 0 {
            return Ok(out);
        }
        if body.len() < size {
            return Err(failed("A chunk of the release source's answer is cut off.".into()));
        }
        out.extend_from_slice(&body[..size]);
        body = body.get(size + 2..).unwrap_or(&[]);
    }
}

fn failed(message: String) -> Failure {
    Failure { kind: FailureKind::Io, message, hint: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// A stand-in that answers each request with the next of `answers` and keeps each request.
    fn stand_in(answers: Vec<&'static str>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/repos/x/y/releases/latest", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = seen.clone();
        std::thread::spawn(move || {
            for (answer, stream) in answers.into_iter().zip(listener.incoming()) {
                let mut stream = stream.unwrap();
                let mut request = Vec::new();
                let mut byte = [0u8; 1];
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
                    request.push(byte[0]);
                }
                kept.lock().unwrap().push(String::from_utf8(request).unwrap());
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        (address, seen)
    }

    #[test]
    fn a_new_answer_then_the_same_one_by_its_tag() {
        let (address, seen) = stand_in(vec![
            "HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: 18\r\n\r\nversion = \"0.8.2\"\n",
            "HTTP/1.1 304 Not Modified\r\nETag: \"v1\"\r\n\r\n",
        ]);
        let first = LocalHttp.get(&address, None).unwrap();
        assert_eq!(first, Fetched::New { etag: Some("\"v1\"".into()), text: "version = \"0.8.2\"\n".into() });
        assert_eq!(LocalHttp.get(&address, Some("\"v1\"")).unwrap(), Fetched::Same);
        let seen = seen.lock().unwrap();
        // Nothing about the user or the project: these headers and no others.
        let headers = |request: &str| -> Vec<String> {
            request
                .split("\r\n")
                .skip(1)
                .filter(|l| !l.is_empty())
                .map(|l| l.split(':').next().unwrap().to_owned())
                .collect()
        };
        assert!(seen[0].starts_with("GET /repos/x/y/releases/latest HTTP/1.1\r\n"));
        assert_eq!(headers(&seen[0]), ["Host", "User-Agent", "Accept", "Connection"]);
        assert_eq!(headers(&seen[1]), ["Host", "User-Agent", "Accept", "If-None-Match", "Connection"]);
        assert!(
            seen[1].contains("If-None-Match: \"v1\"\r\n")
                && seen[0].contains("User-Agent: GameStudio16x\r\n")
        );
    }

    #[test]
    fn a_chunked_answer_is_read_whole() {
        let (address, _) = stand_in(vec![
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n7\r\n, world\r\n0\r\n\r\n",
        ]);
        assert_eq!(
            LocalHttp.get(&address, None).unwrap(),
            Fetched::New { etag: None, text: "hello, world".into() }
        );
    }

    #[test]
    fn another_status_is_a_failure_with_its_number() {
        let (address, _) = stand_in(vec!["HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"]);
        assert_eq!(LocalHttp.get(&address, None).unwrap_err().message, "The release source answered 404.");
    }

    #[test]
    fn only_a_source_on_this_machine_is_asked() {
        for address in [
            "https://api.github.com/repos/x/y/releases/latest",
            "http://example.org/latest",
            "http://127.0.0.1.example.org/latest",
            "ftp://127.0.0.1/x",
            "http://127.0.0.1:9/x\r\nEvil: 1",
        ] {
            let failure = LocalHttp.get(address, None).unwrap_err();
            assert_eq!(failure.kind, FailureKind::BadRequest, "{address}");
        }
        assert_eq!(local("http://localhost:8080/a/b").unwrap(), ("localhost:8080".into(), "/a/b".into()));
        assert_eq!(local("http://[::1]:80").unwrap(), ("[::1]:80".into(), "/".into()));
    }
}
