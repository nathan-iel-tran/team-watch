use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use sha2::{Digest, Sha256};

pub const INDEX: &str = include_str!("../assets/index.html");
pub const APP_JS: &str = include_str!("../assets/app.js");
pub const APP_CSS: &str = include_str!("../assets/app.css");
pub const ICON: &str = include_str!("../assets/icon.svg");
pub const CHAT_JS: &str = include_str!("../assets/chat.js");
pub const CHAT_CSS: &str = include_str!("../assets/chat.css");
pub const BUILD: &str = env!("TEAM_WATCH_BUILD");

const BUILD_SLOT: &str = r#"<span data-foot="build"></span>"#;

const FONTS: [(&str, &[u8]); 5] = [
    (
        "Inter-Regular.subset.woff2",
        include_bytes!("../assets/fonts/Inter-Regular.subset.woff2"),
    ),
    (
        "Inter-Medium.subset.woff2",
        include_bytes!("../assets/fonts/Inter-Medium.subset.woff2"),
    ),
    (
        "Inter-SemiBold.subset.woff2",
        include_bytes!("../assets/fonts/Inter-SemiBold.subset.woff2"),
    ),
    (
        "IBMPlexMono-Regular-Latin1.woff2",
        include_bytes!("../assets/fonts/IBMPlexMono-Regular-Latin1.woff2"),
    ),
    (
        "IBMPlexMono-Medium-Latin1.woff2",
        include_bytes!("../assets/fonts/IBMPlexMono-Medium-Latin1.woff2"),
    ),
];

const STYLE_LINK: &str = r#"<link rel="stylesheet" href="/app.css">"#;
const SCRIPT_TAG: &str = r#"<script src="/app.js"></script>"#;
const ICON_HREF: &str = r#"href="/icon.svg""#;

pub fn font(name: &str) -> Option<&'static [u8]> {
    FONTS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

fn hash(text: &str) -> String {
    format!(
        "'sha256-{}'",
        STANDARD.encode(Sha256::digest(text.as_bytes()))
    )
}

fn escape_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        match c {
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn inline_fonts(css: &str) -> String {
    FONTS.iter().fold(css.to_owned(), |css, (name, bytes)| {
        let uri = format!("data:font/woff2;base64,{}", STANDARD.encode(bytes));
        css.replace(&format!("/fonts/{name}"), &uri)
    })
}

/// The index page with the build string in its footer.
pub fn index() -> String {
    with_build(INDEX)
}

/// The index page for a server started with `--chat`: the chat token in a `<meta>` tag and the chat
/// stylesheet and script, the script before `app.js` so it hears the first event stream. `token` must be hex.
pub fn index_with_chat(token: &str) -> String {
    const CHARSET: &str = r#"<meta charset="utf-8">"#;
    index()
        .replacen(
            CHARSET,
            &format!("{CHARSET}\n<meta name=\"team-watch-chat\" content=\"{token}\">"),
            1,
        )
        .replacen(
            STYLE_LINK,
            &format!("{STYLE_LINK}\n<link rel=\"stylesheet\" href=\"/chat.css\">"),
            1,
        )
        .replacen(
            SCRIPT_TAG,
            &format!("<script src=\"/chat.js\"></script>\n{SCRIPT_TAG}"),
            1,
        )
}

fn with_build(index: &str) -> String {
    index.replace(
        BUILD_SLOT,
        &format!(r#"<span data-foot="build">{BUILD}</span>"#),
    )
}

/// One self-contained HTML file: the page, its CSS, JS and fonts inlined, the model embedded, no event stream.
pub fn snapshot(model_json: &str) -> Result<String, String> {
    snapshot_of(INDEX, APP_CSS, APP_JS, model_json)
}

fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// `snapshot` over explicit assets. Line endings are normalised to LF first, because a browser hashes
/// inline script and style text after its own CRLF normalisation.
pub fn snapshot_of(index: &str, css: &str, js: &str, model_json: &str) -> Result<String, String> {
    let (index, css, js) = (lf(index), lf(css), lf(js));
    for marker in [STYLE_LINK, SCRIPT_TAG, ICON_HREF, BUILD_SLOT] {
        if !index.contains(marker) {
            return Err(format!("index.html lacks {marker}"));
        }
    }
    if js.contains("</script") || css.contains("</style") {
        return Err("app.js or app.css would end its own inline tag".to_owned());
    }
    let style = inline_fonts(&css);
    let csp = format!(
        "default-src 'none'; script-src {}; style-src {}; font-src data:; img-src data:; base-uri 'none'; form-action 'none'",
        hash(&js),
        hash(&style)
    );
    let head = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\n<style>{style}</style>"
    );
    let body = format!(
        "<script type=\"application/json\" id=\"model-data\">{}</script>\n<script>{js}</script>",
        escape_json(model_json)
    );
    let icon = format!(
        "href=\"data:image/svg+xml;base64,{}\"",
        STANDARD.encode(ICON)
    );
    Ok(with_build(&index)
        .replace(STYLE_LINK, &head)
        .replace(SCRIPT_TAG, &body)
        .replace(ICON_HREF, &icon))
}
