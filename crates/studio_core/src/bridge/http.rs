//! Just enough HTTP/1.1 for the bridge: read one request, write one response, refuse one, and
//! post one request as a client. One request per connection, so every response closes it.
//!
//! The bridge's peers are agents on the same machine; everything here is bounded so that a
//! peer that misbehaves costs a thread for a few seconds and no more.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// The largest request line and headers together.
pub const HEAD_LIMIT: usize = 16 * 1024;
/// The largest body of a request the bridge reads: 1 MiB. An agent's largest message to it is
/// one tool call, a few KiB at most.
pub const BODY_LIMIT: usize = 1024 * 1024;
/// How much of a refused request the bridge reads and throws away before it closes: four times
/// the largest body it reads. A caller that sends more, and reads only once it has sent all, may
/// still hear a reset.
pub const DRAIN_LIMIT: u64 = 4 * BODY_LIMIT as u64;
/// How long the bridge waits, at most, for a refused caller to send the rest and close.
pub const DRAIN_TIME: Duration = Duration::from_millis(500);
/// The largest body of a response a client reads: 64 MiB. The engine's largest answers (the
/// docs, a run with every event) are a few hundred KiB; a picture is a few MiB in base64.
pub const RESPONSE_LIMIT: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// The path asked for, with its query if any.
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// The first header of this name, compared without case.
    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn new(status: u16) -> Response {
        Response { status, headers: Vec::new(), body: Vec::new() }
    }

    pub fn json(status: u16, body: &serde_json::Value) -> Response {
        let mut response = Response::new(status);
        response.headers.push(("Content-Type".into(), "application/json".into()));
        response.body = serde_json::to_vec(body).unwrap_or_default();
        response
    }

    pub fn with(mut self, name: &str, value: &str) -> Response {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }
}

/// Why a request could not be read. Each is answered with its status, or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The peer closed the connection or went quiet before a whole request arrived.
    Gone,
    /// The request was not HTTP the bridge reads: 400.
    Bad(String),
    /// The request or its body is larger than the bridge reads: 413 or 431.
    TooLarge(u16),
}

/// Read one request from a connection whose read timeout is already set.
pub fn read_request(stream: impl Read) -> Result<Request, Unread> {
    let mut reader = BufReader::new(stream.take((HEAD_LIMIT + BODY_LIMIT + 64 * 1024) as u64));
    let (first, headers) = read_head(&mut reader).map_err(|unread| match unread {
        Unread::TooLarge(_) => Unread::TooLarge(431),
        other => other,
    })?;
    let mut parts = first.split(' ');
    let (Some(method), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(Unread::Bad("The request line is not HTTP.".into()));
    };
    if !version.starts_with("HTTP/1.") || method.is_empty() || !target.starts_with('/') {
        return Err(Unread::Bad("The request line is not HTTP/1.1.".into()));
    }
    let body = read_body(&mut reader, &headers, BODY_LIMIT)?;
    Ok(Request { method: method.into(), target: target.into(), headers, body })
}

/// Write a response and close the exchange: every response says `Connection: close`.
pub fn write_response(mut stream: impl Write, response: &Response) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {} {}\r\n", response.status, reason(response.status));
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n", response.body.len()));
    stream.write_all(head.as_bytes())?;
    stream.write_all(&response.body)?;
    stream.flush()
}

