#[path = "../scripts/sprites/draw.rs"]
mod draw;

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sprites");
    std::fs::create_dir_all(&dir).expect("create assets/sprites");
    let (png, frames) = draw::sheet();
    std::fs::write(dir.join("sheet.png"), png).expect("write sheet.png");
    std::fs::write(dir.join("frames.json"), frames).expect("write frames.json");
}
