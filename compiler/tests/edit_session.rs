//! Run the shipped local session command; no tools are needed for check.
#[test]
fn edit_loop_preserves_clean_outcomes() {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let result = std::process::Command::new(python)
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/edit_loop/verify.py"
        ))
        .args(["--thorn", env!("CARGO_BIN_EXE_thorn")])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
