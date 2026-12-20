//! Runs the page's tests (`js-tests/*.test.mjs`) with node (ADR 0026): node is needed on the machine and on CI.

// A test file: a failed unwrap is the failure.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Per node run, two runs in all: together under nextest's kill at 120 s, so that a hang shows its own message.
const DEADLINE: Duration = Duration::from_secs(50);

/// Zones far from Berlin and from UTC, one each side: a function that reads the visitor's zone instead of UTC or
/// Berlin fails in at least one of them (and the machine's own zone, Berlin in the sandbox or UTC on CI, hides it).
const ZONES: [&str; 2] = ["America/Los_Angeles", "Pacific/Kiritimati"];

#[test]
fn the_pages_javascript_tests_pass_under_node_in_zones_far_from_berlin() {
    for zone in ZONES {
        run_node_tests(zone);
    }
}

fn run_node_tests(zone: &str) {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("js-tests");
    // node 24 takes files, not a folder: the argument list is every `*.test.mjs` in it.
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".test.mjs"))
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no test file in {}", folder.display());

    let mut child = Command::new("node")
        .env("TZ", zone)
        .arg("--test")
        .args(&files)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("node is needed to run the page's tests");
    // Pipes are drained on threads, so a full pipe cannot stop node while the deadline is polled.
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });

    let deadline = Instant::now() + DEADLINE;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let (out, err) = (out.join().unwrap(), err.join().unwrap());
    let status =
        status.unwrap_or_else(|| panic!("node --test took longer than {DEADLINE:?} (TZ={zone})\n{out}\n{err}"));
    assert!(
        status.success(),
        "node --test failed ({status}, TZ={zone})\n{out}\n{err}"
    );
}
