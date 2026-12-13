use std::process::Command;

const USAGE: &str =
    "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...";

fn run(args: &[&str]) -> (String, String, Option<i32>) {
    let out = Command::new(env!("CARGO_BIN_EXE_budget")).args(args).output().unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
        out.status.code(),
    )
}

fn fixture(name: &str) -> String {
    format!("{}/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn temp_file(tag: &str, text: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("budget-{tag}-{}.txt", std::process::id()));
    std::fs::write(&path, text).unwrap();
    path
}

fn assert_fails(args: &[&str], message: &str) {
    let (out, err, code) = run(args);
    assert_eq!(out, "", "{args:?}");
    assert_eq!(err.trim_end(), format!("error: {message}"), "{args:?}");
    assert_eq!(code, Some(1), "{args:?}");
}

#[test]
fn summary() {
    let (out, err, code) = run(&["summary", &fixture("budget.txt")]);
    assert_eq!(out, "entries 9\nincome 5000.00\nspending 2189.70\nbalance 2810.30\n");
    assert_eq!(err, "");
    assert_eq!(code, Some(0));
}

#[test]
fn summary_of_two_files() {
    let (out, _, code) = run(&["summary", &fixture("budget.txt"), &fixture("extra.txt")]);
    assert_eq!(out, "entries 12\nincome 5000.00\nspending 2334.80\nbalance 2665.20\n");
    assert_eq!(code, Some(0));
}

#[test]
fn month() {
    let (out, _, code) = run(&["month", "2026-04", &fixture("budget.txt")]);
    assert_eq!(
        out,
        "rent                    -950.00\ntransport                -12.50\nsalary                  2500.00\nTOTAL                   1537.50\n"
    );
    assert_eq!(code, Some(0));
}

#[test]
fn month_of_two_files() {
    let (out, err, code) = run(&["month", "2026-03", &fixture("budget.txt"), &fixture("extra.txt")]);
    assert_eq!(
        out,
        "rent                    -950.00\n\
         food                    -279.30\n\
         fun                      -40.00\n\
         transport                -23.00\n\
         salary                  2500.00\n\
         TOTAL                   1207.70\n"
    );
    assert_eq!(err, "");
    assert_eq!(code, Some(0));
}

#[test]
fn check() {
    let (limits, budget, extra) = (fixture("limits.txt"), fixture("budget.txt"), fixture("extra.txt"));
    let (out, err, code) = run(&["check", &limits, "2026-03", &budget]);
    assert_eq!(out, "food over by 54.20 (spent 254.20 of 200.00)\n");
    assert_eq!(err, "");
    assert_eq!(code, Some(0));
    let (out, _, _) = run(&["check", &limits, "2026-03", &budget, &extra]);
    assert_eq!(out, "food over by 79.30 (spent 279.30 of 200.00)\n");
    let (out, _, code) = run(&["check", &limits, "2026-04", &budget]);
    assert_eq!(out, "within limits\n");
    assert_eq!(code, Some(0));
    // April's 80.00 on fun (limit 50.00) is in the second file
    let (out, _, _) = run(&["check", &limits, "2026-04", &budget, &extra]);
    assert_eq!(out, "fun over by 30.00 (spent 80.00 of 50.00)\n");
}

#[test]
fn unreadable_files() {
    assert_fails(&["summary", "no/such file.txt"], "cannot read no/such file.txt");
    let budget = fixture("budget.txt");
    assert_fails(&["month", "2026-03", &budget, "gone.txt"], "cannot read gone.txt");
    assert_fails(&["check", "no/such limits", "2026-03", &budget], "cannot read no/such limits");
}

#[test]
fn errors_name_the_file() {
    let bad = temp_file("bad", "2026-03-01 +1.00 a\n2026-03-01 +1.00 B\n");
    let bad = bad.to_str().unwrap();
    let budget = fixture("budget.txt");
    assert_fails(&["summary", bad], &format!("{bad} line 2: bad category"));
    assert_fails(&["summary", &budget, bad], &format!("{bad} line 2: bad category"));
    // each file must be in date order by itself, whatever the other files hold
    let late = temp_file("late", "2026-12-01 +1.00 a\n");
    let late = late.to_str().unwrap();
    assert!(run(&["summary", late, &budget]).2 == Some(0));
    let unordered = temp_file("unordered", "2026-03-05 +1.00 a\n2026-03-01 +1.00 a\n");
    let unordered = unordered.to_str().unwrap();
    assert_fails(&["month", "2026-03", &budget, unordered], &format!("{unordered} line 2: out of date order"));
    // the first error in command-line order wins
    assert_fails(&["summary", bad, "gone.txt"], &format!("{bad} line 2: bad category"));
    assert_fails(&["summary", "gone.txt", bad], "cannot read gone.txt");

    let limits = temp_file("limits", "food 1.00\nfood 2.00\n");
    let limits = limits.to_str().unwrap();
    assert_fails(&["check", limits, "2026-03", &budget], &format!("{limits} line 2: duplicate category"));
    assert_fails(&["check", limits, "2026-03", bad], &format!("{limits} line 2: duplicate category"));
    for p in [bad, late, unordered, limits] {
        std::fs::remove_file(p).unwrap();
    }
}

#[test]
fn usage() {
    let budget = fixture("budget.txt");
    let cases: Vec<Vec<&str>> = vec![
        vec![],
        vec!["summary"],
        vec!["month", "2026-13", &budget],
        vec!["month", "2026-03"],
        vec!["month", &budget, "2026-03"],
        vec!["nope", "x"],
        vec!["check", "x", "2026-03"],
        vec!["check", "x", "2026-13", &budget],
        vec!["check", "x", &budget, "2026-03"],
    ];
    for args in cases {
        assert_fails(&args, USAGE);
    }
}
