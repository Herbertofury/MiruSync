use miru_core::Library;
use std::process::Command;
use tempfile::tempdir;

#[test]
fn local_cli_reopens_review_queue_but_cannot_post_noninteractively() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("library.db");
    let library = Library::open(&path).unwrap();
    let item = library.add("Fixture S01E02").unwrap();
    library.set_watched(item.id, true).unwrap();
    let event = library
        .latest_completion(item.id)
        .unwrap()
        .unwrap()
        .id
        .to_string();
    let run = |command: &str, args: &[&str], success: bool| {
        let output = Command::new(env!("CARGO_BIN_EXE_miru-bridge"))
            .arg(command)
            .arg(&path)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), success, "{:?}", output);
        String::from_utf8(if success {
            output.stdout
        } else {
            output.stderr
        })
        .unwrap()
    };
    assert!(run("events", &[], true).contains("Watched"));
    assert!(run("preview", &[&event, "101"], true).contains("/sync/history"));
    assert!(run("stage", &["42", &event, "101"], false).contains("--confirmed"));
    assert!(run("stage", &["42", &event, "101", "--confirmed"], true).contains("Pending"));
    assert!(run("status", &["42"], true).contains("attempts=0"));
    assert!(
        run("verify", &["42", &event, "101", "fixture"], false).contains("verification requires")
    );
    assert!(run("send", &["42", &event, "101", "fixture"], false).contains("interactive terminal"));
    assert!(run("status", &["42"], true).contains("attempts=0"));
    assert!(run("cancel", &["42", &event], true).contains("Cancelled"));
    assert!(run("status", &["42"], true).contains("Cancelled"));
}

#[test]
fn correct_an_unsent_match_without_contacting_the_provider() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("library.db");
    let library = Library::open(&path).unwrap();
    let item = library.add("Fixture S01E02").unwrap();
    library.set_watched(item.id, true).unwrap();
    let event = library
        .latest_completion(item.id)
        .unwrap()
        .unwrap()
        .id
        .to_string();
    let run = |command: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_miru-bridge"))
            .arg(command)
            .arg(&path)
            .args(args)
            .output()
            .unwrap()
    };
    assert!(
        run("stage", &["42", &event, "102", "--confirmed"])
            .status
            .success()
    );
    assert!(
        !run("rematch", &["42", &event, "102", "101"])
            .status
            .success()
    );
    assert!(
        !run("rematch", &["42", &event, "999", "101", "--confirmed"])
            .status
            .success()
    );
    assert!(
        run("rematch", &["42", &event, "102", "101", "--confirmed"])
            .status
            .success()
    );
    let status = String::from_utf8(run("status", &["42"]).stdout).unwrap();
    assert!(status.contains("SIMKL #101  Pending  attempts=0"));
    assert_eq!(status.lines().count(), 1);
}

#[test]
fn api_watchlist_never_runs_from_a_pipeline_or_creates_a_sidecar() {
    let dir = tempdir().unwrap();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_miru-bridge"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap()
    };
    let help = cli(&["--help"]);
    assert!(
        String::from_utf8(help.stdout)
            .unwrap()
            .contains("watchlist-preview ACCOUNT PUBLIC_CLIENT_ID")
    );
    for (account, expected) in [("0", "positive numeric ID"), ("42", "interactive terminal")] {
        let out = cli(&["watchlist-preview", account, "public-fixture"]);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8(out.stderr).unwrap().contains(expected));
    }
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}

#[test]
fn anime_catalog_and_watch_do_not_touch_network_or_library_from_pipeline() {
    let dir = tempdir().unwrap();
    for args in [
        vec!["anime-catalog", "931899", "1", "not-used"],
        vec!["anime-catalog-tvdb", "931899", "3", "13", "not-used"],
        vec![
            "anime-watch",
            "missing.db",
            "42",
            "3",
            "931899",
            "1",
            "not-used",
            "player",
        ],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_miru-bridge"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("interactive terminal"));
        assert!(output.stdout.is_empty());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[test]
fn anime_items_distinguishes_fresh_episodes_and_does_not_open_the_queue() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("library.db");
    let library = Library::open(&path).unwrap();
    let a = library.add("Fixture - 07").unwrap();
    let b = library.add("Fixture - 08-09").unwrap();
    library.add("Other Movie (2026)").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_miru-bridge"))
        .arg("anime-items")
        .arg(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains(&format!("media={}  \"Fixture\"", a.id)));
    assert!(text.contains(&format!("media={}  \"Fixture\"", b.id)));
    assert!(text.contains("episode=Some(7) through=None"));
    assert!(text.contains("episode=Some(8) through=Some(9)"));
    assert!(!text.contains("Other Movie"));
    assert!(!dir.path().join("library.db.simkl.sqlite3").exists());
}
