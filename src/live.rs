use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use jiff::Timestamp;

use crate::collect::{fetch_github, fetch_local, fetch_schedule, read_owners, Collector, Sources};
use crate::runner::Runner;
use crate::sources::{Dirs, SourceError};

/// The clock the collectors stamp their fetches with.
pub type Now = Arc<dyn Fn() -> Timestamp + Send + Sync>;

struct Pulse {
    generation: u64,
    stopped: bool,
}

/// What a waiter learned when it woke.
#[derive(Debug, PartialEq, Eq)]
pub enum Wake {
    Changed(u64),
    Timeout,
    Stopped,
}

/// The sources every collector writes and the server reads, plus the generation counter
/// that says when they changed. No lock is held while a command runs: collectors fetch
/// first and take the write lock only to store the result.
pub struct Shared {
    sources: RwLock<Sources>,
    pulse: Mutex<Pulse>,
    changed: Condvar,
}

impl Shared {
    pub fn new() -> Arc<Self> {
        Self::with(Sources::empty())
    }

    pub fn with(sources: Sources) -> Arc<Self> {
        Arc::new(Self {
            sources: RwLock::new(sources),
            pulse: Mutex::new(Pulse {
                generation: 0,
                stopped: false,
            }),
            changed: Condvar::new(),
        })
    }

    pub fn read(&self) -> RwLockReadGuard<'_, Sources> {
        self.sources.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Applies `change` under the write lock, then bumps the generation and wakes waiters.
    pub fn update(&self, change: impl FnOnce(&mut Sources)) {
        change(&mut self.sources.write().unwrap_or_else(PoisonError::into_inner));
        self.pulse().generation += 1;
        self.changed.notify_all();
    }

    pub fn generation(&self) -> u64 {
        self.pulse().generation
    }

    pub fn stop(&self) {
        self.pulse().stopped = true;
        self.changed.notify_all();
    }

    pub fn is_stopped(&self) -> bool {
        self.pulse().stopped
    }

    /// Blocks until the generation is past `seen`, the program is stopping, or `timeout` passes.
    pub fn wait_change(&self, seen: u64, timeout: Duration) -> Wake {
        let deadline = Instant::now() + timeout;
        let mut pulse = self.pulse();
        loop {
            if pulse.stopped {
                return Wake::Stopped;
            }
            if pulse.generation > seen {
                return Wake::Changed(pulse.generation);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Wake::Timeout;
            }
            pulse = self
                .changed
                .wait_timeout(pulse, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Sleeps for `period` unless the program stops first; true when it stopped.
    pub fn sleep(&self, period: Duration) -> bool {
        let deadline = Instant::now() + period;
        let mut pulse = self.pulse();
        while !pulse.stopped {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            pulse = self
                .changed
                .wait_timeout(pulse, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }

    fn pulse(&self) -> MutexGuard<'_, Pulse> {
        self.pulse.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) fn panic_reason(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panicked".into())
}

/// Runs `task` now and then every `collector.every()` on its own thread until `shared` stops.
/// If the task panics, every source the collector feeds is marked failed with the reason and
/// the generation moves, so stale data never looks fresh; the panic then ends the thread.
pub fn run_collector(
    shared: &Arc<Shared>,
    collector: Collector,
    task: impl FnMut() + Send + 'static,
) -> JoinHandle<()> {
    run_collector_every(shared, collector, collector.every(), task)
}

/// `run_collector` with its own period instead of `collector.every()`.
pub fn run_collector_every(
    shared: &Arc<Shared>,
    collector: Collector,
    every: Duration,
    mut task: impl FnMut() + Send + 'static,
) -> JoinHandle<()> {
    let shared = Arc::clone(shared);
    thread::spawn(move || {
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
            while !shared.is_stopped() {
                task();
                if shared.sleep(every) {
                    break;
                }
            }
        }));
        if let Err(payload) = outcome {
            let reason = panic_reason(payload.as_ref());
            shared.update(|sources| sources.mark_dead(collector, &reason));
            panic::resume_unwind(payload);
        }
    })
}

/// Ends a run after `Shared::stop`: a listener failure goes to `report` at once, before the wait for
/// the collectors, whose running fetch can take a minute; a collector failure follows. True when
/// nothing failed.
pub fn finish_run(
    served: Result<(), String>,
    collectors: Collectors,
    mut report: impl FnMut(&str),
) -> bool {
    let listener_ok = match &served {
        Ok(()) => true,
        Err(failure) => {
            report(failure);
            false
        }
    };
    match collectors.join() {
        Ok(()) => listener_ok,
        Err(failure) => {
            report(&failure);
            false
        }
    }
}

/// The three collector threads of the design.
pub struct Collectors {
    threads: Vec<JoinHandle<()>>,
}

impl Collectors {
    /// Starts the collectors; the local one runs every `local_every`, the others every `Collector::every()`.
    pub fn start(
        shared: &Arc<Shared>,
        runner: Runner,
        dirs: Result<Dirs, SourceError>,
        now: Now,
        local_every: Duration,
    ) -> Self {
        let local = {
            let (shared, runner, dirs, now) = (
                Arc::clone(shared),
                runner.clone(),
                dirs.clone(),
                now.clone(),
            );
            move || {
                let fetch = fetch_local(&runner, &dirs);
                shared.update(|sources| sources.apply_local(fetch, now()));
            }
        };
        let github = {
            let (shared, runner, now) = (Arc::clone(shared), runner.clone(), now.clone());
            move || {
                let fetch = fetch_github(&runner, read_owners(&dirs), now());
                shared.update(|sources| sources.apply_github(fetch, now()));
            }
        };
        let schedule = {
            let shared = Arc::clone(shared);
            move || {
                let fetch = fetch_schedule(&runner);
                shared.update(|sources| sources.apply_schedule(fetch, now()));
            }
        };
        Self {
            threads: vec![
                run_collector_every(shared, Collector::Local, local_every, local),
                run_collector(shared, Collector::Github, github),
                run_collector(shared, Collector::Schedule, schedule),
            ],
        }
    }

    /// Waits for the threads to end; call `Shared::stop` first. A thread that panicked is reported.
    pub fn join(self) -> Result<(), String> {
        let dead = self
            .threads
            .into_iter()
            .filter_map(|t| t.join().err())
            .count();
        match dead {
            0 => Ok(()),
            n => Err(format!("{n} collector thread(s) had panicked")),
        }
    }
}
