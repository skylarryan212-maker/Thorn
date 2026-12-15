//! Only the one-shot whitespace decimal map can take the bulk input path.
use std::io::Write;
use std::process::{Command, Stdio};
use thorn::driver::{build_cached, CCompiler};
use thorn::{compile_to_c, diag::Source, Options};

fn emit(text: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("prefix.th", text), Options { v1 }).unwrap()
}

const DIRECT: &str = "print(stdin.split.map{int(_)})\n";
const HELD: &str = "s=stdin;print(s.split.map{int(_)})\n";
const MARKER: &str = "while (rt_fill_ws_ints(";

#[test]
fn one_bulk_read() {
    for v1 in [false, true] {
        for text in [DIRECT, include_str!("../../tests/run/decimal_prefix.th")] {
            let c = emit(text, v1);
            assert!(c.contains(MARKER));
        }
        for text in [
            HELD,
            "print(stdin.split.map{int(_,16)})\n",
            "print(stdin.split.map{int(_)+1})\n",
            "print(stdin.split(\",\").map{int(_)})\n",
            "print(stdin.split.map{int(_)})\nprint(stdin)\n",
            "for i in range(2):print(stdin.split.map{int(_)})\n",
        ] {
            assert!(!emit(text, v1).contains(MARKER), "{text}");
        }
    }
    assert!(!emit("print(stdin.split.map{int(_)??0})\n", true).contains(MARKER));
}

#[test]
fn fallback_reports_the_same_first_error() {
    let cc = CCompiler::find().unwrap();
    for v1 in [false, true] {
        let fast = build_cached(&emit(DIRECT, v1), &cc, "-O2").unwrap();
        let slow = build_cached(&emit(HELD, v1), &cc, "-O2").unwrap();
        // Test both a spare slot and a growth boundary before a bad token.
        for (extra, bad) in ["1x", "2_3_", "-", "3é", "9:8", "9223372036854775808"]
            .iter()
            .enumerate()
        {
            let input = format!("0 9999999 0012 {}{bad} 4567 bad", "42 ".repeat(extra));
            let mut errors = Vec::new();
            for exe in [&fast, &slow] {
                let mut child = Command::new(exe)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .unwrap();
                child
                    .stdin
                    .take()
                    .unwrap()
                    .write_all(input.as_bytes())
                    .unwrap();
                let out = child.wait_with_output().unwrap();
                assert_eq!(out.status.code(), Some(101), "{input}");
                assert!(out.stdout.is_empty() && !out.stderr.is_empty());
                errors.push(out.stderr);
            }
            assert_eq!(errors[0], errors[1], "{input}");
        }
    }
}
