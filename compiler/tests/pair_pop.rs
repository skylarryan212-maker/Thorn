//! Direct integer pair heap removal preserves ordinary list layout and snapshots.
use std::{fs, process::Command};
use thorn::{compile_to_c, diag::Source, Options};

fn emit(src: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("pair.th", src), Options { v1 }).unwrap()
}

#[test]
fn direct_plain_integer_pairs_only() {
    for v1 in [false, true] {
        let s = emit(
            "q=[(0,1),(3,4)]\nold=q\nprint(q.heappop,q.heappop,old.len)\n",
            v1,
        );
        assert_eq!(s.matches("static inline int pair_less_").count(), 1);
        assert!(s.contains("if (c + 1 < n) c += pair_less_"));
        for other in [
            "q=[3,8]\nprint(q.heappop)\n",
            "q=[(1,2,3),(4,5,6)]\nprint(q.heappop)\n",
            "q=[(1,1.0),(4,2.0)]\nprint(q.heappop)\n",
            "q=[(3,\"a\"),(7,\"b\")]\nprint(q.heappop)\n",
            "q=[(0,1)]\nq.heappush((2,3))\nprint(q.heappop)\n",
            "q=[(1,2),(3,4)]\nprint(q.sort)\n",
        ] {
            assert!(!emit(other, v1).contains("pair_less_"), "{other}");
        }
    }
}

#[test]
fn equal_children_take_the_left_path_and_keep_the_old_list() {
    let dir = std::env::temp_dir().join(format!("thorn-pair-pop-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let program = r#"q=[(-5,0),(1,2),(1,2),(2,1),(2,3),(2,4),(9,8)]
old=q
p,r=q.heappop
print(p,r,q.len,old.len)
for a,b in q:print(a,b)
print(old[0][0],old[3][0],old[6][0])
q.heappush((-2147483649,2147483648))
a,b=q.heappop
print(a,b)
"#;
    fs::write(dir.join("pop.th"), program).unwrap();
    for v1 in [false, true] {
        let out = Command::new(env!("CARGO_BIN_EXE_thorn"))
            .current_dir(&dir)
            .arg("run")
            .args(v1.then_some("--v1"))
            .arg("pop.th")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        let text = String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n");
        assert_eq!(
            text,
            "-5 0 6 7\n1 2\n2 1\n1 2\n9 8\n2 3\n2 4\n-5 2 9\n-2147483649 2147483648\n"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
