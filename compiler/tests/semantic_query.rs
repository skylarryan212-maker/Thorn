//! Real CLI regression without a browser, model, network or C compiler.
#[test]
fn project_binding_and_rename_receipts() {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let result = std::process::Command::new(python)
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/strategy/replay.py"
        ))
        .args(["--query-only", "--thorn", env!("CARGO_BIN_EXE_thorn")])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{result:?}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
