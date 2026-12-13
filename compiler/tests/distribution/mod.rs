use super::{fs, Scratch};
use std::path::Path;

const LIBRARY: &str = "[package]\nname = \"pace\"\nversion = \"1.0.0\"\nedition = \"v1\"\n";
const IMAGE: &str = "target/pace-1.0.0.thpkg";
const DEST: &str = "vendor/pace-1-0-0";

fn producer() -> Scratch {
    let d = Scratch::new();
    fs::create_dir_all(d.0.join("src/clock")).unwrap();
    d.write("thorn.toml", LIBRARY);
    d.write("src/lib.th", "use clock.ms\nconvert(x:int)=ms.double(x)\n");
    d.write("src/clock/ms.th", "double(x:int)=x*2\n");
    d.write("src/unrelated.c", "not part of a source package");
    d
}

fn pack(d: &Scratch) -> String {
    let result = d.ok(&["pack"]);
    let hash = result.split_whitespace().nth(1).unwrap();
    assert!(hash.starts_with("sha256:") && hash.len() == 71);
    hash.into()
}

fn fetch(d: &Scratch, path: &Path, digest: &str) {
    d.ok(&["fetch", "pace@1.0.0", path.to_str().unwrap(), digest]);
}

#[test]
fn install_pin_restore_and_explicit_upgrade() {
    let lib = producer();
    let hash = pack(&lib);
    lib.write("src/clock/ms.th", "double(x:int)=x*2\r\n");
    assert_eq!(hash, pack(&lib));
    let app = Scratch::project();
    let path = lib.0.join(IMAGE);
    let manifest = fs::read(app.0.join("thorn.toml")).unwrap();
    fetch(&app, &path, &hash);
    assert_eq!(fs::read(app.0.join("thorn.toml")).unwrap(), manifest);
    assert!(!app.0.join("thorn.lock").exists());
    assert!(!app.0.join(DEST).join("src/unrelated.c").exists());
    assert!(app.ok(&["add", DEST]).contains(&hash));
    app.write("src/main.th", "use pkg.pace\nprint(pace.convert(21))\n");
    let original_lock = fs::read(app.0.join("thorn.lock")).unwrap();
    fs::rename(app.0.join(DEST), app.0.join("saved")).unwrap();
    assert!(!app.invoke(&["build"]).status.success());
    // Fetch can repair a missing directory without a second lock step.
    fetch(&app, &path, &hash);
    assert_eq!(fs::read(app.0.join("thorn.lock")).unwrap(), original_lock);
    assert_eq!(app.ok(&["run"]), "42\n");
    lib.write("thorn.toml", &LIBRARY.replace("1.0.0", "1.1.0"));
    lib.write("src/clock/ms.th", "double(x:int)=x*3\n");
    let new_hash = pack(&lib);
    let new_image = lib.0.join("target/pace-1.1.0.thpkg");
    app.ok(&[
        "fetch",
        "pace@1.1.0",
        new_image.to_str().unwrap(),
        &new_hash,
    ]);
    drop(lib); // No server, archive, or original files remain at build time.
    assert_eq!(app.ok(&["run"]), "42\n");
    let manifest = fs::read_to_string(app.0.join("thorn.toml")).unwrap();
    app.write("thorn.toml", &manifest.replace(DEST, "vendor/pace-1-1-0"));
    assert!(!app.invoke(&["check"]).status.success());
    assert_eq!(fs::read(app.0.join("thorn.lock")).unwrap(), original_lock);
    assert!(app.ok(&["lock"]).contains(&new_hash));
    assert_eq!(app.ok(&["run"]), "63\n");
}

#[test]
fn reject_invalid_downloads_without_publishing_or_clobbering() {
    let lib = producer();
    let hash = pack(&lib);
    let path = lib.0.join(IMAGE);
    let source = path.to_str().unwrap();
    let app = Scratch::project();
    for (id, file, pin) in [
        ("pace@1.0.0", source, "missing"),
        ("pace@1.0.0", source, &"0".repeat(64)),
        ("other@1.0.0", source, &hash),
        ("pace@2.0.0", source, &hash),
        ("pace@1.0", source, &hash),
        ("pace@1.0.0", "http://example.invalid", &hash),
    ] {
        assert!(!app.invoke(&["fetch", id, file, pin]).status.success());
        assert!(!app.0.join("vendor").exists());
        assert!(!app.0.join("thorn.lock").exists());
    }
    fetch(&app, &path, &hash);
    app.write("vendor/pace-1-0-0/src/lib.th", "# local work\n");
    assert!(!app
        .invoke(&["fetch", "pace@1.0.0", source, &hash])
        .status
        .success());
    assert_eq!(
        fs::read_to_string(app.0.join(DEST).join("src/lib.th")).unwrap(),
        "# local work\n"
    );
}

#[test]
fn only_leaf_source_libraries_pack() {
    let lib = producer();
    for extra in [
        "native = \"bridge-v1\"\n",
        "[dependencies]\nlaps = \"vendor/laps\"\n",
    ] {
        lib.write("thorn.toml", &format!("{LIBRARY}{extra}"));
        assert!(!lib.invoke(&["pack"]).status.success());
        assert!(!lib.0.join(IMAGE).exists());
    }
    lib.write("thorn.toml", LIBRARY);
    lib.write("src/main.th", "print(1)\n");
    assert!(!lib.invoke(&["pack"]).status.success());
}
