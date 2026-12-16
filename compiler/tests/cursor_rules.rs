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

/// Use ordinary Thorn binding syntax inside parser rules. Only the implicit
/// cursor calls are fixed to the functions named in the directive.
#[test]
fn implicit_adapters_ignore_local_shadowing() {
    let s = Scratch::new();
    let (prefix, _) = GRAMMAR.split_once("rule start()=").unwrap();
    for (name, params, body, extra, expected) in [
        (
            "local",
            "",
            r#" classify={a,b->a.at+b+1000}
 step
 emit(peek,pos,raw)
"#,
            "",
            "1 7,1,107\n",
        ),
        (
            "typed_local",
            "",
            r#" classify:(Cursor,int)->int={a,b->a.at+b+1000}
 step
 emit(peek+classify(p,0),pos,raw)
"#,
            "",
            "1 1008,1,107\n",
        ),
        (
            "parameter",
            "classify:(Cursor,int)->int",
            r#" step
 emit(peek+classify(p,0),pos,raw)
"#,
            ",{a,b->a.at+b+1000}",
            "1 1008,1,107\n",
        ),
        (
            "destructure",
            "",
            r#" classify,add=({a,b->a.at+b+1000},2)
 step
 emit(peek+classify(p,add),pos,raw)
"#,
            "",
            "1 1010,1,107\n",
        ),
        (
            "loop",
            "",
            r#" step
 for classify in [19]:emit(peek,pos,classify)
"#,
            "",
            "1 7,1,19\n",
        ),
        (
            "pattern",
            "",
            r#" step
 match (true,23):
  (true,classify):emit(peek,pos,classify)
  _:panic("unexpected arm")
"#,
            "",
            "1 7,1,23\n",
        ),
        (
            "nested_callable",
            "",
            r#" step
 f={classify->peek+classify(p,0)}
 emit(f({a,b->a.at+b+1000}),pos,raw)
"#,
            "",
            "1 1008,1,107\n",
        ),
        (
            "mutating_adapters",
            "",
            r#" eat,require,event=100,200,300
 on 31:expect(7,17)
 otherwise 7:expect(31,19)
 emit(eat+require+event,pos,raw)
"#,
            "",
            "2 600,2,119\n",
        ),
    ] {
        let src = format!(
            "{prefix}rule start({params})=\n{body}c=Cursor([31,7,19],0,true,0,[])\nstart(&c{extra})\nprint(c.at,c.out.join(\",\"))\n"
        );
        s.put("shadow.th", &src);
        assert_eq!(
            success(s.run(&["run", "--v1", "shadow.th"])),
            expected.as_bytes(),
            "{name}",
        );
    }
}

#[test]
fn a_cursor_rule_can_discard_loop_elements() {
    let s = Scratch::new();
    let (prefix, _) = GRAMMAR.split_once("rule start()=").unwrap();
    let src = format!(
        r#"{prefix}rule start()=
 for _ in [1,2]:step
 for _,keep in [(0,9),(0,8)]:emit(keep,pos,raw)
c=Cursor([31,7,9],0,true,0,[])
start(&c)
print(c.at,c.out.join(","))
"#
    );
    s.put("discard.th", &src);
    assert_eq!(
        success(s.run(&["run", "--v1", "discard.th"])),
        b"2 9,2,109,8,2,109\n",
    );
}

#[test]
fn adapter_argument_errors_use_the_declared_signature_and_written_location() {
    let s = Scratch::new();
    let (prefix, _) = GRAMMAR.split_once("rule start()=").unwrap();
    let src = format!(
        r#"{prefix}rule start()=
 classify:(Cursor,str)->int={{a,b->b.len}}
 emit(peek("not an integer"),pos,raw)
c=Cursor([31,7,19],0,true,0,[])
start(&c)
"#
    );
    let line = src
        .lines()
        .position(|s| s.contains("not an integer"))
        .unwrap()
        + 1;
    s.put("shadow-type.th", &src);
    let out = s.run(&[
        "check",
        "--v1",
        "--diagnostic-format=json",
        "shadow-type.th",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let json = String::from_utf8(out.stdout).unwrap();
    assert!(
        json.contains(&format!(
            r#""code":"THORN_TYPE","path":"shadow-type.th","span":{{"start":{{"line":{line},"column":7}},"end":{{"line":{line},"column":29}}}}"#
        )),
        "{json}"
    );
    assert!(
        json.contains(r#""message":"argument `k` of `classify` must be int but got str""#),
        "{json}"
    );
}
