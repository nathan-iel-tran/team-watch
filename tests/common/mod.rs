use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::Path;

const SHIM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/common/fake.sh");

const SHIM_APART: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/common/fake_apart.sh");

/// Installs `dir/name` as an executable that runs `body` with bash.
///
/// The name is a symlink to one checked-in script and the body is plain data beside it, so no
/// test ever holds a write descriptor on a file it then executes. Writing an executable and
/// running it while another thread forks fails with ETXTBSY: the forked child inherits the
/// descriptor until it execs.
pub fn fake(dir: &Path, name: &str, body: &str) {
    link_fake(SHIM, dir, name, body);
}

/// Like `fake`, but linked to a second script, so the result is a different file from every
/// `fake`: `-ef` and `Resolve-Path` see two tools, not one.
#[allow(dead_code)]
pub fn fake_apart(dir: &Path, name: &str, body: &str) {
    link_fake(SHIM_APART, dir, name, body);
}

/// Whether `pid` is a running process; a zombie that nothing has reaped yet counts as gone.
#[allow(dead_code)]
pub fn alive(pid: i32) -> bool {
    let out = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let state = String::from_utf8(out.stdout).unwrap();
    !state.trim().is_empty() && !state.trim().starts_with('Z')
}

fn link_fake(shim: &str, dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    fs::write(dir.join(format!("{name}.body")), format!("{body}\n")).unwrap();
    match symlink(shim, &path) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
        Err(e) => panic!("cannot link {}: {e}", path.display()),
    }
}
