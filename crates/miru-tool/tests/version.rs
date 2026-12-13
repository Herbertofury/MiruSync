use std::process::{Command, Output};

fn diagnostics(args: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_miru-tool"))
        .current_dir(dir.path())
        .env("MIRUSYNC_DB", dir.path().join("unused.sqlite3"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(dir.path().read_dir().unwrap().count(), 0, "{args:?}");
    output
}

#[test]
fn version_flags_print_one_package_version_line_without_a_library() {
    let expected = concat!("miru-tool ", env!("CARGO_PKG_VERSION"), "\n");
    for flag in ["--version", "-V"] {
        let output = diagnostics(&[flag]);
        assert!(output.status.success(), "{flag}: {output:?}");
        assert!(output.stderr.is_empty());
        assert_eq!(output.stdout, expected.as_bytes());
    }
}

#[test]
fn help_advertises_version_and_keeps_both_help_aliases() {
    let usage = diagnostics(&[]);
    assert!(usage.status.success() && usage.stderr.is_empty());
    let text = std::str::from_utf8(&usage.stdout).unwrap();
    assert!(text.contains("--version") && text.contains("-V"));
    for flag in ["--help", "-h"] {
        let help = diagnostics(&[flag]);
        assert!(help.status.success() && help.stderr.is_empty());
        assert_eq!(help.stdout, usage.stdout);
    }
}

#[test]
fn version_does_not_silently_accept_extra_arguments() {
    let output = diagnostics(&["--version", "unused.sqlite3"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}
