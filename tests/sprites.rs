#[path = "../scripts/sprites/draw.rs"]
mod draw;

use std::fs;
use std::path::Path;

use team_watch::sprites::{crc32, Sheet, ROLES, STATES};

fn asset(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/sprites")
            .join(name),
    )
    .unwrap()
}

fn custom_dir(png: &[u8], frames: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("sheet.png"), png).unwrap();
    fs::write(dir.path().join("frames.json"), frames).unwrap();
    dir
}

fn rejected(dir: &Path, path: &str, reason: &str) {
    let sheet = Sheet::load(Some(path), dir);
    assert!(!sheet.custom, "{path} was accepted");
    let error = sheet.error.clone().expect("a reason");
    assert!(error.contains(reason), "{error:?} lacks {reason:?}");
    assert!(error.contains(&format!("sprites.path {path:?}")), "{error}");
    assert_eq!(sheet.png, Sheet::default_sheet().png);
}

#[test]
fn the_default_sheet_loads_with_every_role_and_state() {
    let sheet = Sheet::load(None, Path::new("/nonexistent"));
    assert!(!sheet.custom);
    assert_eq!(sheet.error, None);
    assert_eq!(sheet.cols, 10);
    for role in ROLES {
        for state in STATES {
            assert!(sheet.frames[role][state] >= 1, "{role} {state}");
        }
    }
    let info = sheet.info();
    assert_eq!(info.source, "default");
    assert_eq!(info.sheet, format!("/sprites/{}.png", sheet.rev()));
}

#[test]
fn the_checked_in_default_sheet_is_what_the_generator_writes() {
    let (png, frames) = draw::sheet();
    assert_eq!(
        asset("sheet.png"),
        png,
        "run: cargo run --example make_sprites"
    );
    assert_eq!(
        String::from_utf8(asset("frames.json")).unwrap(),
        frames,
        "run: cargo run --example make_sprites"
    );
}

#[test]
fn sprites_path_replaces_the_default() {
    let frames = r#"{
      "chief": {"idle": 1, "working": 1, "blocked": 1, "done": 1},
      "eng": {"idle": 1, "working": 1, "blocked": 1, "done": 1},
      "designer": {"idle": 1, "working": 1, "blocked": 1, "done": 1},
      "reviewer": {"idle": 1, "working": 1, "blocked": 1, "done": 1},
      "security": {"idle": 1, "working": 1, "blocked": 1, "done": 1},
      "mechanic": {"idle": 1, "working": 1, "blocked": 1, "done": 1},
      "librarian": {"idle": 1, "working": 1, "blocked": 1, "done": 1},
      "miner": {"idle": 1, "working": 1, "blocked": 1, "done": 1}
    }"#;
    let dir = custom_dir(&asset("sheet.png"), frames);
    let sheet = Sheet::load(Some(dir.path().to_str().unwrap()), Path::new("/elsewhere"));
    assert!(sheet.custom);
    assert_eq!(sheet.error, None);
    assert_eq!(sheet.frames["eng"]["idle"], 1);
    assert_eq!(sheet.info().source, "custom");
}

#[test]
fn a_relative_path_is_taken_from_the_config_directory() {
    let base = tempfile::tempdir().unwrap();
    let inner = base.path().join("art");
    fs::create_dir(&inner).unwrap();
    fs::write(inner.join("sheet.png"), asset("sheet.png")).unwrap();
    fs::write(inner.join("frames.json"), asset("frames.json")).unwrap();
    let sheet = Sheet::load(Some("art"), base.path());
    assert!(sheet.custom, "{:?}", sheet.error);
}

#[test]
fn a_missing_directory_or_file_names_the_file() {
    let base = tempfile::tempdir().unwrap();
    rejected(base.path(), "nope", "sheet.png");
    fs::create_dir(base.path().join("half")).unwrap();
    fs::write(base.path().join("half/sheet.png"), asset("sheet.png")).unwrap();
    rejected(base.path(), "half", "frames.json");
}

#[test]
fn a_file_that_is_not_a_png_is_refused() {
    let dir = custom_dir(
        b"not a png at all",
        &String::from_utf8(asset("frames.json")).unwrap(),
    );
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "not a PNG");
}

#[test]
fn a_corrupt_or_cut_png_is_refused() {
    let frames = String::from_utf8(asset("frames.json")).unwrap();
    let mut flipped = asset("sheet.png");
    flipped[40] ^= 0xff;
    let dir = custom_dir(&flipped, &frames);
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "bad checksum");
    let mut cut = asset("sheet.png");
    cut.truncate(cut.len() - 20);
    let dir = custom_dir(&cut, &frames);
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "cut off");
}

#[test]
fn bad_frames_are_refused_with_the_reason() {
    let png = asset("sheet.png");
    let dir = custom_dir(&png, "{not json");
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "frames.json");
    let dir = custom_dir(&png, r#"{"chief": {"idle": 1}}"#);
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "chief");
    let full = String::from_utf8(asset("frames.json")).unwrap();
    let too_wide = full.replace("\"idle\": 2", "\"idle\": 9");
    let dir = custom_dir(&png, &too_wide);
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "cells wide");
    let zero = full.replace("\"idle\": 2", "\"idle\": 0");
    let dir = custom_dir(&png, &zero);
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "at least 1");
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut body = kind.to_vec();
    body.extend(data);
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend(&body);
    out.extend(crc32(&body).to_be_bytes());
    out
}

