//! The HTTP request a connection opens with, and who may come in with it.

use std::io::{self, Read};
use std::net::TcpStream;
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

/// Longer than any request of a browser for the UI.
const MAX_REQUEST: usize = 16 * 1024;
/// More than a browser sends.
const MAX_HEADERS: usize = 64;

#[derive(Debug, thiserror::Error)]
pub(super) enum RequestError {
    #[error("the connection closed before its request was complete")]
    Closed,
    #[error("the request could not be read: {0}")]
    Read(#[from] io::Error),
    #[error("the request is not valid HTTP: {0}")]
    Invalid(#[from] httparse::Error),
    #[error("the request is longer than {MAX_REQUEST} bytes")]
    TooLong,
    #[error("the request did not come in time")]
    TooSlow,
    #[error("the body is not the {0} bytes it must be")]
    BodyLength(usize),
}

/// The parts of a request the host needs.
pub(super) struct Request {
    pub method: String,
    pub path: String,
    headers: Vec<(String, String)>,
    /// What came after the request. A WebSocket client may send its first frame before it hears the
    /// answer.
    pub after: Vec<u8>,
}

impl Request {
    /// Reads the head of the request. All of it must be there by `deadline`, so a device that sends
    /// a byte now and then does not keep its thread.
    pub(super) fn read(stream: &mut TcpStream, deadline: Instant) -> Result<Self, RequestError> {
        let mut received = Vec::with_capacity(1024);
        let mut chunk = [0_u8; 1024];
        loop {
            if Instant::now() >= deadline {
                return Err(RequestError::TooSlow);
            }
            let read = stream.read(&mut chunk)?;
            if read == 0 {
                return Err(RequestError::Closed);
            }
            received.extend(chunk.iter().take(read));
            if let Some(request) = Self::parse(&received)? {
                return Ok(request);
            }
            if received.len() > MAX_REQUEST {
                return Err(RequestError::TooLong);
            }
        }
    }

    /// `None` while the head is not complete.
    fn parse(received: &[u8]) -> Result<Option<Self>, RequestError> {
        let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
        let mut parsed = httparse::Request::new(&mut headers);
        let httparse::Status::Complete(length) = parsed.parse(received)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            method: parsed.method.unwrap_or_default().to_string(),
            path: parsed.path.unwrap_or_default().to_string(),
            headers: parsed
                .headers
                .iter()
                .map(|header| {
                    let value = String::from_utf8_lossy(header.value).into_owned();
                    (header.name.to_ascii_lowercase(), value)
                })
                .collect(),
            after: received.iter().skip(length).copied().collect(),
        }))
    }

    /// The body, which must be exactly `length` bytes. A longer one is refused by its header, before
    /// it is read.
    pub(super) fn read_body(
        self,
        stream: &mut impl Read,
        length: usize,
        deadline: Instant,
    ) -> Result<Vec<u8>, RequestError> {
        let announced = self.header("content-length").map(str::parse::<usize>);
        if announced != Some(Ok(length)) {
            return Err(RequestError::BodyLength(length));
        }
        let mut body = self.after;
        let mut chunk = [0_u8; 64];
        while body.len() < length {
            if Instant::now() >= deadline {
                return Err(RequestError::TooSlow);
            }
            let read = stream.read(&mut chunk)?;
            if read == 0 {
                return Err(RequestError::Closed);
            }
            body.extend(chunk.iter().take(read));
        }
        if body.len() > length {
            return Err(RequestError::BodyLength(length));
        }
        Ok(body)
    }

    /// Names are compared without case.
    pub(super) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, value)| value.as_str())
    }

    /// With its port.
    pub(super) fn host(&self) -> &str {
        self.header("host").unwrap_or_default()
    }

    /// The page a WebSocket comes from. Browsers always send it, other programs need not.
    pub(super) fn origin(&self) -> Option<&str> {
        self.header("origin")
    }

    pub(super) fn wants_websocket(&self) -> bool {
        self.header("upgrade")
            .is_some_and(|upgrade| upgrade.eq_ignore_ascii_case("websocket"))
    }
}

/// Whether the host was addressed by an IP address or as `localhost`. Names are refused, because
/// whoever owns a name can point it at this computer.
pub(super) fn names_host_by_address(host: &str) -> bool {
    host.parse::<SocketAddr>().is_ok()
        || host.parse::<IpAddr>().is_ok()
        || host == "localhost"
        || host
            .strip_prefix("localhost:")
            .is_some_and(|port| port.parse::<u16>().is_ok())
}

/// What the desktop shell writes in place of `file://`, which every page saved on this computer has too.
/// No browser lets a page choose its origin.
const DESKTOP_ORIGIN: &str = "lumeton://desktop";

