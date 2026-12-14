//! Check the installed native command on all three CI platforms. The real
//! Tk and browser acceptance tests are separate; no GUI or service required.
#[test]
fn relay_native_state() {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let output = std::process::Command::new(python)
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/relay/tools/verify.py"
        ))
        .args(["--thorn", env!("CARGO_BIN_EXE_thorn")])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
