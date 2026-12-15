//! These optimizations require private locals and a proven access pattern.
use thorn::{compile_to_c, diag::Source, Options};

const WORDS: &str = "ids={}
v=[]
t=\"aa bb bb cc\"
for w in t.split:
 if w !in ids:
  ids[w]=v.len
  v.push(w)
for w in t.split:
 print(ids[w])
";
const HEAP: &str = "h=[]
h.heappush(\"x\")
print(h.heappop)
";

fn check(src: &str, marker: &str, want: bool) {
    for v1 in [false, true] {
        let c = compile_to_c(&mut Source::new("locals.th", src), Options { v1 }).unwrap();
        assert_eq!(c.contains(marker), want, "{src}");
    }
}

#[test]
fn closed_index() {
    let marker = "/* closed word registration */";
    check(WORDS, marker, true);
    check(include_str!("../../tests/run/word_ids.th"), marker, true);
    for src in [
        format!("{WORDS}print(ids)\n"),
        format!("{WORDS}ids[\"x\"]=0\n"),
        WORDS.replace("v.len", "v.len+1"),
        WORDS.replace("v.push(w)", "v.push(w)\n  t=\"new\""),
        WORDS.replace("print(ids[w])", "print(ids[w],w)"),
        WORDS.replace("print(ids[w])", "print(ids[w])\n w=\"z\""),
        WORDS.replace("print(ids[w])", "print(ids[w])\n ids={}"),
        WORDS.replace("print(ids[w])", "print(ids[w])\n break"),
        WORDS.replace("for w in t.split:\n print", "for w in \"x\".split:\n print"),
        WORDS.replace("v.push(w)", "v.push(w)\n  print(ids.len)"),
        WORDS.replace("v.push(w)", "v.push(w)\n  print(w)"),
    ] {
        check(&src, marker, false);
    }
}

#[test]
fn private_heap() {
    let marker = "hp_prefix_";
    check(HEAP, marker, true);
    check(include_str!("../../tests/run/prefix_heap.th"), marker, true);
    for src in [
        format!("{HEAP}print(h)\n"),
        format!("{HEAP}h.push(\"a\")\n"),
        HEAP.replace("h=[]", "h=[\"init\"]"),
        HEAP.replace("print(h.heappop)", "snap=h\nprint(snap,h.heappop)"),
    ] {
        check(&src, marker, false);
    }
}

#[test]
fn later_task_call_excludes_both_layouts() {
    use thorn::diag::{ModuleFile, ProjectSources};
    let mut files = ProjectSources::default();
    files.modules.insert(
        "std.tasks".into(),
        ModuleFile {
            path: "<std>/tasks.th".into(),
            text: include_str!("../std/tasks.th").replace("\r\n", "\n"),
        },
    );
    files.bind(include_str!("../std/host.abi"), true).unwrap();
    let mut src = Source::new(
        "main.th",
        format!("use std.tasks\n{WORDS}{HEAP}print(tasks.worker())\n"),
    );
    src.project = Some(std::sync::Arc::new(files));
    let c = compile_to_c(&mut src, Options { v1: true }).unwrap();
    assert!(c.contains("#define THORN_TASKS 1"));
    assert!(!c.contains("/* closed word registration */"));
    assert!(!c.contains("hp_prefix_"));
}
