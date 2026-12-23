use std::time::Duration;

use team_watch::collect::{Cadence, Collector};

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn sixty_five_seconds_of_an_injected_clock() {
    let mut cadence = Cadence::new();
    let mut counts = [0usize; 3];
    let mut github_at = Vec::new();
    for t in 0..=65 {
        for due in cadence.due(secs(t)) {
            counts[due as usize] += 1;
            if due == Collector::Github {
                github_at.push(t);
            }
        }
    }
    assert_eq!(counts[Collector::Local as usize], 14);
    assert_eq!(counts[Collector::Github as usize], 2);
    assert_eq!(counts[Collector::Schedule as usize], 2);
    assert_eq!(github_at, [0, 60]);
}

#[test]
fn everything_is_due_at_the_start_and_nothing_a_moment_later() {
    let mut cadence = Cadence::new();
    assert_eq!(
        cadence.due(secs(0)),
        [Collector::Local, Collector::Github, Collector::Schedule]
    );
    assert!(cadence.due(secs(1)).is_empty());
}

#[test]
fn wait_is_the_time_to_the_nearest_collector() {
    let mut cadence = Cadence::new();
    cadence.due(secs(0));
    assert_eq!(cadence.wait(secs(0)), secs(5));
    assert_eq!(cadence.wait(secs(3)), secs(2));
    assert_eq!(cadence.wait(secs(7)), Duration::ZERO);
}

#[test]
fn a_late_wake_runs_once_and_restarts_the_period() {
    let mut cadence = Cadence::new();
    cadence.due(secs(0));
    assert_eq!(cadence.due(secs(100)).len(), 3);
    assert!(cadence.due(secs(104)).is_empty());
    assert_eq!(cadence.due(secs(105)), [Collector::Local]);
}
