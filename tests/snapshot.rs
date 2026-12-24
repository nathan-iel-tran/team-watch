use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use sha2::{Digest, Sha256};
use team_watch::page;

fn between<'a>(html: &'a str, open: &str, close: &str) -> &'a str {
    let start = html.find(open).unwrap() + open.len();
    let end = start + html[start..].find(close).unwrap();
    &html[start..end]
}

fn hash(text: &str) -> String {
    format!(
        "'sha256-{}'",
        STANDARD.encode(Sha256::digest(text.as_bytes()))
    )
}

const MODEL: &str = r#"{"title":"</script><script>alert(1)</script> & <b> "}"#;

#[test]
fn csp_meta_holds_the_hashes_of_the_one_inline_script_and_style() {
    let html = page::snapshot(MODEL).unwrap();
    let meta = between(
        &html,
        "http-equiv=\"Content-Security-Policy\" content=\"",
        "\"",
    );
    let script = between(&html, "<script>", "</script>");
    let style = between(&html, "<style>", "</style>");
    assert!(meta.starts_with("default-src 'none'"), "{meta}");
    assert!(
        meta.contains(&format!("script-src {};", hash(script))),
        "{meta}"
    );
    assert!(
        meta.contains(&format!("style-src {};", hash(style))),
        "{meta}"
    );
    assert!(meta.contains("font-src data:"));
    assert_eq!(html.matches("<script").count(), 2);
    assert_eq!(html.matches("<style").count(), 1);
}

#[test]
fn the_model_cannot_leave_its_data_block() {
    let json =
        serde_json::json!({"title": "</script><script>alert(1)</script> & <b>\u{2028}\u{2029}"})
            .to_string();
    let html = page::snapshot(&json).unwrap();
    let block = between(&html, "id=\"model-data\">", "</script>");
    for raw in ['<', '>', '&', '\u{2028}', '\u{2029}'] {
        assert!(!block.contains(raw), "{raw:?} left the block");
    }
    let parsed: serde_json::Value = serde_json::from_str(block).unwrap();
    assert_eq!(
        parsed["title"],
        serde_json::from_str::<serde_json::Value>(&json).unwrap()["title"]
    );
}

#[test]
fn it_is_self_contained() {
    let html = page::snapshot("{}").unwrap();
    assert!(!html.contains("/fonts/"), "fonts are inlined");
    assert!(!html.contains("src=\"/"), "no external script");
    assert!(
        !html.contains("rel=\"stylesheet\""),
        "no external stylesheet"
    );
    assert!(!html.contains("href=\"/"), "no external link");
    assert_eq!(html.matches("data:font/woff2;base64,").count(), 5);
    assert!(html.contains("data:image/svg+xml;base64,"));
}

#[test]
fn a_crlf_checkout_still_hashes_what_the_browser_reads() {
    let crlf = |s: &str| s.replace("\r\n", "\n").replace('\n', "\r\n");
    let html = page::snapshot_of(
        &crlf(page::INDEX),
        &crlf(page::APP_CSS),
        &crlf(page::APP_JS),
        "{}",
    )
    .unwrap();
    assert!(!html.contains('\r'), "line endings are normalised");
    let meta = between(
        &html,
        "http-equiv=\"Content-Security-Policy\" content=\"",
        "\"",
    );
    assert!(meta.contains(&format!(
        "script-src {};",
        hash(between(&html, "<script>", "</script>"))
    )));
    assert!(meta.contains(&format!(
        "style-src {};",
        hash(between(&html, "<style>", "</style>"))
    )));
}
