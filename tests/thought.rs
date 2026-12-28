use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_HOME: AtomicU64 = AtomicU64::new(0);

struct DiaryHome(PathBuf);

impl DiaryHome {
    fn new() -> Self {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!(
            "unisshi-thought-{}-{stamp}-{}",
            std::process::id(),
            NEXT_HOME.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn run(&self, command: &str, input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_unisshi"))
            .arg(command)
            .env_clear()
            .env("HOME", &self.0)
            .env("TZ", "UTC")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        child.wait_with_output().unwrap()
    }

    fn report(&self) -> String {
        let mut files = fs::read_dir(self.0.join("diary"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "md"));
        let report = fs::read_to_string(files.next().unwrap()).unwrap();
        assert!(files.next().is_none());
        report
    }
}

impl Drop for DiaryHome {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn today_without_a_thought_keeps_an_empty_section() {
    for input in ["\n", "  \t\n"] {
        let home = DiaryHome::new();
        assert!(home.run("today", input).status.success());
        assert_eq!(home.report(), "## Thoughts\n");
    }
}

#[test]
fn blank_thought_does_not_change_an_existing_report() {
    let home = DiaryHome::new();
    assert!(home.run("today", "first thought\n").status.success());
    let before = home.report();
    assert!(before.ends_with("]: first thought\n"));
    for input in ["\n", " \t \n"] {
        assert!(home.run("thought", input).status.success());
        assert_eq!(home.report(), before);
    }
    let eof = home.run("thought", "");
    assert!(!eof.status.success());
    assert_eq!(home.report(), before);
}

#[test]
fn nonempty_thought_still_appends_to_the_report() {
    let home = DiaryHome::new();
    assert!(home.run("today", "first thought\n").status.success());
    let before = home.report();
    assert!(home.run("thought", "  second thought  \n").status.success());
    let after = home.report();
    assert!(after.starts_with(&before));
    let added = &after[before.len()..];
    assert!(added.starts_with('['));
    assert!(added.ends_with("]: second thought\n"));
    assert_eq!(added.lines().count(), 1);
}
