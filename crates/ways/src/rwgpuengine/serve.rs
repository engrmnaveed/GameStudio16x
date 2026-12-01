//! The game running for Live view: `rwgpu serve`.
//!
//! `serve` prints only a line for people, so nothing it prints is read. The
//! studio picks a free port on 127.0.0.1 itself, passes it with `--port`, and
//! asks the address until it answers. Then it checks that the server answers on
//! this machine only. The handle stops the program when it is dropped.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use studio_core::model::{Failure, FailureKind, LiveRequest};
use studio_core::way::Live;

use super::call::{no_console_window, seconds, stop};

/// How long the server may take to answer its address. It answered in about 0.1 s on River
/// Town; a slow disk or a busy machine gets a hundred times that.
pub const LIMIT_START: Duration = Duration::from_secs(10);

/// How many ports are tried when the one picked was taken before the server could bind it.
const TRIES: usize = 3;

pub struct Served {
    child: Child,
    url: String,
}

impl Live for Served {
    fn url(&self) -> &str {
        &self.url
    }

    fn url_for(&self, ask: &LiveRequest) -> String {
        address_for(&self.url, ask)
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        stop(&mut self.child);
    }
}

/// Start the server for the project and wait until it answers.
pub fn start(program: &Path, project: &Path) -> Result<Served, Failure> {
    let mut last = None;
    for _ in 0..TRIES {
        match start_once(program, project) {
            Ok(served) => return Ok(served),
            Err(Started::Exited(failure)) => last = Some(failure),
            Err(Started::Failed(failure)) => return Err(failure),
        }
    }
    Err(last.unwrap_or_else(|| failed("The game could not be started for Live view.".into())))
}

enum Started {
    /// The program stopped by itself; another port may work.
    Exited(Failure),
    Failed(Failure),
}

fn start_once(program: &Path, project: &Path) -> Result<Served, Started> {
    let port = free_port().map_err(Started::Failed)?;
    let mut line = Command::new(program);
    line.args(["serve", ".", "--port", &port.to_string()]).current_dir(project);
    line.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    no_console_window(&mut line);
    let child = line.spawn().map_err(|error| {
        Started::Failed(Failure {
            kind: FailureKind::EngineMissing,
            message: format!("The engine's program could not be started: {error}."),
            hint: Some("Choose the engine's program in Settings.".into()),
        })
    })?;
    // From here the handle owns the program: every early return stops it.
    let mut served = Served { child, url: format!("http://127.0.0.1:{port}/") };
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let deadline = Instant::now() + LIMIT_START;
    loop {
        if let Ok(Some(status)) = served.child.try_wait() {
            return Err(Started::Exited(failed(format!(
                "The engine's server stopped before it answered ({}).",
                status
                    .code()
                    .map(|code| format!("exit code {code}"))
                    .unwrap_or_else(|| "stopped by a signal".into())
            ))));
        }
        if answers(address) {
            break;
        }
        if Instant::now() >= deadline {
            return Err(Started::Failed(failed(format!(
                "The game did not start for Live view within {}.",
                seconds(LIMIT_START)
            ))));
        }
        thread::sleep(Duration::from_millis(20));
    }
    if let Some(other) = reachable_beyond_this_machine(port) {
        return Err(Started::Failed(Failure {
            kind: FailureKind::Io,
            message: format!(
                "The engine's server also answered on {other}, not only on this machine, so it was stopped."
            ),
            hint: Some(
                "This is a fault of the engine to report: its server must listen on 127.0.0.1 only.".into(),
            ),
        }));
    }
    Ok(served)
}

/// A port nobody listens on now. The listener is closed before the server binds it, so another
/// program could take it in between; then the server stops and another port is tried.
fn free_port() -> Result<u16, Failure> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map_err(|error| Failure {
            kind: FailureKind::Io,
            message: format!("No free port on this machine for Live view: {error}."),
            hint: None,
        })?;
    Ok(listener.port())
}

/// Does the address answer a request for its page with a success?
fn answers(address: SocketAddr) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_millis(200)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    if stream.write_all(b"GET / HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").is_err() {
        return false;
    }
    let mut head = [0u8; 12];
    let mut read = 0;
    while read < head.len() {
        match stream.read(&mut head[read..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => read += n,
        }
    }
    head.starts_with(b"HTTP/1.") && head[8..read.max(8)].starts_with(b" 200")
}

/// The address of this machine on its network, if it has one, when the port answers there too.
/// No packet is sent to find the address: a UDP socket is only pointed at a reserved one.
pub fn reachable_beyond_this_machine(port: u16) -> Option<IpAddr> {
    let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    probe.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let own = probe.local_addr().ok()?.ip();
    if own.is_loopback() || own.is_unspecified() {
        return None;
    }
    TcpStream::connect_timeout(&SocketAddr::new(own, port), Duration::from_millis(300)).ok().map(|_| own)
}

/// The address that shows what was asked: the game live, or a playtest's input replayed and
/// paused at a frame.
pub fn address_for(base: &str, ask: &LiveRequest) -> String {
    let Some(playtest) = &ask.playtest else {
        return base.to_owned();
    };
    let mut url = format!("{base}?input={}", encode(playtest));
    if let Some(frame) = ask.pause_at {
        url.push_str(&format!("&frames={frame}"));
    }
    url
}

/// Percent-encoding for a path in a query: everything but letters, digits and `-._~/`.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn failed(message: String) -> Failure {
    Failure {
        kind: FailureKind::Io,
        message,
        hint: Some("Try again. If it happens again, run the engine's `serve` in a terminal.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_replays_a_playtest_and_pauses_where_asked() {
        let base = "http://127.0.0.1:4410/";
        assert_eq!(address_for(base, &LiveRequest::default()), base);
        let replay = LiveRequest { playtest: Some("tests/hamlet.toml".into()), pause_at: None };
        assert_eq!(address_for(base, &replay), "http://127.0.0.1:4410/?input=tests/hamlet.toml");
        let paused = LiveRequest { playtest: Some("tests/my test&x.toml".into()), pause_at: Some(71) };
        assert_eq!(
            address_for(base, &paused),
            "http://127.0.0.1:4410/?input=tests/my%20test%26x.toml&frames=71"
        );
        let alone = LiveRequest { playtest: None, pause_at: Some(5) };
        assert_eq!(address_for(base, &alone), base, "a frame alone has nothing to replay");
    }

    #[test]
    fn a_server_on_every_address_is_noticed() {
        let everywhere = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let port = everywhere.local_addr().unwrap().port();
        let local = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let local_port = local.local_addr().unwrap().port();
        assert_eq!(reachable_beyond_this_machine(local_port), None);
        // A machine without a network has no other address to answer on.
        let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        if probe.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).is_ok()
            && !probe.local_addr().unwrap().ip().is_loopback()
        {
            assert!(reachable_beyond_this_machine(port).is_some());
        } else {
            println!("skipped: this machine has no network address to test a server on every address");
        }
    }

    #[test]
    fn a_page_that_answers_is_seen() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 64];
            let _ = stream.read(&mut request);
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
        });
        assert!(answers(address));
        server.join().unwrap();
        let closed = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap();
        assert!(!answers(closed));
    }
}
