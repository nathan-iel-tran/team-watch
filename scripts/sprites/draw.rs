use team_watch::sprites::{crc32, CELL, ROLES, STATES};

const COUNTS: [u32; 4] = [2, 4, 2, 2];
const OUTLINE: usize = 1;
const EYE: usize = 2;
const FILLS: [[u8; 3]; 8] = [
    [0x6b, 0x8b, 0x9e],
    [0x8f, 0xa5, 0x8a],
    [0xb5, 0x96, 0xb0],
    [0xc2, 0xa6, 0x6a],
    [0x8e, 0x97, 0xa8],
    [0xb8, 0xa4, 0x8c],
    [0x7f, 0xa6, 0xa0],
    [0x9a, 0x8f, 0x6e],
];
const EYE_ROW: [i32; 8] = [5, 4, 4, 6, 3, 4, 4, 6];
const ORIGIN: (i32, i32) = (3, 4);

#[derive(Clone, Copy)]
enum Eyes {
    Closed,
    Open,
    Wide,
    Happy,
}

struct Pose {
    dx: i32,
    dy: i32,
    breathe: bool,
    eyes: Eyes,
}

const fn pose(dx: i32, dy: i32, breathe: bool, eyes: Eyes) -> Pose {
    Pose {
        dx,
        dy,
        breathe,
        eyes,
    }
}

fn poses(state: usize) -> Vec<Pose> {
    match state {
        0 => vec![
            pose(0, 0, false, Eyes::Closed),
            pose(0, 0, true, Eyes::Closed),
        ],
        1 => vec![
            pose(0, 0, false, Eyes::Open),
            pose(0, -1, false, Eyes::Open),
            pose(0, -2, false, Eyes::Open),
            pose(0, -1, false, Eyes::Open),
        ],
        2 => vec![
            pose(-1, 0, false, Eyes::Wide),
            pose(1, 0, false, Eyes::Wide),
        ],
        _ => vec![
            pose(0, 0, false, Eyes::Happy),
            pose(0, -2, false, Eyes::Happy),
        ],
    }
}

fn inside(role: usize, u: i32, v: i32) -> bool {
    if !(0..10).contains(&u) || !(0..10).contains(&v) {
        return false;
    }
    let (x, y) = (u as f32 + 0.5, v as f32 + 0.5);
    let ring = |cx: f32, cy: f32, r: f32| (x - cx).powi(2) + (y - cy).powi(2) <= r * r;
    match role {
        0 => ring(5.0, 6.0, 4.4) || (v <= 1 && (1..9).contains(&u)),
        1 => (1..9).contains(&u) && v >= 1 || (u == 4 || u == 5) && v == 0,
        2 => (x - 5.0).abs() + (y - 5.0).abs() <= 5.0,
        3 => y <= 9.5 && ring(5.0, 9.5, 4.9),
        4 => {
            if v <= 5 {
                (1..9).contains(&u)
            } else {
                (x - 5.0).abs() <= 4.0 - (v - 5) as f32
            }
        }
        5 => {
            ((0..10).contains(&u) && (3..7).contains(&v))
                || ((3..7).contains(&u))
                || ((2..8).contains(&u) && (2..8).contains(&v))
        }
        6 => (2..8).contains(&u),
        _ => (x - 5.0).abs() <= 0.5 + y * 0.45,
    }
}

fn eye_pixels(eyes: Eyes, row: i32) -> Vec<(i32, i32)> {
    match eyes {
        Eyes::Closed => vec![(2, row + 1), (3, row + 1), (6, row + 1), (7, row + 1)],
        Eyes::Open => vec![(3, row), (3, row + 1), (6, row), (6, row + 1)],
        Eyes::Wide => vec![
            (2, row),
            (3, row),
            (2, row + 1),
            (3, row + 1),
            (6, row),
            (7, row),
            (6, row + 1),
            (7, row + 1),
        ],
        Eyes::Happy => vec![
            (2, row + 1),
            (3, row),
            (4, row + 1),
            (5, row + 1),
            (6, row),
            (7, row + 1),
        ],
    }
}

