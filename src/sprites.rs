use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// The roles in sheet row order.
pub const ROLES: [&str; 8] = [
    "chief",
    "eng",
    "designer",
    "reviewer",
    "security",
    "mechanic",
    "librarian",
    "miner",
];

/// The sprite states in the order their frames follow each other in a row.
pub const STATES: [&str; 4] = ["idle", "working", "blocked", "done"];

/// Width and height of one cell in pixels.
pub const CELL: u32 = 16;

const MAX_SHEET_BYTES: u64 = 1024 * 1024;
const MAX_FRAMES_BYTES: u64 = 64 * 1024;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

pub const DEFAULT_URL: &str = "/sprites/default.png";

const DEFAULT_PNG: &[u8] = include_bytes!("../assets/sprites/sheet.png");
const DEFAULT_FRAMES: &str = include_str!("../assets/sprites/frames.json");

/// Frame counts: role, then state.
pub type Frames = BTreeMap<String, BTreeMap<String, u32>>;

/// The sheet the page draws, and why a configured one was not used.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub png: Vec<u8>,
    pub frames: Frames,
    pub cols: u32,
    pub custom: bool,
    pub error: Option<String>,
}

/// What the model says about the sheet.
#[derive(Debug, Serialize)]
pub struct Info {
    pub source: &'static str,
    pub error: Option<String>,
    pub sheet: String,
    pub cols: u32,
    pub frames: Frames,
    pub fallback: Option<Fallback>,
}

/// The built-in sheet, for a page that cannot decode a custom one.
#[derive(Debug, Serialize)]
pub struct Fallback {
    pub sheet: String,
    pub cols: u32,
    pub frames: Frames,
}

/// CRC-32 as PNG chunks use it.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

impl Sheet {
    /// The sheet that ships with team-watch.
    pub fn default_sheet() -> Self {
        let (cols, frames) = check(DEFAULT_PNG, DEFAULT_FRAMES)
            .unwrap_or_else(|e| unreachable!("the shipped sprite sheet is invalid: {e}"));
        Self {
            png: DEFAULT_PNG.to_vec(),
            frames,
            cols,
            custom: false,
            error: None,
        }
    }

    /// The sheet the `sprites` value of `config.json` asks for; a value of the wrong type is the
    /// default sheet with the reason.
    pub fn from_config(sprites: Option<&serde_json::Value>, base: &Path) -> Self {
        use serde_json::Value;
        let wrong = |why: String| Self {
            error: Some(why),
            ..Self::default_sheet()
        };
        let object = match sprites {
            None | Some(Value::Null) => return Self::default_sheet(),
            Some(Value::Object(object)) => object,
            Some(other) => {
                return wrong(format!(
                    "sprites: want an object with a path, got {}",
                    json_kind(other)
                ))
            }
        };
        match object.get("path") {
            None | Some(Value::Null) => Self::default_sheet(),
            Some(Value::String(path)) => Self::load(Some(path), base),
            Some(other) => wrong(format!(
                "sprites.path: want a string, got {}",
                json_kind(other)
            )),
        }
    }

    /// The directory's sheet when `path` is set and valid, else the default with the reason.
    /// A relative `path` is taken from `base`.
    pub fn load(path: Option<&str>, base: &Path) -> Self {
        let Some(path) = path else {
            return Self::default_sheet();
        };
        let dir = base.join(path);
        match read_dir(&dir) {
            Ok((png, frames, cols)) => Self {
                png,
                frames,
                cols,
                custom: true,
                error: None,
            },
            Err(why) => Self {
                error: Some(format!("sprites.path {path:?}: {why}")),
                ..Self::default_sheet()
            },
        }
    }

    /// A short digest of the sheet bytes, the name of its URL.
    pub fn rev(&self) -> String {
        Sha256::digest(&self.png)
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    pub fn data_uri(&self) -> String {
        format!("data:image/png;base64,{}", STANDARD.encode(&self.png))
    }

    pub fn default_png() -> &'static [u8] {
        DEFAULT_PNG
    }

    pub fn info(&self) -> Info {
        let fallback = self.custom.then(|| {
            let default = Self::default_sheet();
            Fallback {
                sheet: DEFAULT_URL.to_string(),
                cols: default.cols,
                frames: default.frames,
            }
        });
        Info {
            fallback,
            source: if self.custom { "custom" } else { "default" },
            error: self.error.clone(),
            sheet: format!("/sprites/{}.png", self.rev()),
            cols: self.cols,
            frames: self.frames.clone(),
        }
    }
}