/// Whether a WebSocket from the page `origin` may reach the engine: a page this host served, the
/// desktop app, or the development server. Any other website or local page may not.
pub(super) fn origin_may_connect(
    origin: Option<&str>,
    host: &str,
    from_this_computer: bool,
    dev_origin: Option<&str>,
) -> bool {
    let Some(origin) = origin else {
        // Not a browser, and a program could send any origin anyway.
        return true;
    };
    if origin.strip_prefix("http://") == Some(host) {
        return true;
    }
    from_this_computer && (origin == DESKTOP_ORIGIN || dev_origin == Some(origin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_read_with_its_headers_and_what_came_after_it() {
        let head =
            b"GET /assets/a.js HTTP/1.1\r\nHost: 192.168.1.5:9847\r\nUpgrade: WebSocket\r\n\r\nxy";
        assert!(Request::parse(&head[..20]).unwrap().is_none());
        let request = Request::parse(head).unwrap().unwrap();
        assert_eq!(request.method, "GET");
        assert_eq!(request.path, "/assets/a.js");
        assert_eq!(request.host(), "192.168.1.5:9847");
        assert!(request.wants_websocket());
        assert_eq!(request.origin(), None);
        assert_eq!(request.after, b"xy");
    }

    #[test]
    fn a_body_has_exactly_the_length_it_must_have() {
        let body = |headers: &str, after: &str, later: &str| {
            let head = format!("POST / HTTP/1.1\r\n{headers}\r\n{after}");
            let request = Request::parse(head.as_bytes()).unwrap().unwrap();
            let deadline = Instant::now() + std::time::Duration::from_secs(5);
            request.read_body(&mut later.as_bytes(), 6, deadline).ok()
        };
        let six = "Content-Length: 6\r\n";
        assert_eq!(body(six, "048291", ""), Some(b"048291".to_vec()));
        assert_eq!(body(six, "048", "291"), Some(b"048291".to_vec()));
        for (headers, after, later) in [
            ("", "048291", ""),
            ("Content-Length: 7\r\n", "0482910", ""),
            ("Content-Length: 99999999999999999999999\r\n", "048291", ""),
            (
                "Transfer-Encoding: chunked\r\n",
                "6\r\n048291\r\n0\r\n\r\n",
                "",
            ),
            (six, "0482910", ""),
            (six, "048", "2910"),
            (six, "048", ""),
        ] {
            assert_eq!(
                body(headers, after, later),
                None,
                "{headers} {after} {later}"
            );
        }
    }

    #[test]
    fn the_host_is_named_by_its_address() {
        for (host, by_address) in [
            ("192.168.1.5:9847", true),
            ("192.168.1.5", true),
            ("[fe80::1]:9847", true),
            ("localhost:9847", true),
            ("localhost", true),
            ("lumeton.example.com:9847", false),
            ("localhost.example.com", false),
            ("", false),
        ] {
            assert_eq!(names_host_by_address(host), by_address, "{host}");
        }
    }

    #[test]
    fn a_websocket_comes_from_the_lumeton_ui_only() {
        let lan = "192.168.1.5:9847";
        let dev = Some("http://127.0.0.1:5173");
        for (origin, host, from_this_computer, dev_origin, allowed) in [
            // The page this host served, on the network or on this computer.
            (Some("http://192.168.1.5:9847"), lan, false, None, true),
            (
                Some("http://127.0.0.1:9847"),
                "127.0.0.1:9847",
                true,
                None,
                true,
            ),
            // The desktop app, and the development server if it is named.
            (Some(DESKTOP_ORIGIN), "127.0.0.1:9847", true, None, true),
            (dev, "127.0.0.1:9847", true, dev, true),
            // A program that is no browser.
            (None, lan, false, None, true),
            // A website, a page of another device, another local page, and the development server
            // if it is not named.
            (
                Some("https://example.com"),
                "127.0.0.1:9847",
                true,
                None,
                false,
            ),
            (Some("http://192.168.1.1"), lan, false, None, false),
            (dev, "127.0.0.1:9847", true, None, false),
            (
                Some("http://localhost:5173"),
                "127.0.0.1:9847",
                true,
                dev,
                false,
            ),
            (dev, lan, false, dev, false),
            (Some(DESKTOP_ORIGIN), lan, false, None, false),
            // A page saved on this computer.
            (Some("file://"), "127.0.0.1:9847", true, None, false),
            (Some("null"), "127.0.0.1:9847", true, None, false),
        ] {
            assert_eq!(
                origin_may_connect(origin, host, from_this_computer, dev_origin),
                allowed,
                "{origin:?} {host} {from_this_computer} {dev_origin:?}"
            );
        }
    }
}