fn draw(role: usize, pose: &Pose) -> [[u8; CELL as usize]; CELL as usize] {
    let extra = i32::from(pose.breathe);
    let mut body = [[false; CELL as usize]; CELL as usize];
    let mut cell = [[0u8; CELL as usize]; CELL as usize];
    let at = |x: i32, y: i32| -> Option<(i32, i32)> {
        let u = x - ORIGIN.0 - pose.dx;
        let v = y - ORIGIN.1 + extra - pose.dy;
        let v = if extra == 1 && v > 5 { v - 1 } else { v };
        Some((u, v))
    };
    for y in 0..CELL as i32 {
        for x in 0..CELL as i32 {
            if let Some((u, v)) = at(x, y) {
                if inside(role, u, v) {
                    body[y as usize][x as usize] = true;
                    cell[y as usize][x as usize] = (3 + role) as u8;
                }
            }
        }
    }
    for y in 0..CELL as i32 {
        for x in 0..CELL as i32 {
            if body[y as usize][x as usize] {
                continue;
            }
            let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                let (nx, ny) = (x + dx, y + dy);
                (0..CELL as i32).contains(&nx)
                    && (0..CELL as i32).contains(&ny)
                    && body[ny as usize][nx as usize]
            });
            if near {
                cell[y as usize][x as usize] = OUTLINE as u8;
            }
        }
    }
    for (u, v) in eye_pixels(pose.eyes, EYE_ROW[role]) {
        let x = u + ORIGIN.0 + pose.dx;
        let y = v + ORIGIN.1 - extra + pose.dy;
        let on_body = (0..CELL as i32).contains(&x)
            && (0..CELL as i32).contains(&y)
            && body[y as usize][x as usize];
        if on_body {
            cell[y as usize][x as usize] = EYE as u8;
        }
    }
    cell
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in bytes {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend(data);
    out.extend(&body);
    out.extend(crc32(&body).to_be_bytes());
}

fn png(width: u32, height: u32, rows: &[u8]) -> Vec<u8> {
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 3, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    let mut palette = vec![0, 0, 0, 0x26, 0x24, 0x1f, 0x1c, 0x1b, 0x19];
    for fill in FILLS {
        palette.extend(fill);
    }
    chunk(&mut out, b"PLTE", &palette);
    chunk(&mut out, b"tRNS", &[0]);
    assert!(rows.len() < 65535, "stored deflate block holds 65535 bytes");
    let mut zlib = vec![0x78, 0x01, 1];
    zlib.extend((rows.len() as u16).to_le_bytes());
    zlib.extend((!(rows.len() as u16)).to_le_bytes());
    zlib.extend(rows);
    zlib.extend(adler32(rows).to_be_bytes());
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The default sheet's PNG bytes and its `frames.json`.
pub fn sheet() -> (Vec<u8>, String) {
    let cols: u32 = COUNTS.iter().sum();
    let (width, height) = (cols * CELL, ROLES.len() as u32 * CELL);
    let mut pixels = vec![vec![0u8; width as usize]; height as usize];
    for role in 0..ROLES.len() {
        let mut col = 0;
        for state in 0..STATES.len() {
            for pose in poses(state) {
                let cell = draw(role, &pose);
                for (y, line) in cell.iter().enumerate() {
                    for (x, index) in line.iter().enumerate() {
                        pixels[role * CELL as usize + y][col * CELL as usize + x] = *index;
                    }
                }
                col += 1;
            }
        }
    }
    let mut rows = Vec::new();
    for line in &pixels {
        rows.push(0);
        rows.extend(line);
    }
    let roles: Vec<String> = ROLES
        .iter()
        .map(|role| {
            let states: Vec<String> = STATES
                .iter()
                .zip(COUNTS)
                .map(|(state, n)| format!("\"{state}\": {n}"))
                .collect();
            format!("  \"{role}\": {{{}}}", states.join(", "))
        })
        .collect();
    let json = format!("{{\n{}\n}}\n", roles.join(",\n"));
    (png(width, height, &rows), json)
}
