use std::process::Command;

fn run(args: &[&str]) -> (String, String, Option<i32>) {
    let out = Command::new(env!("CARGO_BIN_EXE_budget")).args(args).output().unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
        out.status.code(),
    )
}

fn fixture() -> String {
    format!("{}/fixtures/budget.txt", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn summary() {
    let (out, err, code) = run(&["summary", &fixture()]);
    assert_eq!(out, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n");
    assert_eq!(err, "");
    assert_eq!(code, Some(0));
}

#[test]
fn month() {
    let (out, _, code) = run(&["month", &fixture(), "2026-04"]);
    assert_eq!(
        out,
        "rent                    -950.00\ntransport                -12.50\nsalary                  2500.00\nTOTAL                   1537.50\n"
    );
    assert_eq!(code, Some(0));
}

#[test]
fn unreadable_file() {
    let (out, err, code) = run(&["summary", "no/such file.txt"]);
    assert_eq!(out, "");
    assert!(err.trim_end().ends_with("cannot read no/such file.txt"), "{err}");
    assert_eq!(code, Some(1));
}

#[test]
fn bad_file() {
    let path = std::env::temp_dir().join(format!("budget-bad-{}.txt", std::process::id()));
    std::fs::write(&path, "2026-03-01 +1.00 a\n2026-03-01 +1.00 B\n").unwrap();
    let (out, err, code) = run(&["summary", path.to_str().unwrap()]);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(out, "");
    assert_eq!(err.trim_end(), "error: line 2: bad category");
    assert_eq!(code, Some(1));
}

#[test]
fn usage() {
    for args in [&[][..], &["summary"], &["month", "x", "2026-13"], &["nope", "x"]] {
        let (out, err, code) = run(args);
        assert_eq!(out, "");
        assert!(err.trim_end().ends_with("usage: budget summary FILE | budget month FILE YYYY-MM"));
        assert_eq!(code, Some(1));
    }
}
