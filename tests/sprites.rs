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

const SHEET_BUDGET: usize = 4096;

fn idat(png: &[u8]) -> Vec<u8> {
    let mut data = Vec::new();
    let mut at = 8;
    while at < png.len() {
        let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
        if &png[at + 4..at + 8] == b"IDAT" {
            data.extend(&png[at + 8..at + 8 + len]);
        }
        at += 12 + len;
    }
    data
}

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: usize) -> usize {
        let mut value = 0;
        for shift in 0..count {
            let bit = (self.bytes[self.at / 8] >> (self.at % 8)) & 1;
            value |= usize::from(bit) << shift;
            self.at += 1;
        }
        value
    }

    fn code(&mut self, table: &Canonical) -> usize {
        let mut code = 0;
        let mut first = 0;
        let mut index = 0;
        for len in 1..16 {
            code |= self.take(1);
            let count = table.counts[len];
            if code < first + count {
                return table.symbols[index + code - first];
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        panic!("bad code after {index} symbols");
    }
}

struct Canonical {
    counts: [usize; 16],
    symbols: Vec<usize>,
}

impl Canonical {
    fn new(lengths: &[usize]) -> Self {
        let mut counts = [0; 16];
        for len in lengths {
            counts[*len] += 1;
        }
        let mut symbols = Vec::new();
        for len in 1..16 {
            symbols.extend((0..lengths.len()).filter(|symbol| lengths[*symbol] == len));
        }
        Canonical { counts, symbols }
    }
}

const LEN_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [usize; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [usize; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn inflate(stream: &[u8]) -> Vec<u8> {
    let mut fixed_lit = vec![8; 144];
    fixed_lit.extend([9; 112]);
    fixed_lit.extend([7; 24]);
    fixed_lit.extend([8; 8]);
    let fixed_lit = Canonical::new(&fixed_lit);
    let fixed_dist = Canonical::new(&[5; 30]);
    let mut bits = Bits {
        bytes: stream,
        at: 0,
    };
    let mut out = Vec::new();
    loop {
        let last = bits.take(1) == 1;
        match bits.take(2) {
            0 => {
                bits.at = bits.at.div_ceil(8) * 8;
                let len = bits.take(16);
                assert_eq!(bits.take(16), !len & 0xffff);
                for _ in 0..len {
                    out.push(bits.take(8) as u8);
                }
            }
            1 => loop {
                let symbol = bits.code(&fixed_lit);
                if symbol < 256 {
                    out.push(symbol as u8);
                    continue;
                }
                if symbol == 256 {
                    break;
                }
                let slot = symbol - 257;
                let len = LEN_BASE[slot] + bits.take(LEN_EXTRA[slot]);
                let slot = bits.code(&fixed_dist);
                let dist = DIST_BASE[slot] + bits.take(DIST_EXTRA[slot]);
                assert!(dist <= out.len(), "match reaches before the start");
                for _ in 0..len {
                    out.push(out[out.len() - dist]);
                }
            },
            kind => panic!("block type {kind} is not produced by the writer"),
        }
        if last {
            return out;
        }
    }
}

fn adler(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in bytes {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

#[test]
fn the_default_sheet_is_compressed_within_budget() {
    let size = asset("sheet.png").len();
    assert!(size <= SHEET_BUDGET, "sheet.png is {size} bytes");
}

#[test]
fn the_default_sheet_inflates_to_the_drawn_pixels() {
    let (width, height, rows) = draw::scanlines();
    let png = asset("sheet.png");
    let ihdr = &png[16..29];
    assert_eq!(u32::from_be_bytes(ihdr[0..4].try_into().unwrap()), width);
    assert_eq!(u32::from_be_bytes(ihdr[4..8].try_into().unwrap()), height);
    assert_eq!(&ihdr[8..], &[8, 3, 0, 0, 0]);
    let zlib = idat(&png);
    assert_eq!(zlib[0] & 0x0f, 8, "deflate");
    assert_eq!((u16::from(zlib[0]) * 256 + u16::from(zlib[1])) % 31, 0);
    let (stream, trailer) = zlib[2..].split_at(zlib.len() - 6);
    let pixels = inflate(stream);
    assert_eq!(pixels.len(), rows.len());
    assert!(pixels == rows, "inflated scanlines differ from the drawing");
    assert_eq!(trailer, adler(&pixels).to_be_bytes());
}

fn noise_bytes(len: usize, mut seed: u32) -> Vec<u8> {
    let mut noise = vec![0u8; len];
    for byte in &mut noise {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        *byte = (seed >> 24) as u8;
    }
    noise
}

#[test]
fn a_repeat_beyond_the_32_kibibyte_window_is_not_matched() {
    let noise = noise_bytes(300, 7);
    let mut case = noise.clone();
    case.extend(noise_bytes(33_000, 99));
    case.extend(noise.iter().copied());
    let zlib = draw::zlib(&case);
    let (stream, trailer) = zlib[2..].split_at(zlib.len() - 6);
    assert!(inflate(stream) == case, "inflated bytes differ");
    assert_eq!(trailer, adler(&case).to_be_bytes());
}

fn repeat_after(gap: usize, repeat: bool) -> Vec<u8> {
    let noise = noise_bytes(300, 7);
    let mut case = noise.clone();
    case.extend(noise_bytes(gap - 300, 99));
    case.extend(if repeat { noise } else { noise_bytes(300, 8) });
    case
}

fn deflated(case: &[u8]) -> usize {
    let zlib = draw::zlib(case);
    let (stream, _) = zlib[2..].split_at(zlib.len() - 6);
    assert!(inflate(stream) == case, "inflated bytes differ");
    zlib.len()
}

#[test]
fn a_repeat_exactly_one_window_back_is_matched() {
    let saved = deflated(&repeat_after(32768, false)) - deflated(&repeat_after(32768, true));
    assert!(saved > 250, "saved only {saved} bytes");
}

#[test]
fn a_repeat_one_byte_past_the_window_is_not_matched() {
    let saved =
        deflated(&repeat_after(32769, false)) as i64 - deflated(&repeat_after(32769, true)) as i64;
    assert!(saved < 50, "saved {saved} bytes");
}

#[test]
fn a_long_zero_run_round_trips_with_capped_candidates() {
    let case = vec![0u8; 100_000];
    assert!(deflated(&case) < 1000);
}

#[test]
fn the_writer_round_trips_noise_and_runs() {
    let noise = noise_bytes(300, 7);
    let mut mixed = noise.clone();
    mixed.extend(std::iter::repeat_n(5u8, 700));
    mixed.extend(noise.iter().copied());
    for case in [vec![], vec![9], noise, mixed, vec![3; 5000]] {
        let zlib = draw::zlib(&case);
        let (stream, trailer) = zlib[2..].split_at(zlib.len() - 6);
        assert_eq!(inflate(stream), case);
        assert_eq!(trailer, adler(&case).to_be_bytes());
    }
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
