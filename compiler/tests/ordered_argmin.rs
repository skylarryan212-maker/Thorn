//! Only independent, pure searches, with ordered checked accumulation.
use thorn::{compile_to_c, diag::Source, Options};

fn check(src: &str, expected: usize) {
    for v1 in [false, true] {
        let c = compile_to_c(&mut Source::new("argmin.th", src), Options { v1 }).unwrap();
        assert_eq!(
            c.matches("/* ordered argmin batches */").count(),
            expected,
            "{src}"
        );
    }
}

#[test]
fn dispatch_and_refusal() {
    check(include_str!("../../tests/run/ordered_argmin.th"), 2);
    check(include_str!("../../tests/panic/ordered_argmin.th"), 1);
    let code = r#"xs=[0.0]*20
cs=[1.0]*10
totals=[0.0]*10
k=cs.len
for i in range(xs.len):
 x=xs[i]
 b=0;d=(x-cs[0])*(x-cs[0])
 for j in range(1,k):
  q=(x-cs[j])*(x-cs[j])
  if q<d:b=j;d=q
 totals[b]+=x
"#;
    check(code, 1);
    for (from, to) in [
        ("xs[i]", "xs[0]"),
        ("cs[j]", "cs[i]"),
        ("cs[0]", "cs[1]"),
        ("(x-cs[j])*(x-cs[j])", "(x-cs[j])/(x-cs[j])"),
        ("(x-cs[j])*(x-cs[j])", "(x-cs[j])+d"),
        ("q<d", "q<=d"),
        ("b=j", "b=i"),
        ("d=q", "d=x"),
        ("range(1,k)", "range(0,k)"),
        ("range(1,k)", "range(1,k,2)"),
        ("b=0", "b=1"),
        ("totals[b]", "xs[b]"),
        ("totals[b]", "cs[b]"),
        ("totals[b]+=x", "k+=1"),
        ("totals[b]+=x", "x+=d"),
        ("totals[b]+=x", "totals[b]+=xs.pop()"),
        ("totals[b]+=x", "break"),
        ("for j in range(1,k)", "for j in range(1,b)"),
        ("j", "i"),
    ] {
        let other = code.replace(from, to);
        assert_ne!(code, other);
        check(&other, 0);
    }
}
