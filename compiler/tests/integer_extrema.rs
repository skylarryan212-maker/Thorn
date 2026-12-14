//! Direct i64 and i32 scans may avoid a slice, but must preserve values and errors.
use std::{fs, process::Command};
use thorn::{compile_to_c, diag::Source, Options};

fn c(src: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("extent.th", src), Options { v1 }).unwrap()
}

#[test]
fn plain_i64_and_i32_lists_only() {
    for v1 in [false, true] {
        let out = c("xs=[2,3,1]\nprint(min(xs[1:]),max(xs))\n", v1);
        assert!(out.contains(" = int_min_T"));
        assert!(out.contains(" = int_max_T"));
        assert!(out.contains("slice_bounds(len_T"));
        assert!(!out.contains(" = slice_T"));
        let top = c("xs=[3,1,2]\nprint(min(xs.sort{_}[:2]))\n", v1);
        assert!(top.contains(" = sorttop_int("));
        for src in [
            "xs=[3.5,7.0,2.1]\nprint(min(xs[:2]))\n",
            "xs=[\"m\",\"a\"]\nprint(max(xs))\n",
            "xs=[(3,1),(2,2)]\nprint(min(xs[1:]))\n",
            "xs=[3,1,2]\nprint(xs.min{_},xs.max{-_})\n",
            "print(min(4,5),max(4,5))\n",
        ] {
            let out = c(src, v1);
            assert!(
                !out.contains("int_min_T") && !out.contains("int_max_T"),
                "{src}"
            );
        }
    }
    let narrow = c(
        "xs=[i32(3),i32(2),i32(-1)]\nprint(min(xs[1:]),max(xs))\n",
        true,
    );
    assert!(narrow.contains("static int32_t int_min_T"));
    assert!(narrow.contains("static int32_t int_max_T"));
    assert!(narrow.contains("slice_bounds(len_T"));
    assert!(!narrow.contains(" = slice_T"));
    for ty in ["i8", "i16", "u8", "u16", "u32", "u64", "f32"] {
        let fallback = c(
            &format!("xs=[{ty}(3),{ty}(2)]\nprint(min(xs),max(xs))\n"),
            true,
        );
        assert!(
            !fallback.contains("int_min_T") && !fallback.contains("int_max_T"),
            "{ty}"
        );
    }
}

#[test]
fn extremes_bounds_and_snapshot() {
    let dir = std::env::temp_dir().join(format!("thorn-int-extreme-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let run = |text: &str, v1: bool| {
        fs::write(dir.join("extent.th"), text).unwrap();
        Command::new(env!("CARGO_BIN_EXE_thorn"))
            .current_dir(&dir)
            .arg("run")
            .args(v1.then_some("--v1"))
            .arg("extent.th")
            .output()
            .unwrap()
    };
    for v1 in [false, true] {
        let ok = run(
            "v=[-9223372036854775808,9,9,5,2,7,4,3,8,6,9223372036854775807]\nprint(min(v),max(v),min(v[1:-1]),max(v[1:-1]),min(v[-2:-1]),max(v[-200:3]))\n",
            v1,
        );
        assert!(ok.status.success() && ok.stderr.is_empty(), "{ok:?}");
        assert_eq!(
            std::str::from_utf8(&ok.stdout).unwrap().trim(),
            "-9223372036854775808 9223372036854775807 2 9 6 9"
        );
        for op in ["min", "max"] {
            let err = run(
                &format!("v=[7,1]\nprint(\"before\")\nprint({op}(v[2:1]))\n"),
                v1,
            );
            assert!(!err.status.success());
            assert_eq!(std::str::from_utf8(&err.stdout).unwrap().trim(), "before");
            let msg = String::from_utf8_lossy(&err.stderr);
            assert!(
                msg.contains("extent.th:3") && msg.contains(&format!("{op} of an empty list")),
                "{err:?}"
            );
        }
    }
    let narrow = run(
        "v=[i32(-2147483648),i32(7),i32(2147483647),i32(-4)]\nprint(min(v),max(v),min(v[1:-1]),max(v[1:-1]))\n",
        true,
    );
    assert!(
        narrow.status.success() && narrow.stderr.is_empty(),
        "{narrow:?}"
    );
    assert_eq!(
        std::str::from_utf8(&narrow.stdout).unwrap().trim(),
        "-2147483648 2147483647 7 2147483647"
    );
    let alias = run(
        "shift(&x:[int])=\n x[1]=52\n return 3\nx=[7,10,-4,6]\nprint(max(x[:shift(&x)]),x[1])\n",
        true,
    );
    assert!(
        alias.status.success() && alias.stderr.is_empty(),
        "{alias:?}"
    );
    assert_eq!(std::str::from_utf8(&alias.stdout).unwrap().trim(), "10 52");
    fs::remove_dir_all(dir).unwrap();
}
