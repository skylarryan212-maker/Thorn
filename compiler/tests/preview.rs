//! Exercise the public CLI, including statements that return through an error edge.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const THORN: &str = env!("CARGO_BIN_EXE_thorn");

fn run(dir: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(THORN)
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn err(p: &Output) -> String {
    String::from_utf8_lossy(&p.stderr).replace('\r', "")
}

#[test]
fn breakpoint_and_step_across_real_frames_without_modifying_stdout() {
    let laps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/laps");
    let normal = run(&laps, &["run", "--", "fixtures/laps.csv"], "");
    let session = run(
        &laps,
        &[
            "debug",
            "--break",
            "src/timing.th:5",
            "--",
            "fixtures/laps.csv",
        ],
        "where\r\nstep\r\ncontinue\r\n",
    );
    assert!(
        normal.status.success() && session.status.success(),
        "{}",
        err(&session)
    );
    assert_eq!(session.stdout, normal.stdout);
    assert!(normal.stderr.is_empty());
    let trace = err(&session);
    assert!(!trace.contains("examples/laps/"), "{trace}");
    for frame in [
        "breakpoint at ",
        "./src/timing.th:5 in timing__row",
        "parts=text.split",
        "#0 timing__row at ",
        "#1 timing_standings at ",
        "#2 timing_report at ",
        "#3 main at ",
        "step at ",
        "./src/timing.th:6 in timing__row",
    ] {
        assert!(trace.contains(frame), "missing {frame:?} in {trace}");
    }
    assert_eq!(trace.matches("breakpoint at ").count(), 1);
}

#[test]
fn errors_and_propagated_returns_unwind_before_the_next_stop() {
    let root = std::env::temp_dir().join(format!("thorn preview test {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(
        root.join("thorn.toml"),
        "[package]\nname=\"debugger\"\nversion=\"0.1.0\"\nedition=\"v1\"\n",
    )
    .unwrap();
    let src = root.join("src/main.th");
    std::fs::write(
        &src,
        "parse(s:str):int!str=int(s)?\nf()=parse(\"bad\")??41\nx=f()\nprint(x+1)\n",
    )
    .unwrap();
    let result = run(
        &root,
        &["debug", "--break", "src/main.th:4"],
        "where\ncontinue\n",
    );
    assert!(result.status.success(), "{}", err(&result));
    assert_eq!(result.stdout, b"42\n");
    let trace = err(&result);
    assert!(
        trace.contains("#0 main at ") && !trace.contains("#1 "),
        "{trace}"
    );
    let failed = run(&root, &["debug", "--break", "src/main.th:0"], "");
    assert!(!failed.status.success());
    assert!(failed.stdout.is_empty());
    std::fs::write(&src, "print(stdin)\n").unwrap();
    let failed = run(&root, &["debug", "--break", "src/main.th:1"], "");
    assert!(!failed.status.success() && err(&failed).contains("stdin"));
    std::fs::write(&src, "no_alloc add(x:int):int=x+1\nprint(add(4))\n").unwrap();
    let failed = run(&root, &["debug", "--break", "src/main.th:2"], "");
    assert!(!failed.status.success() && err(&failed).contains("no_alloc"));
    std::fs::write(&src, "if args.len:\n print(4)\nprint(5)\n").unwrap();
    let missed = run(&root, &["debug", "--break", "src/main.th:2"], "");
    assert!(
        missed.status.success() && err(&missed).contains("breakpoint not reached"),
        "{}",
        err(&missed)
    );
    assert_eq!(missed.stdout, b"5\n");
    let quit = run(&root, &["debug", "--break", "src/main.th:3"], "quit\n");
    assert_eq!(quit.status.code(), Some(130));
    assert!(quit.stdout.is_empty());
    std::fs::write(&src, "print(2**63)\n").unwrap();
    let panic = run(&root, &["debug", "--break", "src/main.th:1"], "continue\n");
    assert_eq!(panic.status.code(), Some(101), "{}", err(&panic));
    assert!(err(&panic).contains("overflow"));
    assert!(!root.join("target").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn missing_tool_has_a_remedy_and_check_remains_independent() {
    let laps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/laps");
    let invoke = |arg: &str| {
        Command::new(THORN)
            .arg(arg)
            .current_dir(&laps)
            .env(
                "THORN_CC",
                "no-thorn-c-compiler-installed --local-wrapper-flag",
            )
            .output()
            .unwrap()
    };
    let missing = invoke("doctor");
    assert!(!missing.status.success());
    assert!(err(&missing).contains("THORN_CC"), "{}", err(&missing));
    assert!(!String::from_utf8_lossy(&missing.stdout).contains("local-wrapper-flag"));
    assert!(!err(&missing).contains("local-wrapper-flag"));
    assert!(invoke("check").status.success());
}

#[test]
fn debug_stops_only_on_conditions_as_they_execute() {
    let root = std::env::temp_dir().join(format!("thorn debug conditions {}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(
        root.join("thorn.toml"),
        "[package]\nname=\"conditions\"\nversion=\"0.1.0\"\nedition=\"v1\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/main.th"),
        "i=0\nwhile i<2:\n i+=1\nif args.len:\n print(1)\nelif i==2:\n print(2)\n",
    )
    .unwrap();
    let args = ["debug", "--break", "src/main.th:6"];
    let hit = run(&root, &args, "where\ncontinue\n");
    assert!(hit.status.success(), "{}", err(&hit));
    assert!(
        err(&hit).contains("breakpoint at ./src/main.th:6"),
        "{}",
        err(&hit)
    );
    assert_eq!(hit.stdout, b"2\n");
    let missed = run(
        &root,
        &["debug", "--break", "src/main.th:6", "--", "skip"],
        "",
    );
    assert!(missed.status.success() && err(&missed).contains("breakpoint not reached"));
    assert_eq!(missed.stdout, b"1\n");
    let steps = run(
        &root,
        &["debug", "--break", "src/main.th:2"],
        "step\nstep\nstep\nstep\ncontinue\n",
    );
    let trace = err(&steps);
    assert!(steps.status.success(), "{trace}");
    assert_eq!(
        trace.matches("step at ./src/main.th:2").count(),
        2,
        "{trace}"
    );
    assert_eq!(
        trace.matches("step at ./src/main.th:3").count(),
        2,
        "{trace}"
    );
    assert_eq!(steps.stdout, b"2\n");
    std::fs::remove_dir_all(root).unwrap();
}
