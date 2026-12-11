//! Run the shipped binary in an independent directory (not a fixture already
//! containing a build result). Keep this covered on each of the CI platforms.
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

pub struct Scratch(pub PathBuf);
impl Scratch {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        loop {
            let p = std::env::temp_dir().join(format!(
                "thorn projects {} {}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
    fn invoke(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_thorn"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn ok(&self, args: &[&str]) -> String {
        let o = self.invoke(args);
        assert!(o.status.success(), "{args:?}: {o:?}");
        String::from_utf8(o.stdout).unwrap().replace("\r\n", "\n")
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap()
    }
    fn project() -> Self {
        let mut dir = Self::new();
        dir.ok(&["new", "race-day"]);
        assert!(!dir.invoke(&["new", "race-day"]).status.success());
        dir.0.push("race-day");
        dir
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if self.0.ends_with("race-day") {
            self.0.pop();
        }
        fs::remove_dir_all(&self.0).unwrap()
    }
}

#[test]
fn starter_from_scratch_and_test_failures() {
    let dir = Scratch::project();
    assert_eq!(
        dir.ok(&["check", "--diagnostic-format=json"]),
        "{\"version\":1,\"diagnostics\":[]}\n"
    );
    assert_eq!(dir.ok(&["run"]), "Hello, world!\n");
    assert_eq!(dir.ok(&["run", "--", "--v1"]), "Hello, --v1!\n");
    dir.ok(&["build"]);
    let exe = dir
        .0
        .join("target/race_day")
        .with_extension(std::env::consts::EXE_EXTENSION);
    let o = Command::new(exe).arg("A").output().unwrap();
    assert!(o.status.success());
    assert_eq!(String::from_utf8(o.stdout).unwrap().trim(), "Hello, A!");
    assert!(dir.ok(&["test"]).contains("1 passed"));
    dir.write("tests/failure.th", "exit(5)\n");
    let o = dir.invoke(&["test"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("1 of 2 tests failed"));
    assert!(String::from_utf8_lossy(&o.stdout).contains("ok greeting.th"));
}

#[test]
fn diamond_init_and_content_invalidation() {
    let dir = Scratch::project();
    dir.write("src/main.th", "use a\nuse b\nprint(a.x,b.y)\n");
    dir.write("src/a.th", "use shared\nx=shared.identity(3)\n");
    dir.write("src/b.th", "use shared\ny=shared.identity(\"car\")\n");
    dir.write(
        "src/shared.th",
        "init()=\n print(\"init\")\n 0\nz=init()\nidentity(x)=x\n",
    );
    assert_eq!(dir.ok(&["run"]), "init\n3 car\n");
    dir.write("src/shared.th", "identity(x)=x+x\n");
    assert_eq!(dir.ok(&["run"]), "6 carcar\n");
    dir.write("src/shared.th", "identity(x)=x.no_such_field\n");
    let bad = dir.invoke(&["check", "--diagnostic-format=json"]);
    assert!(!bad.status.success() && bad.stderr.is_empty());
    let json = String::from_utf8(bad.stdout).unwrap();
    assert!(
        json.contains("shared.th") && json.contains("THORN_TYPE"),
        "{json}"
    );
    fs::remove_file(dir.0.join("src/shared.th")).unwrap();
    assert!(!dir.invoke(&["run"]).status.success());
}

#[test]
fn invalid_manifest_and_cycles_fail_without_running() {
    let dir = Scratch::project();
    dir.write("src/main.th", "use a\n");
    dir.write("src/a.th", "use b\n");
    dir.write("src/b.th", "use a\n");
    let bad = dir.invoke(&["check"]);
    assert!(String::from_utf8_lossy(&bad.stderr).contains("modules use each other"));
    dir.write("thorn.toml", "[package]\nname=\"a\"\nname=\"b\"\n");
    let o = dir.invoke(&["check", "--diagnostic-format", "json"]);
    assert!(!o.status.success() && o.stderr.is_empty());
    assert!(String::from_utf8_lossy(&o.stdout).contains("duplicate key name"));
}

#[test]
fn laps_checks_the_bundled_library_and_runs_both_tests() {
    let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/laps");
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_thorn"))
            .current_dir(&example)
            .args(args)
            .output()
            .unwrap()
    };
    for args in [&["check", "--library"][..], &["test"]] {
        let o = cli(args);
        assert!(o.status.success(), "{o:?}");
    }
    let o = cli(&["run", "--", "fixtures/laps.csv"]);
    assert!(o.status.success(), "{o:?}");
    assert_eq!(
        String::from_utf8(o.stdout).unwrap().trim(),
        r#"{"file":"laps.csv","results":[{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248},{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553}]}"#
    );
    let missing = cli(&["run", "--", "fixtures/not-found.csv"]);
    assert_eq!(missing.status.code(), Some(1));
}
