use std::fs;
use std::path::Path;

fn report(job: Option<(&str, bool)>, missing: &mut Vec<String>) {
    if let Some((name, false)) = job {
        missing.push(name.to_string());
    }
}

fn jobs_without_a_timeout(workflow: &str) -> Vec<String> {
    let mut missing = Vec::new();
    let mut in_jobs = false;
    let mut current: Option<(&str, bool)> = None;
    for line in workflow.lines() {
        let top_level = !line.starts_with([' ', '#']) && !line.trim().is_empty();
        if top_level {
            report(current.take(), &mut missing);
            in_jobs = line.trim_end() == "jobs:";
        } else if in_jobs && line.starts_with("  ") && !line.starts_with("   ") {
            if line.trim_end().ends_with(':') {
                report(current.take(), &mut missing);
                current = Some((line.trim().trim_end_matches(':'), false));
            }
        } else if in_jobs && line.starts_with("    timeout-minutes:") {
            if let Some((_, has_timeout)) = current.as_mut() {
                *has_timeout = true;
            }
        }
    }
    report(current.take(), &mut missing);
    missing
}

#[test]
fn a_job_without_timeout_minutes_is_found() {
    let workflow = "name: ci\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: true\n  fast:\n    runs-on: ubuntu-latest\n    timeout-minutes: 3\n    steps:\n      - run: true\n  last:\n    runs-on: ubuntu-latest\n";
    assert_eq!(jobs_without_a_timeout(workflow), ["test", "last"]);
}

#[test]
fn a_timeout_inside_a_step_does_not_count() {
    let workflow = "jobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: true\n        timeout-minutes: 3\n";
    assert_eq!(jobs_without_a_timeout(workflow), ["test"]);
}

#[test]
fn every_job_in_every_workflow_has_timeout_minutes() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows");
    let mut missing = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        for job in jobs_without_a_timeout(&text) {
            missing.push(format!("{}: {job}", path.display()));
        }
    }
    assert!(missing.is_empty(), "no timeout-minutes: {missing:#?}");
}
