//! Temporary zip elision is deliberately separate from Thorn's materialized zip value.
use std::{fs, process::Command};
use thorn::{compile_to_c, diag::Source, Options};

const EXERCISE: &str = r#"drive(a,b)=
 x=90;y=91
 total=0
 for x,y in a.zip(b):
  if x==7:break
  if x<0:continue
  total+=x*y
 print(total,x,y)
drive([2,-1,7,9],[3,4,5])
drive([2,4],[5,6,7])
empty:[int]=[]
drive(empty,[1])
drive([1,2],empty)
same=[6,-2,3]
drive(same,same)
"#;
fn require(src: &str, v1: bool, expected: bool) {
    let c = compile_to_c(&mut Source::new("pair.th", src), Options { v1 }).unwrap();
    assert_eq!(
        c.matches("/* direct integer zip */").count(),
        usize::from(expected),
        "{src}"
    );
    assert_eq!(
        c.matches("for (int64_t zi = ").count(),
        usize::from(!expected),
        "{src}"
    );
}

#[test]
fn only_direct_integer_pairs() {
    for v1 in [false, true] {
        for src in [
            EXERCISE,
            "a=[1,2];b=[3,4]\nfor x,y in a.zip(b):print(x,y)\n",
            "a=[1,2]\nfor x,y in a.zip(a):print(x,y)\n",
        ] {
            require(src, v1, true);
        }
        for src in [
            "a=[1,2];b=[3,4];z=a.zip(b)\nfor x,y in z:print(x,y)\n",
            "a=[1,2];b=[3,4]\nfor p in a.zip(b):print(p)\n",
            "a=[\"a\",\"b\"];b=[3,4]\nfor x,y in a.zip(b):print(x,y)\n",
            "a=[1.5];b=[3,4]\nfor x,y in a.zip(b):print(x,y)\n",
            "a=[1,2];b=[3,4]\nfor x,y in a.zip(b):a[0]+=1\nprint(a)\n",
            "b=[3,4]\nfor x,y in [1,2].zip(b):print(x,y)\n",
            "a=[1,2];b=[3,4]\nfor x,y in a.zip(b[:]):print(x,y)\n",
        ] {
            require(src, v1, false);
        }
    }
    for src in ["add(&xs)=xs[0]+=1\na=[1,2];b=[3,4]\nfor x,y in a.zip(b):add(&a)\nprint(a)\n","pair(&a,b)=\n for x,y in a.zip(b):print(x,y)\na=[1,2];b=[3,4]\npair(&a,b)\n","no_alloc add(&xs)=xs[0]+=1\na=[1,2];b=[3,4]\nfor x,y in a.zip(b):print(x,y)\nadd(&a)\nprint(a)\n"] {
        require(src,true,false);
    }
}

#[test]
fn shorter_operand_and_existing_binders() {
    let dir = std::env::temp_dir().join(format!("thorn-pair-loop-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("pair.th"), EXERCISE).unwrap();
    for v1 in [false, true] {
        let out = Command::new(env!("CARGO_BIN_EXE_thorn"))
            .current_dir(&dir)
            .arg("run")
            .args(v1.then_some("--v1"))
            .arg("pair.th")
            .output()
            .unwrap();
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n"),
            "6 7 5\n34 4 6\n0 90 91\n0 90 91\n45 3 3\n"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
