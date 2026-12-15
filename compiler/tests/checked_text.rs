//! Checked text fast paths need a closed source and a non-escaping use.
use thorn::{compile_to_c, diag::Source, Options};

fn emitted(src: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("text.th", src), Options { v1 })
        .unwrap_or_else(|err| panic!("{src}: {err:?}"))
}

#[test]
fn only_plain_multifield_text_is_filled_directly() {
    for v1 in [false, true] {
        let src = "join(x,y)=\"<{x}\\0{y}>\"\nprint(join(stdin,\"é\"))\n";
        let c = emitted(src, v1);
        assert!(c.contains("/* exact text interpolation */"));
        assert!(c.contains("str_alloc(rt_len_add(rt_len_add("));
        for field in ["{x}", "{x}{x.len}", "{x}{change(x)}"] {
            let src = format!("change(x)=x+\"!\"\nf(x)=\"{field}\"\nprint(f(stdin))\n");
            assert!(!emitted(&src, v1).contains("/* exact text interpolation */"));
        }
    }
}

#[test]
fn borrow_only_for_immediate_predicates_on_the_exact_accessor() {
    let marker = "/* borrowed text predicate */";
    let build = |body: &str, test: &str| {
        format!("xs=[\"a\",\"b\"]\nys=[\"c\"]\nf(i)={body}\nprint(f(-1){test})\n")
    };
    let accessor = "i<xs.len?xs[i]:\"none\"";
    for v1 in [false, true] {
        for test in [" in \"abc\"", " !in \"a\"", "==\"ab\"", "!=\"a\""] {
            let c = emitted(&build(accessor, test), v1);
            assert_eq!(c.matches(marker).count(), 1);
            assert!(c
                .split_once(marker)
                .unwrap()
                .1
                .lines()
                .next()
                .unwrap()
                .contains("get_"));
        }
        for test in ["", "==stdin", " in \"\"", " in \"é\""] {
            assert!(!emitted(&build(accessor, test), v1).contains(marker));
        }
        for body in [
            "i<=xs.len?xs[i]:\"none\"",
            "i<xs.len?xs[i+1]:\"none\"",
            "i<ys.len?xs[i]:\"none\"",
            "i<xs.len?xs[i]:stdin",
            "\n print(i)\n i<xs.len?xs[i]:\"none\"",
        ] {
            assert!(!emitted(&build(body, "==\"a\""), v1).contains(marker));
        }
    }
}

#[test]
fn ascii_scan_uses_the_existing_immutability_proof() {
    let walk = |body: &str| {
        format!("f(s)=\n i=0;j=-1;r=\"\"\n while i<s.len:\n  {body}\n  i+=1\n r\nprint(f(stdin))\n")
    };
    for v1 in [false, true] {
        let c = emitted(&walk("if s[i]==s[j]:r+=s[i:j]"), v1);
        for part in [
            "rt_ascii_piece(",
            "rt_index(",
            "rt_ch_at(",
            "str_slice(",
            "rt_unicode_slice(",
        ] {
            assert!(
                c.split_once("/* ---- program ---- */")
                    .unwrap()
                    .1
                    .contains(part),
                "missing {part}"
            );
        }
        for body in ["r+=s[i:]", "r+=s[i:j];s=\"new\"", "r+=s[i:i+1]"] {
            assert!(!emitted(&walk(body), v1).contains("rt_ascii_piece("));
        }
    }
    let alias = "f(s,&t)=\n i=0;r=\"\"\n while i<s.len:\n  r+=s[0:i];t=\"new\";i+=1\n r\nx=stdin\nprint(f(x,&x))\n";
    assert!(!emitted(alias, true).contains("rt_ascii_piece("));
}
