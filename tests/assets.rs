use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use jiff::tz::TimeZone;
use jiff::Timestamp;
use team_watch::live::Shared;
use team_watch::server::{Config, Server};

struct Reply {
    status: u16,
    head: String,
    body: Vec<u8>,
}

fn start() -> (u16, Server) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let now = Arc::new(|| "2026-12-16T21:00:00Z".parse::<Timestamp>().unwrap());
    let server = Server::start(listener, &Shared::new(), Config::new(now, TimeZone::UTC)).unwrap();
    (port, server)
}

fn get(port: u16, path: &str) -> Reply {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    let request =
        format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    Reply {
        status,
        head,
        body: raw[split + 4..].to_vec(),
    }
}

#[test]
fn serves_each_embedded_font_as_woff2() {
    let (port, server) = start();
    for name in [
        "Inter-Regular.subset.woff2",
        "Inter-Medium.subset.woff2",
        "Inter-SemiBold.subset.woff2",
        "IBMPlexMono-Regular-Latin1.woff2",
        "IBMPlexMono-Medium-Latin1.woff2",
    ] {
        let reply = get(port, &format!("/fonts/{name}"));
        assert_eq!(reply.status, 200, "{name}");
        assert!(reply.head.contains("font/woff2"), "{name}: {}", reply.head);
        assert_eq!(&reply.body[..4], b"wOF2", "{name}");
        assert!(reply.head.contains("Content-Security-Policy"), "{name}");
    }
    server.stop();
}

#[test]
fn unknown_font_paths_are_404() {
    let (port, server) = start();
    for path in ["/fonts/nope.woff2", "/fonts/../Cargo.toml", "/fonts/"] {
        assert_eq!(get(port, path).status, 404, "{path}");
    }
    server.stop();
}

#[test]
fn page_assets_are_served_with_their_types() {
    let (port, server) = start();
    let icon = get(port, "/icon.svg");
    assert_eq!(icon.status, 200);
    assert!(icon.head.contains("image/svg+xml"));
    let page = String::from_utf8(get(port, "/").body).unwrap();
    assert!(page.contains(r#"<script src="/app.js"></script>"#));
    assert!(!page.contains("style="), "no inline style attributes");
    let css = String::from_utf8(get(port, "/app.css").body).unwrap();
    assert!(css.contains("/fonts/Inter-Regular.subset.woff2"));
    server.stop();
}

#[test]
fn serves_the_active_sprite_sheet_under_its_rev_and_nothing_else() {
    let (port, server) = start();
    let sheet = team_watch::sprites::Sheet::default_sheet();
    let reply = get(port, &format!("/sprites/{}.png", sheet.rev()));
    assert_eq!(reply.status, 200);
    assert!(reply.head.contains("image/png"), "{}", reply.head);
    assert!(reply.head.contains("Content-Security-Policy"));
    assert_eq!(reply.body, sheet.png);
    for path in [
        "/sprites/0000000000000000.png",
        "/sprites/",
        "/sprites/sheet.png",
        "/sprites/../Cargo.toml",
    ] {
        assert_eq!(get(port, path).status, 404, "{path}");
    }
    server.stop();
}
