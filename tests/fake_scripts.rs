#![cfg(unix)]

use crate::common;

use std::panic;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

const WRITERS: usize = 8;
const FORKERS: usize = 4;
const ROUNDS: usize = 100;

#[test]
fn fakes_run_while_other_threads_fork() {
    let stop = AtomicBool::new(false);
    thread::scope(|scope| {
        for _ in 0..FORKERS {
            scope.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    assert!(Command::new("true").status().unwrap().success());
                }
            });
        }
        let writers: Vec<_> = (0..WRITERS)
            .map(|writer| {
                scope.spawn(move || {
                    let dir = tempfile::tempdir().unwrap();
                    for round in 0..ROUNDS {
                        let expected = format!("{writer}-{round}\n");
                        common::fake(dir.path(), "tool", &format!("echo {writer}-{round}"));
                        let output = Command::new(dir.path().join("tool"))
                            .output()
                            .unwrap_or_else(|e| panic!("writer {writer} round {round}: {e}"));
                        assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
                    }
                })
            })
            .collect();
        let outcomes: Vec<_> = writers.into_iter().map(|w| w.join()).collect();
        stop.store(true, Ordering::Relaxed);
        for outcome in outcomes {
            if let Err(panic) = outcome {
                panic::resume_unwind(panic);
            }
        }
    });
}
