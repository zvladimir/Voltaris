//! The HTTP side: who may talk to the server, and the JSON-RPC body of a POST.

use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

use crate::{rpc, Shared};

/// The only path the server answers.
const PATH: &str = "/mcp";
/// The largest request body.
const MAX_BODY: u64 = 1 << 20;
/// Requests handled at the same time; more get "busy".
const MAX_CONCURRENT: usize = 16;

pub fn run(server: Server, shared: Arc<Shared>, port: u16) {
    let busy = Arc::new(AtomicUsize::new(0));
    while !shared.stop.load(Ordering::Relaxed) {
        match server.recv_timeout(Duration::from_millis(250)) {
            Ok(Some(request)) => {
                if busy.load(Ordering::Relaxed) >= MAX_CONCURRENT {
                    reply(request, 503, "busy");
                    continue;
                }
                busy.fetch_add(1, Ordering::Relaxed);
                let (task_shared, task_busy) = (Arc::clone(&shared), Arc::clone(&busy));
                let spawned = std::thread::Builder::new()
                    .name("voltaris-mcp-request".into())
                    .spawn(move || {
                        handle(request, &task_shared, port);
                        task_busy.fetch_sub(1, Ordering::Relaxed);
                    });
                if spawned.is_err() {
                    busy.fetch_sub(1, Ordering::Relaxed);
                }
            }
            Ok(None) => shared.check_idle(),
            Err(_) => break,
        }
    }
    // Requests still running finish on their own; the port closes when `server` drops.
}

fn handle(mut request: Request, shared: &Shared, port: u16) {
    if let Some((status, text)) = refuse(&request, shared, port) {
        reply(request, status, text);
        return;
    }
    if request.method() != &Method::Post {
        let mut response = Response::from_string("use POST").with_status_code(405);
        response.add_header(header("Allow", "POST"));
        let _ = request.respond(response);
        return;
    }
    let mut body = String::new();
    let read = request
        .as_reader()
        .take(MAX_BODY + 1)
        .read_to_string(&mut body);
    if read.is_err() || body.len() as u64 > MAX_BODY {
        reply(request, 413, "the body is too large or not text");
        return;
    }
    shared.touch();
    match rpc::handle(shared, &body) {
        Some(answer) => {
            let mut response = Response::from_string(answer);
            response.add_header(header("Content-Type", "application/json"));
            let _ = request.respond(response);
        }
        // Only notifications: nothing to say.
        None => {
            let _ = request.respond(Response::empty(StatusCode(202)));
        }
    }
}

/// Why the request is turned away, if it is: a status and a short text.
fn refuse(request: &Request, shared: &Shared, port: u16) -> Option<(u16, &'static str)> {
    if request.url().split('?').next() != Some(PATH) {
        return Some((404, "not found"));
    }
    // A web page that tries the server through the user's browser sends its own `Origin`, and
    // `Host` shows a DNS-rebinding page: both must name the loopback address.
    let host = value(request, "Host");
    if !host.is_some_and(|h| loopback_host(h, Some(port))) {
        return Some((403, "bad Host"));
    }
    if let Some(origin) = value(request, "Origin") {
        if !loopback_origin(origin) {
            return Some((403, "bad Origin"));
        }
    }
    let token = value(request, "Authorization").and_then(|a| a.strip_prefix("Bearer "));
    if !token.is_some_and(|t| same_secret(t, &shared.config.token)) {
        return Some((401, "bad or missing token"));
    }
    None
}

/// `127.0.0.1`, `localhost` or `[::1]`, with the port when one is given.
fn loopback_host(host: &str, port: Option<u16>) -> bool {
    let (name, given) = match host.rsplit_once(':') {
        Some((name, p)) if !name.ends_with(':') || name.starts_with('[') => (name, Some(p)),
        _ => (host, None),
    };
    let known = matches!(name, "127.0.0.1" | "localhost" | "[::1]");
    let port_ok = match (given, port) {
        (Some(p), Some(want)) => p.parse::<u16>().is_ok_and(|p| p == want),
        (Some(p), None) => p.parse::<u16>().is_ok(),
        (None, _) => true,
    };
    known && port_ok
}

fn loopback_origin(origin: &str) -> bool {
    origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .is_some_and(|rest| loopback_host(rest, None))
}

/// Compares in time that does not depend on where the texts differ.
fn same_secret(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
    }
    diff == 0
}

fn value<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request
        .headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str())
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("a valid header")
}

fn reply(request: Request, status: u16, text: &str) {
    let _ = request.respond(Response::from_string(text).with_status_code(status));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_loopback_is_a_host() {
        assert!(loopback_host("127.0.0.1:7424", Some(7424)));
        assert!(loopback_host("localhost:7424", Some(7424)));
        assert!(loopback_host("[::1]:7424", Some(7424)));
        assert!(!loopback_host("127.0.0.1:80", Some(7424)));
        assert!(!loopback_host("evil.example:7424", Some(7424)));
        assert!(!loopback_host("127.0.0.1.evil.example:7424", Some(7424)));
    }

    #[test]
    fn only_the_loopback_is_an_origin() {
        assert!(loopback_origin("http://localhost:1420"));
        assert!(loopback_origin("http://127.0.0.1"));
        assert!(!loopback_origin("https://evil.example"));
        assert!(!loopback_origin("null"));
    }

    #[test]
    fn secrets_compare_whole() {
        assert!(same_secret("abcdef", "abcdef"));
        assert!(!same_secret("abcdef", "abcdeg"));
        assert!(!same_secret("abc", "abcdef"));
        assert!(!same_secret("", "abcdef"));
    }
}
