//! Hosted v1 parser rules: real CLI paths, no preprocessing.
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const GRAMMAR: &str = include_str!("fixtures/cursor_rules.th.txt");

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("thorn-cursor-rules-{}-{n}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(err) => panic!("creating scratch directory: {err}"),
            }
        }
    }

    fn put(&self, name: &str, source: &str) {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, source).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_thorn"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn success(result: Output) -> Vec<u8> {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

#[test]
fn rule_cursor_is_checked_and_mutated_in_order() {
    let s = Scratch::new();
    s.put("rules.th", GRAMMAR);
    s.put(
        "main.th",
        r#"use rules
for input in [[1,2,3,4,8],[7],[1,2,9],[77],[]]:
 cursor=rules.Cursor(input,0,true,0,[])
 rules.start(&cursor)
 print(cursor.at,cursor.err,cursor.out.join(","))
"#,
    );
    assert_eq!(
        success(s.run(&["run", "--v1", "main.th"])),
        b"4 0 10,1,102,20,2,3,30,4,8,40,5,0,255\n2 0 \n2 99 10,1,102,20,2,9\n0 44 \n1 0 \n",
    );
}

#[test]
fn format_checks_the_real_syntax_and_legacy_identifiers_are_untouched() {
    let s = Scratch::new();
    s.put("rules.th", &GRAMMAR.replace("take(2)", "take ( 2 )"));
    success(s.run(&["fmt", "--v1", "rules.th"]));
    success(s.run(&["fmt", "--v1", "--check", "rules.th"]));
    success(s.run(&["check", "--v1", "--library", "rules.th"]));
    assert!(fs::read_to_string(s.0.join("rules.th"))
        .unwrap()
        .contains("take(2)"));
    let disabled = s.run(&["check", "rules.th"]);
    assert!(!disabled.status.success());
    assert!(String::from_utf8_lossy(&disabled.stderr).contains("requires Thorn v1"));
    s.put(
        "old.th",
        "parser=2\nrule(x)=x+parser\non=4\notherwise=on\nprint(rule(otherwise))\n",
    );
    assert_eq!(success(s.run(&["run", "old.th"])), b"6\n");
    assert_eq!(success(s.run(&["run", "--v1", "old.th"])), b"6\n");
}

#[test]
fn diagnostics_refer_to_an_original_rule_or_contract_location() {
    let s = Scratch::new();
    let invalid = GRAMMAR.replace("on 1:", "on peek+1:");
    let line = invalid
        .lines()
        .position(|text| text.contains("on peek+1"))
        .unwrap()
        + 1;
    s.put("rules.th", &invalid);
    s.put(
        "main.th",
        "use rules\n# non-ASCII file graph: é\nprint(1)\n",
    );
    let result = s.run(&["check", "--v1", "--diagnostic-format=json", "main.th"]);
    assert!(!result.status.success());
    let json = String::from_utf8(result.stdout).unwrap();
    assert!(json.contains("\"path\":\"rules.th\""), "{json}");
    assert!(
        json.contains(&format!("\"line\":{line},\"column\":5")),
        "{json}"
    );
    assert!(
        json.contains("a parser token arm needs an integer tag"),
        "{json}"
    );

    for (before, after, message) in [
        (
            "eat,require,event",
            "eat,eat,event",
            "parser adapters must be distinct",
        ),
        (
            "eat,require,event",
            "eat,require,absent",
            "adapter must be defined once",
        ),
        ("err:int", "err:bool", "parser cursor field err must be int"),
        ("type Cursor", "type Other", "must name one record"),
        ("eat(&p:Cursor", "eat(p:Cursor", "adapter needs &Cursor"),
        ("tail()", "start()", "duplicate parser rule"),
        (
            "rule tail()=",
            "rule tail(pos:int)=",
            "cannot shadow a parser cursor name",
        ),
        ("raw(1)", "raw(1,2)", "raw needs 1 explicit argument"),
        (
            "if c==100:events.push(255)",
            "for p in [1]:print(p)",
            "cannot shadow a parser cursor name",
        ),
    ] {
        let source = GRAMMAR.replace(before, after);
        assert_ne!(source, GRAMMAR, "negative fixture missing {before}");
        s.put("rules.th", &source);
        let out = s.run(&["check", "--v1", "rules.th"]);
        assert!(!out.status.success(), "accepted invalid {after}");
        let diag = String::from_utf8_lossy(&out.stderr);
        assert!(diag.contains(message), "{after}: {diag}");
    }
}

#[test]
fn two_modules_have_independent_rule_contracts() {
    let s = Scratch::new();
    s.put("a.th", GRAMMAR);
    // Same spellings in both files, opposite opcode semantics in b.
    s.put(
        "b.th",
        &GRAMMAR.replace("p.out.push(kind)", "p.out.push(-kind)"),
    );
    s.put(
        "main.th",
        r#"use a
use b
left=a.Cursor([1,2,3,4,8],0,true,0,[])
right=b.Cursor([1,2,3,4,8],0,true,0,[])
a.start(&left)
b.start(&right)
print(left.out[0],right.out[0])
"#,
    );
    assert_eq!(success(s.run(&["run", "--v1", "main.th"])), b"10 -10\n");
}
