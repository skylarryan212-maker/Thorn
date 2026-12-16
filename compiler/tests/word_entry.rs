//! Only unobservable split keys and an uninterrupted probe-to-write path.
use thorn::{compile_to_c, diag::Source, Options};

const MARK: &str = "/* borrowed split key */";
const LOOP:&str="text=\"x|x y\"\nm:{str:[int]}={};n=3\nfor k in text.replace(\"|\",\" \").split:\n if k !in m||m[k][-1]!=n:m[k].push(n)\nprint(m)\n";
fn emit(src: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("entry.th", src), Options { v1 })
        .unwrap_or_else(|e| panic!("{src}: {e}"))
}
#[test]
fn borrowed_key_requires_closed_uses_and_pure_guard() {
    for v1 in [false, true] {
        for src in [
            LOOP.to_string(),
            LOOP.replace("||m[k][-1]!=n", ""),
            LOOP.replace("m[k][-1]!=n", "m[k].len<4&&m[k][0]!=n"),
        ] {
            let c = emit(&src, v1);
            assert!(c.contains(MARK), "{src}");
            assert!(!c.contains(" = str_replace("));
        }
        for src in [
            LOOP.replace(" if k", " print(k)\n if k"),
            LOOP.replace(" if k", " k=\"other\"\n if k"),
            LOOP.replace(" if k", " print([1].map{k})\n if k"),
            LOOP.replace("m[k].push(n)", "m[\"fixed\"].push(n)"),
            LOOP.replace("m[k].push(n)", "m[k].push(n+1)"),
            LOOP.replace("||m[k][-1]!=n", "||m[k].pop()!=n"),
            LOOP.replace("!in m||", "!in m&&"),
            LOOP.replace("for k", "copy=m\nfor k")
                .replace("m[k][-1]", "copy[k][-1]"),
            LOOP.replace("m[k].push(n)", "print(n);m[k].push(n)"),
        ] {
            assert!(!emit(&src, v1).contains(MARK), "{src}");
        }
        for src in [
            LOOP.replace("\"|\"", "\"\""),
            LOOP.replace("\" \"", "\"__\""),
            LOOP.replace("\" \"", "text"),
        ] {
            let c = emit(&src, v1);
            assert!(c.contains(MARK) && c.contains(" = str_replace("), "{src}");
        }
    }
}