struct Header {
    width: u32,
    height: u32,
    depth: u8,
    colour: u8,
    interlace: u8,
}

fn good() -> Header {
    Header {
        width: 160,
        height: 128,
        depth: 8,
        colour: 3,
        interlace: 0,
    }
}

fn header(h: &Header) -> Vec<u8> {
    let mut data = h.width.to_be_bytes().to_vec();
    data.extend(h.height.to_be_bytes());
    data.extend([h.depth, h.colour, 0, 0, h.interlace]);
    chunk(b"IHDR", &data)
}

fn assemble(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for part in parts {
        png.extend(part);
    }
    png
}

fn png_with(h: &Header) -> Vec<u8> {
    assemble(&[
        header(h),
        chunk(b"PLTE", &[0, 0, 0]),
        chunk(b"IDAT", &[0x78, 0x01]),
        chunk(b"IEND", &[]),
    ])
}

fn frames_text() -> String {
    String::from_utf8(asset("frames.json")).unwrap()
}

fn refused_png(png: &[u8], reason: &str) {
    let dir = custom_dir(png, &frames_text());
    rejected(Path::new("/"), dir.path().to_str().unwrap(), reason);
}

#[test]
fn a_hand_built_sheet_with_sound_chunks_is_accepted() {
    let dir = custom_dir(&png_with(&good()), &frames_text());
    let sheet = Sheet::load(Some(dir.path().to_str().unwrap()), Path::new("/"));
    assert!(sheet.custom, "{:?}", sheet.error);
}

#[test]
fn a_sheet_without_pixel_data_is_refused() {
    let png = assemble(&[
        header(&good()),
        chunk(b"PLTE", &[0, 0, 0]),
        chunk(b"IEND", &[]),
    ]);
    refused_png(&png, "no IDAT");
}

#[test]
fn an_indexed_sheet_needs_its_palette_before_the_pixels() {
    let none = assemble(&[
        header(&good()),
        chunk(b"IDAT", &[0x78]),
        chunk(b"IEND", &[]),
    ]);
    refused_png(&none, "before its PLTE");
    let late = assemble(&[
        header(&good()),
        chunk(b"IDAT", &[0x78]),
        chunk(b"PLTE", &[0, 0, 0]),
        chunk(b"IEND", &[]),
    ]);
    refused_png(&late, "before its PLTE");
    let truecolour = Header {
        colour: 6,
        ..good()
    };
    let png = assemble(&[
        header(&truecolour),
        chunk(b"IDAT", &[0x78]),
        chunk(b"IEND", &[]),
    ]);
    let dir = custom_dir(&png, &frames_text());
    assert!(Sheet::load(Some(dir.path().to_str().unwrap()), Path::new("/")).custom);
}

#[test]
fn the_wrong_height_is_refused() {
    refused_png(
        &png_with(&Header {
            height: 64,
            ..good()
        }),
        "64 px high",
    );
    refused_png(
        &png_with(&Header {
            height: 129,
            ..good()
        }),
        "129 px high",
    );
}

#[test]
fn a_zero_or_ragged_width_is_refused() {
    refused_png(&png_with(&Header { width: 0, ..good() }), "0 px wide");
    refused_png(
        &png_with(&Header {
            width: 170,
            ..good()
        }),
        "170 px wide",
    );
}

#[test]
fn an_unsupported_header_is_refused() {
    let reason = "unsupported PNG header";
    refused_png(
        &png_with(&Header {
            depth: 4,
            colour: 6,
            ..good()
        }),
        reason,
    );
    refused_png(&png_with(&Header { depth: 3, ..good() }), reason);
    refused_png(
        &png_with(&Header {
            colour: 1,
            ..good()
        }),
        reason,
    );
    refused_png(
        &png_with(&Header {
            interlace: 2,
            ..good()
        }),
        reason,
    );
}

#[test]
fn a_sheet_over_one_mebibyte_is_refused() {
    let dir = custom_dir(&vec![0; 1024 * 1024 + 1], &frames_text());
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "larger than");
}

#[test]
fn a_frames_file_over_64_kibibytes_is_refused() {
    let padded = format!("{}{}", frames_text(), " ".repeat(64 * 1024));
    let dir = custom_dir(&asset("sheet.png"), &padded);
    rejected(Path::new("/"), dir.path().to_str().unwrap(), "larger than");
}

#[test]
fn a_directory_named_sheet_png_is_refused_as_not_a_regular_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("sheet.png")).unwrap();
    fs::write(dir.path().join("frames.json"), frames_text()).unwrap();
    rejected(
        Path::new("/"),
        dir.path().to_str().unwrap(),
        "not a regular file",
    );
}

#[cfg(unix)]
#[test]
fn a_fifo_named_sheet_png_is_refused_without_blocking() {
    let dir = tempfile::tempdir().unwrap();
    let fifo = std::ffi::CString::new(dir.path().join("sheet.png").to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    fs::write(dir.path().join("frames.json"), frames_text()).unwrap();
    rejected(
        Path::new("/"),
        dir.path().to_str().unwrap(),
        "not a regular file",
    );
}
