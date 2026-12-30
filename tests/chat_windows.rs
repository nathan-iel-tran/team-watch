#![cfg(windows)]

use std::process::Command;

#[test]
fn chat_exits_two_with_a_message_and_serves_nothing() {
    let output = Command::new(env!("CARGO_BIN_EXE_team-watch"))
        .args(["--chat", "--port", "0", "--no-open"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("--chat"), "{stderr}");
    assert!(output.stdout.is_empty());
}
