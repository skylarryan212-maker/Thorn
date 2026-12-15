//! Only closed write-and-enqueue loops over private storage may speculate.
use thorn::{compile_to_c, diag::Source, Options};

fn check(src: &str, want: bool) {
    for v1 in [false, true] {
        let c = compile_to_c(&mut Source::new("scatter.th", src), Options { v1 }).unwrap();
        assert_eq!(c.contains("/* checked filtered scatter */"), want, "{src}");
    }
}

#[test]
fn closed_scatter() {
    let code = r#"size=23
d=[-1]*size
p=0
d[p]=1
q=[0]
s="abc"
for x in [1,2,1]:
 if x>=0&&d[x]<0&&s[x]!="b":
  d[x]=d[p]+7
  q.push(x)
"#;
    check(code, true);
    check(&code.replace("!=", "=="), true);
    check(&code.replace("&&s[x]!=\"b\"", ""), true);
    check(include_str!("../../tests/run/guarded_propagation.th"), true);
    check(
        include_str!("../../tests/panic/guarded_propagation.th"),
        true,
    );
    for s in [
        code.replace("abc", "a🚗c").replace("\"b\"", "\"🚗\""),
        code.replace("\"abc\"", "[\"a\",\"b\",\"c\"]"),
        code.replace("s[x]", "s[p]"),
        code.replace("d[x]<", "d[p]<"),
        code.replace("x>=0", "x>0"),
        code.replace("d[x]=", "d[p]="),
        code.replace("d[p]+", "d[x]+"),
        code.replace("d[p]+", "q[p]+"),
        code.replace("+7", "+2147483648"),
        code.replace("q.push(x)", "q.push(p)"),
        code.replace("q.push", "print(x)\n  q.push"),
        code.replace("q=[0]", "q=[0]\nr=q"),
        code.replace("q=[0]", "r=d\nq=[0]"),
        code.replace("[1,2,1]", "[1,2,1,2,1,2,1,2,1]"),
        format!("{code} else:print(x)\n"),
    ] {
        check(&s, false);
    }
}
