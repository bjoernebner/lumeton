//! The files of the built UI, for a browser.

use super::request::Request;
use super::respond;
use crate::host_log::{Area, host_log};
use std::fs;
use std::io::{self, Write};
use std::net::TcpStream;
use std::path::PathBuf;

/// From `npm run build`; the desktop shell names it with `--ui`.
pub(super) struct UiFiles {
    root: PathBuf,
}

impl UiFiles {
    pub(super) fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// `None` for a path that would leave the folder or that the UI does not use (`%`-escapes,
    /// backslashes).
    fn file(&self, path: &str) -> Option<PathBuf> {
        let path = path.split(['?', '#']).next().unwrap_or_default();
        let path = path.strip_prefix('/')?;
        let path = if path.is_empty() { "index.html" } else { path };
        let mut file = self.root.clone();
        for part in path.split('/') {
            let plain =
                !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', '%', ':']);
            if !plain {
                return None;
            }
            file.push(part);
        }
        Some(file)
    }
}

/// For the kinds of files the UI build has.
fn content_type(file: &std::path::Path) -> &'static str {
    match file.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub(super) fn serve(stream: &mut TcpStream, request: &Request, files: &UiFiles) {
    if request.method != "GET" {
        respond(
            stream,
            "405 Method Not Allowed",
            "Lumeton only hands out its UI.",
        );
        return;
    }
    let Some(file) = files.file(&request.path) else {
        respond(stream, "404 Not Found", "Lumeton has no such file.");
        return;
    };
    let body = match fs::read(&file) {
        Ok(body) => body,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            respond(stream, "404 Not Found", "Lumeton has no such file.");
            return;
        }
        Err(error) => {
            host_log(
                Area::Server,
                format_args!("UI file {} could not be read: {error}", file.display()),
            );
            respond(stream, "500 Internal Server Error", &error.to_string());
            return;
        }
    };
    // Each build names its scripts anew, so the page must never come from a cache.
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        content_type(&file),
        body.len()
    );
    // The device may be gone already.
    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(&body));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_names_a_file_inside_the_ui_folder_or_none() {
        let files = UiFiles::new(PathBuf::from("/ui"));
        for (path, file) in [
            ("/", Some("/ui/index.html")),
            ("/?program=2", Some("/ui/index.html")),
            ("/assets/index-1a2b.js", Some("/ui/assets/index-1a2b.js")),
            ("/brand/icons/icon.png", Some("/ui/brand/icons/icon.png")),
            ("/../prefs.json", None),
            ("/assets/../../prefs.json", None),
            ("/%2e%2e/prefs.json", None),
            ("/assets//index.js", None),
            ("/..\\prefs.json", None),
            ("/C:/prefs.json", None),
            ("assets/index.js", None),
        ] {
            assert_eq!(files.file(path), file.map(PathBuf::from), "{path}");
        }
    }
}
