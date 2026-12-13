use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use serde_json::Value;
use tempfile::tempdir;

const SAMPLE: &[u8] = include_bytes!("../fixtures/watchlist-review.json");

fn run(fixture: &Path, cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_miru-bridge"))
        .arg("snapshot-preview")
        .arg(fixture)
        .current_dir(cwd)
        .output()
        .unwrap()
}

fn files(path: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn supplied_fixture_yields_repeatable_review_with_no_files_or_account_receipt() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("contains spaces.json");
    let database = dir.path().join("library.sqlite");
    fs::write(&path, SAMPLE).unwrap();
    fs::write(&database, b"untouched library sentinel").unwrap();
    let result = run(&path, dir.path());
    assert!(result.status.success(), "{:?}", result);
    assert!(result.stderr.is_empty());
    assert_eq!(result.stdout, run(&path, dir.path()).stdout);
    let result: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(result["mode"], "offline_review");
    assert!(result.get("account").is_none());
    assert_eq!(result["cursor"], "2026-05-08T00:11:22Z");
    assert_eq!(result["items"].as_array().unwrap().len(), 2);
    assert_eq!(result["items"][0]["status"], "watching");
    assert_eq!(result["items"][1]["title"], "Synthetic Film");
    assert_eq!(result["possible_removals"][0]["simkl_id"], 101);
    assert_eq!(result["missing_details"][0]["simkl_id"], 102);
    assert_eq!(fs::read(&path).unwrap(), SAMPLE);
    assert_eq!(fs::read(&database).unwrap(), b"untouched library sentinel");
    assert_eq!(
        files(dir.path()),
        ["contains spaces.json", "library.sqlite"]
    );
}

#[test]
fn incomplete_or_wrong_scope_operation_or_response_emits_nothing() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("fixture.json");
    let base: Value = serde_json::from_slice(SAMPLE).unwrap();
    for (key, value, message) in [
        (
            "account",
            serde_json::json!(99),
            "different local library or SIMKL account",
        ),
        (
            "read",
            serde_json::json!({"kind":"delta","date_from":"2099-01-01T00:00:00Z"}),
            "expected operation",
        ),
        (
            "status",
            serde_json::json!(429),
            "complete successful response",
        ),
        ("body", Value::Null, "invalid or conflicting SIMKL data"),
    ] {
        let mut changed = base.clone();
        changed["batches"][1]["responses"][0][key] = value;
        fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
        let output = run(&path, dir.path());
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains(message));
    }
    for extra in [false, true] {
        let mut changed = base.clone();
        let steps = changed["batches"][1]["responses"].as_array_mut().unwrap();
        if extra {
            steps.push(steps[0].clone());
        } else {
            steps.pop();
        }
        fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
        let output = run(&path, dir.path());
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
    assert_eq!(files(dir.path()), ["fixture.json"]);
}

#[test]
fn malformed_oversize_and_wrong_schema_fail_without_echoing_input() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("fixture.json");
    for body in [
        br#"{"token":"secret-marker"}"#.as_slice(),
        br#"{"schema":2,"account":42,"batches":[]}"#,
        br#"{"schema":1,"schema":1,"account":42,"batches":[]}"#,
        &[0xff],
    ] {
        fs::write(&path, body).unwrap();
        let output = run(&path, dir.path());
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(
            !String::from_utf8(output.stderr)
                .unwrap()
                .contains("secret-marker")
        );
        assert_eq!(fs::read(&path).unwrap(), body);
    }
    fs::File::create(&path)
        .unwrap()
        .set_len(8 * 1024 * 1024 + 1)
        .unwrap();
    let output = run(&path, dir.path());
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8(output.stderr).unwrap().contains("8 MiB"));
    assert!(!run(dir.path(), dir.path()).status.success());
    assert_eq!(files(dir.path()), ["fixture.json"]);
}

#[cfg(unix)]
#[test]
fn symlink_is_rejected_without_consuming_target() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("fixture.json");
    let link = dir.path().join("link.json");
    fs::write(&path, SAMPLE).unwrap();
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let output = run(&link, dir.path());
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(fs::read(&path).unwrap(), SAMPLE);
}
