//! Lets a browser in the network in. A page cannot add a header to its WebSocket, nor read why one
//! was refused, so it asks here first: whether it needs the code, and for the token in return for
//! the code. The browser keeps the token as a cookie and sends it with the WebSocket.

use super::request::Request;
use super::respond;
use lumeton_engine::remote_key::{RemoteCode, RemoteKey};
use std::io::Write;
use std::net::TcpStream;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

pub(super) const PATH: &str = "/remote-code";

/// Browsers send a cookie to every port of a computer, so the name must be Lumeton's own.
const COOKIE: &str = "lumeton-remote-token";
/// 400 days, the longest a browser keeps a cookie.
const COOKIE_SECONDS: u32 = 400 * 24 * 60 * 60;
/// Trying every code then takes more than eleven days.
const BETWEEN_ATTEMPTS: Duration = Duration::from_secs(1);

/// Counts the codes typed on all devices of the network together, because one device can have many
/// addresses.
#[derive(Default)]
pub(super) struct Attempts {
    last: Mutex<Option<Instant>>,
}

impl Attempts {
    /// False when the last attempt is less than a second ago. A refused one does not count, else a
    /// device that keeps asking would shut out everyone for good.
    fn take(&self, now: Instant) -> bool {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let too_soon =
            last.is_some_and(|last| now.saturating_duration_since(last) < BETWEEN_ATTEMPTS);
        if !too_soon {
            *last = Some(now);
        }
        !too_soon
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Right,
    Wrong,
    TooSoon,
}

fn judge(typed: RemoteCode, key: &RemoteKey, attempts: &Attempts, now: Instant) -> Verdict {
    if !attempts.take(now) {
        Verdict::TooSoon
    } else if typed == key.code() {
        Verdict::Right
    } else {
        Verdict::Wrong
    }
}

/// The token a browser got for the code.
pub(super) fn token(request: &Request) -> Option<&str> {
    request.header("cookie")?.split(';').find_map(|cookie| {
        let (name, value) = cookie.split_once('=')?;
        (name.trim() == COOKIE).then_some(value.trim())
    })
}

/// `GET` tells whether the browser may connect, `POST` takes the six digits. `key` is `None` while
/// remote access is off.
pub(super) fn serve(
    stream: &mut TcpStream,
    request: Request,
    may_connect: bool,
    key: Option<&RemoteKey>,
    attempts: &Attempts,
    deadline: Instant,
) {
    match request.method.as_str() {
        "GET" if may_connect => let_in(stream, None),
        "GET" => respond(stream, "403 Forbidden", "Lumeton needs the code."),
        "POST" => {
            // Read before any answer: a socket closed with unread bytes can lose its answer.
            let body = request.read_body(stream, RemoteCode::DIGITS, deadline);
            let typed = body
                .ok()
                .and_then(|body| RemoteCode::parse(std::str::from_utf8(&body).ok()?));
            let Some(typed) = typed else {
                respond(stream, "400 Bad Request", "The code is six digits.");
                return;
            };
            let Some(key) = key else {
                respond(stream, "404 Not Found", "Remote access is off.");
                return;
            };
            match judge(typed, key, attempts, Instant::now()) {
                Verdict::Right => let_in(stream, Some(key)),
                Verdict::Wrong => respond(stream, "403 Forbidden", "Wrong code."),
                Verdict::TooSoon => respond(
                    stream,
                    "429 Too Many Requests",
                    "Lumeton takes one code per second.",
                ),
            }
        }
        _ => respond(
            stream,
            "405 Method Not Allowed",
            "Lumeton takes the code by POST.",
        ),
    }
}

/// With the cookie of `key` for a browser that typed the code. Not `Secure`, because the UI comes
/// over plain HTTP.
fn let_in(stream: &mut TcpStream, key: Option<&RemoteKey>) {
    let cookie = key.map_or_else(String::new, |key| {
        format!(
            "Set-Cookie: {COOKIE}={}; Path=/; Max-Age={COOKIE_SECONDS}; HttpOnly; SameSite=Strict\r\n",
            key.token().as_str()
        )
    });
    let answer = format!(
        "HTTP/1.1 204 No Content\r\n{cookie}Cache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    // The device may be gone already.
    let _ = stream.write_all(answer.as_bytes());
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use lumeton_engine::prefs::PrefsFile;

    /// From a prefs file, because the engine makes only random ones.
    pub(in super::super) fn key(code: &str, token_digit: char) -> RemoteKey {
        let token = token_digit.to_string().repeat(64);
        let file = format!(
            r#"{{"formatVersion":1,"prefs":{{"tickHz":44.0,"lightAheadMs":30,"dmxOutputs":[],"programControl":{{"input":null,"channels":{{"kind":"omni"}}}},"tempo":"markers","controllers":[],"remoteAccess":true}},"console":{{"blackout":false,"audioVolume":1.0,"audioMuted":false,"locked":false}},"remoteKey":{{"code":"{code}","token":"{token}"}}}}"#
        );
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("prefs.json");
        std::fs::write(&path, file).unwrap();
        let file: PrefsFile = lumeton_engine::prefs::read_file(&path).unwrap().unwrap();
        file.remote_key.unwrap()
    }

    #[test]
    fn one_code_per_second_is_judged_right_and_wrong_alike() {
        let key = key("048291", 'a');
        let attempts = Attempts::default();
        let start = Instant::now();
        let right = RemoteCode::parse("048291").unwrap();
        let wrong = RemoteCode::parse("048292").unwrap();
        for (millis, typed, verdict) in [
            (0, wrong, Verdict::Wrong),
            (400, right, Verdict::TooSoon),
            (999, wrong, Verdict::TooSoon),
            (1000, right, Verdict::Right),
            (1500, right, Verdict::TooSoon),
            (2000, wrong, Verdict::Wrong),
        ] {
            let now = start + Duration::from_millis(millis);
            assert_eq!(judge(typed, &key, &attempts, now), verdict, "{millis} ms");
        }
    }
}
