//! Run the same offline CLI, reference and recovery fixtures on all
//! three desktop CI jobs. No network, user database or persistent files.
#[test]
fn desktop_catalogue() {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let output = std::process::Command::new(python)
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/catalogue/verify.py"
        ))
        .args(["--thorn", env!("CARGO_BIN_EXE_thorn")])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
