//! Indexed decimal records have two independent guards: a private list
//! of input lines, then a batch of disjoint writes with no observers.
use std::io::Write;
use std::process::{Command, Stdio};
use thorn::{
    compile_to_c,
    diag::Source,
    driver::{build_cached, CCompiler},
    Options,
};

const INDEXED: &str = "/* indexed decimal rows */";
const BUCKETS: &str = "/* reserve private buckets */";
const DATA:&str="lines=stdin.lines\nn=int(lines[0])\nout=[[]]*2\ni=-1;u=-1;v=-1\nfor i in range(1,n+1):\n a,b=lines[i].split\n u=int(a);v=int(b)\n out[u].push(v)\nprint(i,u,v,out[0].len,out[1].len,out[0][1],out[1][-1])\n";
fn emit(src: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("rows.th", src), Options { v1 })
        .unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn private_rows_only() {
    for v1 in [false, true] {
        assert!(emit(DATA, v1).contains(BUCKETS));
        assert!(
            emit(include_str!("../../tests/run/indexed_decimal_rows.th"), v1).contains(INDEXED)
        );
        for src in [
            DATA.replace("range(1,n+1)", "range(1,n+1,2)"),
            DATA.replace("lines[i]", "lines[i-1]"),
            DATA.replace("a,b=", "print(lines[1]);a,b="),
            DATA.replace("a,b=", "print(lines.len);a,b="),
            DATA.replace("a,b=", "lines[i]=\"1 2\";a,b="),
            DATA.replace("n=int", "alias=lines\nn=int"),
            DATA.replace("int(b)", "int(a)"),
            DATA.replace("int(b)", "int(b,16)"),
            DATA.replace("out[u].push(v)", "print([1].map{b});out[u].push(v)"),
            DATA.to_owned() + "print(stdin)\n",
        ] {
            assert!(!emit(&src, v1).contains(INDEXED), "{src}");
        }
        for src in [
            DATA.replace("out[u].push(v)", "out[u].push(v)\n out[v].push(u)"),
            DATA.replace("out[u].push(v)", "out[u].push(v)\n print(out)"),
            DATA.replace("out[u].push(v)", "out[i].push(v)"),
            DATA.replace("out[u].push(v)", "out[u].push(v+1)"),
        ] {
            let c = emit(&src, v1);
            assert!(c.contains(INDEXED) && !c.contains(BUCKETS), "{src}");
        }
    }
    assert!(!emit(&DATA.replace("int(a)", "int(a)??0"), true).contains(INDEXED));
}

#[test]
fn bulk_prefix_replays_or_resumes_at_first_miss() {
    let c = emit(DATA, false);
    let exe = build_cached(&c, &CCompiler::find().unwrap(), "-O2").unwrap();
    let run = |special: &str| {
        let mut child = Command::new(&exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = String::from("1024\n");
        for i in 0..1024 {
            if i == 509 {
                input.push_str(special);
            } else {
                input.push_str(&format!("{} {}\n", i % 2, i));
            }
        }
        // The loop can consume every requested row on the fast path
        // without parsing the unused suffix.
        input.push_str("not a requested record\n");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    for row in ["1 509\n", "-1 +509\r\n", "1 9223372036854775807\n"] {
        let out = run(row);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap().trim(),
            "1024 1 1023 512 512 2 1023"
        );
    }
    for (row, message) in [
        ("2 1\n", "index 2 out of range (length 2)"),
        ("1 xyz extra\n", "expected exactly 2 items to unpack"),
    ] {
        let out = run(row);
        assert_eq!(out.status.code(), Some(101));
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(message),
            "{out:?}"
        );
    }
}
