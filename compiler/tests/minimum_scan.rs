//! Bounded prefix matching is independent of the program's names and sizes.
use thorn::{compile_to_c, diag::Source, Options};

fn check(src: &str, expected: usize) {
    for v1 in [false, true] {
        let c = compile_to_c(&mut Source::new("scan.th", src), Options { v1 }).unwrap();
        assert_eq!(
            c.matches("/* checked minimum prefix */").count(),
            expected,
            "{src}"
        );
    }
}

#[test]
fn ordinary_rows_and_only_proved_taps() {
    check(include_str!("../../tests/run/minimum_scan.th"), 2);
    check(include_str!("../../tests/panic/minimum_scan.th"), 1);
    let code = r#"f(s,t,n)=
 i=1
 x=range(n+1)
 y=[0]*(n+1)
 for j in range(n):y[j+1]=min(min(x[j+1],y[j])+4,x[j]+(s[i]==t[j]?0:5))
 print(y)
f("aa","bb",2)
"#;
    check(code, 1);
    check(&code.replace("s[i]==t[j]?0:5", "65535"), 1);
    for (from, to) in [
        ("x[j+1]", "x[j+2]"),
        ("x[j]+", "y[j]+"),
        ("y[j])+", "y[j+1])+"),
        ("y[j+1]=", "y[j]="),
        ("range(n):", "range(0,n,2):"),
        ("range(n):", "range(1,n):"),
        ("s[i]", "s[j]"),
        ("t[j]", "t[i]"),
        ("t[j]", "t[j+1]"),
        ("?0:5", "?0:n"),
        ("?0:5", "?0:65536"),
        ("+4", "+70000"),
        ("min(min", "max(min"),
        ("s[i]==t[j]", "x[i]==x[j]"),
        (":y[j+1]=", ":i+=1;y[j+1]="),
    ] {
        let other = code.replace(from, to);
        assert_ne!(code, other);
        check(&other, 0);
    }
}
