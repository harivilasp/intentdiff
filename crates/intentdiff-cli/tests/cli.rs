use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::process::Command as StdCommand;
use tempfile::tempdir;

#[test]
fn direct_file_formatting_only_outputs_summary() {
    let dir = tempdir().expect("tempdir");
    let old = dir.path().join("old.py");
    let new = dir.path().join("new.py");
    fs::write(&old, "def add(a, b):\n    return a + b\n").expect("write old");
    fs::write(&new, "def add(\n    a,\n    b,\n):\n    return a + b\n").expect("write new");

    Command::cargo_bin("intentdiff")
        .expect("bin")
        .args([old.as_os_str(), new.as_os_str()])
        .assert()
        .success()
        .stdout(predicate::str::contains("No meaningful syntax-level changes detected"));
}

#[test]
fn json_output_is_deterministic() {
    let dir = tempdir().expect("tempdir");
    let old = dir.path().join("old.rs");
    let new = dir.path().join("new.rs");
    fs::write(&old, "fn value() -> i32 { 5 }\n").expect("write old");
    fs::write(&new, "fn value() -> i32 { 10 }\n").expect("write new");

    let first = Command::cargo_bin("intentdiff")
        .expect("bin")
        .args([old.as_os_str(), new.as_os_str(), "--format".as_ref(), "json".as_ref()])
        .output()
        .expect("run");
    let second = Command::cargo_bin("intentdiff")
        .expect("bin")
        .args([old.as_os_str(), new.as_os_str(), "--format".as_ref(), "json".as_ref()])
        .output()
        .expect("run");
    assert_eq!(first.stdout, second.stdout);
}

#[test]
fn unstaged_git_diff_works() {
    let dir = tempdir().expect("tempdir");
    StdCommand::new("git")
        .args(["init"])
        .current_dir(dir.path())
        .output()
        .expect("git init");
    StdCommand::new("git")
        .args(["config", "user.email", "a@example.com"])
        .current_dir(dir.path())
        .output()
        .expect("git config");
    StdCommand::new("git")
        .args(["config", "user.name", "A"])
        .current_dir(dir.path())
        .output()
        .expect("git config");
    fs::write(dir.path().join("x.py"), "import b\nimport a\n\nprint(a)\n").expect("write");
    StdCommand::new("git")
        .args(["add", "."])
        .current_dir(dir.path())
        .output()
        .expect("git add");
    StdCommand::new("git")
        .args(["commit", "-m", "init"])
        .current_dir(dir.path())
        .output()
        .expect("git commit");
    fs::write(dir.path().join("x.py"), "import a\nimport b\n\nprint(a)\n").expect("write");

    Command::cargo_bin("intentdiff")
        .expect("bin")
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("import"));
}