fn json_kind(value: &serde_json::Value) -> &'static str {
    use serde_json::Value;
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

fn read_capped(file: &Path, cap: u64) -> Result<Vec<u8>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
    let meta = fs::metadata(file).map_err(|e| fail(&e))?;
    if !meta.is_file() {
        return Err(fail(&"not a regular file"));
    }
    let handle = fs::File::open(file).map_err(|e| fail(&e))?;
    let mut bytes = Vec::new();
    handle
        .take(cap + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| fail(&e))?;
    if bytes.len() as u64 > cap {
        return Err(fail(&format!("larger than {cap} bytes")));
    }
    Ok(bytes)
}

fn read_dir(dir: &Path) -> Result<(Vec<u8>, Frames, u32), String> {
    let png = read_capped(&dir.join("sheet.png"), MAX_SHEET_BYTES)?;
    let json = read_capped(&dir.join("frames.json"), MAX_FRAMES_BYTES)?;
    let json = String::from_utf8(json).map_err(|e| format!("frames.json: {e}"))?;
    let (cols, frames) = check(&png, &json).map_err(|e| e.to_string())?;
    Ok((png, frames, cols))
}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn png_width(png: &[u8]) -> Result<u32, String> {
    if png.len() < 8 || png[..8] != PNG_SIGNATURE {
        return Err("sheet.png is not a PNG".into());
    }
    let mut at = 8;
    let mut width = None;
    let mut first = true;
    let mut indexed = false;
    let mut palette = false;
    let mut pixels = false;
    loop {
        let head = png
            .get(at..at + 8)
            .ok_or("sheet.png is cut off before IEND")?;
        let (len, kind) = (be32(head) as usize, &head[4..8]);
        let end = at
            .checked_add(12)
            .and_then(|n| n.checked_add(len))
            .filter(|end| *end <= png.len())
            .ok_or("sheet.png is cut off inside a chunk")?;
        if be32(&png[end - 4..]) != crc32(&png[at + 4..end - 4]) {
            return Err(format!(
                "sheet.png has a bad checksum in its {} chunk",
                String::from_utf8_lossy(kind)
            ));
        }
        if first {
            if kind != b"IHDR" || len != 13 {
                return Err("sheet.png does not start with IHDR".into());
            }
            first = false;
            indexed = png[at + 17] == 3;
            let data = &png[at + 8..at + 21];
            let (w, h) = (be32(data), be32(&data[4..]));
            let legal = match data[9] {
                0 => matches!(data[8], 1 | 2 | 4 | 8 | 16),
                2 | 4 | 6 => matches!(data[8], 8 | 16),
                3 => matches!(data[8], 1 | 2 | 4 | 8),
                _ => false,
            };
            if !legal || data[10] != 0 || data[11] != 0 || data[12] > 1 {
                return Err("sheet.png has an unsupported PNG header".into());
            }
            if h != CELL * ROLES.len() as u32 {
                return Err(format!(
                    "sheet.png is {h} px high, want {} (one 16 px row per role)",
                    CELL * ROLES.len() as u32
                ));
            }
            if w == 0 || w % CELL != 0 {
                return Err(format!("sheet.png is {w} px wide, want a multiple of 16"));
            }
            width = Some(w);
        }
        if kind == b"PLTE" {
            palette = true;
        }
        if kind == b"IDAT" {
            if indexed && !palette {
                return Err("sheet.png has pixel data before its PLTE palette".into());
            }
            pixels = true;
        }
        if kind == b"IEND" {
            if !pixels {
                return Err("sheet.png has no IDAT pixel data".into());
            }
            return width.ok_or_else(|| "sheet.png has no IHDR".to_string());
        }
        at = end;
    }
}

fn check(png: &[u8], json: &str) -> Result<(u32, Frames), String> {
    let cols = png_width(png)? / CELL;
    let frames: Frames = serde_json::from_str(json).map_err(|e| format!("frames.json: {e}"))?;
    for role in ROLES {
        let states = frames
            .get(role)
            .ok_or_else(|| format!("frames.json has no entry for {role}"))?;
        let mut total: u64 = 0;
        for state in STATES {
            let n = *states
                .get(state)
                .ok_or_else(|| format!("frames.json has no {state} count for {role}"))?;
            if n == 0 {
                return Err(format!("frames.json: {role} {state} must be at least 1"));
            }
            total += u64::from(n);
        }
        if total > u64::from(cols) {
            return Err(format!(
                "frames.json: {role} has {total} frames but the sheet is {cols} cells wide"
            ));
        }
    }
    Ok((cols, frames))
}
