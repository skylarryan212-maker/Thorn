//! Delimiter and digit runs must preserve the original scanner's effects.
use thorn::{compile_to_c, diag::Source, Options};

fn emitted(src: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("text.th", src), Options { v1 })
        .unwrap_or_else(|err| panic!("{src}: {err:?}"))
}

const RUN: &str = "/* checked delimiter run */";
const DIGITS: &str = "/* digit run */";
const SCAN: &str = r#"s=1; w=""; n=0; num=""
for c in stdin:
 if s==1:
  if c=="|":s=0
  elif c=="!":break
  else:w+=c;n+=1
  continue
 if n:n-=1;continue
 if num:
  if c.isdigit:num+=c;continue
  print(num);num=""
 if c.isdigit:num=c
print(n,w,num)
"#;

#[test]
fn scan_requires_an_invariant_state_and_only_plain_appends() {
    for v1 in [false, true] {
        let c = emitted(SCAN, v1);
        assert!(c.contains(RUN) && c.contains(DIGITS));
        for (from, to) in [
            ("s==1", "n==1"),
            ("s==1", "s+1==2"),
            ("\"|\"", "\"é\""),
            ("n+=1", "n+=2"),
            ("w+=c;n+=1", "w+=c;print(c)"),
            ("w+=c", "w+=c+c"),
            ("if n:n-=1;continue", "c=\"!\""),
            ("if n:n-=1;continue", "for c in num:print(c)"),
        ] {
            let src = SCAN.replace(from, to);
            assert!(!emitted(&src, v1).contains(RUN), "{src}");
        }
    }
    let change = format!(
        "swap(&x)=\n x=\"a\"\n print(x)\n{}",
        SCAN.replace("if n:n-=1;continue", "swap(&c)")
    );
    assert!(!emitted(&change, true).contains(RUN));
}

#[test]
fn digit_run_requires_stable_prior_guards_and_exact_continue() {
    for v1 in [false, true] {
        for (from, to) in [
            ("num+=c;continue", "num+=c"),
            ("num+=c;continue", "w+=c;continue"),
            ("c.isdigit:num", "w.isdigit:num"),
            ("if n:n-=1;continue", "if n:n-=1"),
            ("if n:n-=1;continue", "if c==\"0\":continue"),
            ("if num:", "if w:"),
        ] {
            let src = SCAN.replace(from, to);
            let c = emitted(&src, v1);
            assert!(c.contains(RUN) && !c.contains(DIGITS), "{src}");
        }
    }
}

#[test]
fn golden_includes_both_forms_and_checked_overflow() {
    for v1 in [false, true] {
        let c = emitted(include_str!("../../tests/run/text_run.th"), v1);
        assert_eq!(c.matches(RUN).count(), 2);
        assert!(c.contains(DIGITS));
        assert!(emitted(include_str!("../../tests/panic/text_run_overflow.th"), v1).contains(RUN));
    }
}
