//! Loopback TLS fixtures use the Linux CI OpenSSL 3 and curl. This is
//! not a claim about externally hosted publishers or other TLS backends.
#[cfg(target_os = "linux")]
#[test]
fn release_workspaces() {
    let output = std::process::Command::new("python3")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/workspaces/verify.py"
        ))
        .args(["--thorn", env!("CARGO_BIN_EXE_thorn")])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