/// Refuse a request that was not read to its end, and close the exchange so that the caller
/// reads the refusal: write it, say that nothing more comes, then read and throw away what the
/// caller still sends until it closes, up to `DRAIN_LIMIT`, all within `DRAIN_TIME`.
///
/// Closing a connection with data unread sends a reset. A caller still sending then fails to
/// send and never reads the answer, and on Windows a reset also throws away an answer the caller
/// has received but not yet read.
pub fn refuse(stream: &TcpStream, response: &Response) {
    let until = Instant::now() + DRAIN_TIME;
    let _ = stream.set_write_timeout(Some(DRAIN_TIME));
    if write_response(stream, response).is_err() || stream.shutdown(Shutdown::Write).is_err() {
        return;
    }
    let mut thrown = [0; 16 * 1024];
    let mut drained = 0;
    while drained < DRAIN_LIMIT {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            return;
        }
        match (&*stream).read(&mut thrown) {
            Ok(0) => return,
            Ok(read) => drained += read as u64,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

/// Post `body` to `path` on a local address and read the whole response.
pub fn post(
    address: SocketAddr,
    path: &str,
    headers: &[(String, String)],
    body: &[u8],
    timeout: Duration,
) -> std::io::Result<Response> {
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut head = format!("POST {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    read_response(stream)
}

/// Read a response: a status line, headers, and a body by its length, in chunks, or to the end.
pub fn read_response(stream: impl Read) -> std::io::Result<Response> {
    let invalid = |message: String| std::io::Error::new(std::io::ErrorKind::InvalidData, message);
    let mut reader = BufReader::new(stream.take((HEAD_LIMIT + RESPONSE_LIMIT + 64 * 1024) as u64));
    let (first, headers) = read_head(&mut reader).map_err(|unread| invalid(format!("{unread:?}")))?;
    let status = first
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .filter(|_| first.starts_with("HTTP/1."))
        .ok_or_else(|| invalid(format!("not an HTTP status line: {first}")))?;
    let body = if header(&headers, "content-length").is_some()
        || header(&headers, "transfer-encoding").is_some()
    {
        read_body(&mut reader, &headers, RESPONSE_LIMIT).map_err(|unread| invalid(format!("{unread:?}")))?
    } else {
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest)?;
        rest
    };
    Ok(Response { status, headers, body })
}

fn read_head(reader: &mut impl BufRead) -> Result<(String, Vec<(String, String)>), Unread> {
    let mut used = 0;
    let mut line = |reader: &mut dyn BufRead| -> Result<String, Unread> {
        let mut bytes = Vec::new();
        let read = reader.take((HEAD_LIMIT - used + 1) as u64).read_until(b'\n', &mut bytes);
        match read {
            Ok(0) => return Err(Unread::Gone),
            Ok(n) => used += n,
            Err(_) => return Err(Unread::Gone),
        }
        if used > HEAD_LIMIT {
            return Err(Unread::TooLarge(431));
        }
        if !bytes.ends_with(b"\n") {
            return Err(Unread::Gone);
        }
        let text = String::from_utf8(bytes).map_err(|_| Unread::Bad("A header is not text.".into()))?;
        Ok(text.trim_end_matches(['\r', '\n']).to_owned())
    };
    let first = line(reader)?;
    let mut headers = Vec::new();
    loop {
        let next = line(reader)?;
        if next.is_empty() {
            break;
        }
        let Some((name, value)) = next.split_once(':') else {
            return Err(Unread::Bad("A header has no `:`.".into()));
        };
        headers.push((name.trim().to_owned(), value.trim().to_owned()));
    }
    Ok((first, headers))
}

fn read_body(
    reader: &mut impl BufRead,
    headers: &[(String, String)],
    limit: usize,
) -> Result<Vec<u8>, Unread> {
    let chunked =
        header(headers, "transfer-encoding").is_some_and(|value| value.eq_ignore_ascii_case("chunked"));
    if chunked {
        return read_chunks(reader, limit);
    }
    let length = match header(headers, "content-length") {
        None => return Ok(Vec::new()),
        Some(value) => {
            value.parse::<usize>().map_err(|_| Unread::Bad("Content-Length is not a number.".into()))?
        }
    };
    if length > limit {
        return Err(Unread::TooLarge(413));
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).map_err(|_| Unread::Gone)?;
    Ok(body)
}

fn read_chunks(reader: &mut impl BufRead, limit: usize) -> Result<Vec<u8>, Unread> {
    let mut body = Vec::new();
    loop {
        let mut size = String::new();
        reader.take(64).read_line(&mut size).map_err(|_| Unread::Gone)?;
        let size = size.trim().split(';').next().unwrap_or("");
        let size = usize::from_str_radix(size, 16).map_err(|_| Unread::Bad("A chunk has no size.".into()))?;
        if body.len() + size > limit {
            return Err(Unread::TooLarge(413));
        }
        let start = body.len();
        body.resize(start + size, 0);
        reader.read_exact(&mut body[start..]).map_err(|_| Unread::Gone)?;
        let mut end = [0; 2];
        reader.read_exact(&mut end).map_err(|_| Unread::Gone)?;
        if size == 0 {
            return Ok(body);
        }
    }
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_read_with_its_headers_and_body() {
        let raw = b"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:9\r\nContent-Length: 4\r\nX-A:  b \r\n\r\nbody";
        let request = read_request(&raw[..]).unwrap();
        assert_eq!((request.method.as_str(), request.target.as_str()), ("POST", "/mcp"));
        assert_eq!(request.header("x-a"), Some("b"));
        assert_eq!(request.body, b"body");
        let chunked =
            b"POST /mcp HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n";
        assert_eq!(read_request(&chunked[..]).unwrap().body, b"abcde");
    }

    #[test]
    fn what_is_not_a_request_is_refused() {
        assert_eq!(read_request(&b""[..]), Err(Unread::Gone));
        assert_eq!(read_request(&b"POST /mcp HTTP/1.1\r\nHost: x"[..]), Err(Unread::Gone));
        assert!(matches!(read_request(&b"hello\r\n\r\n"[..]), Err(Unread::Bad(_))));
        assert!(matches!(read_request(&b"GET http://x/ HTTP/1.1\r\n\r\n"[..]), Err(Unread::Bad(_))));
        let big = format!("POST /mcp HTTP/1.1\r\nContent-Length: {}\r\n\r\n", BODY_LIMIT + 1);
        assert_eq!(read_request(big.as_bytes()), Err(Unread::TooLarge(413)));
        let long = format!("POST /mcp HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(HEAD_LIMIT));
        assert_eq!(read_request(long.as_bytes()), Err(Unread::TooLarge(431)));
    }

    #[test]
    fn a_response_is_written_and_read_back() {
        let mut bytes = Vec::new();
        let response = Response::json(200, &serde_json::json!({"a": 1})).with("Mcp-Session-Id", "s");
        write_response(&mut bytes, &response).unwrap();
        let back = read_response(&bytes[..]).unwrap();
        assert_eq!(back.status, 200);
        assert_eq!(back.header("mcp-session-id"), Some("s"));
        assert_eq!(back.body, br#"{"a":1}"#);
    }
}
