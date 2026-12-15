//! Carry lowering requires a closed typed recurrence, not merely a pair of operators.
use thorn::{compile_to_c, diag::Source, Options};

const SUM: &str = "add(a,b,c,m)=
 r=[]
 for i in range(a.len):
  v=a[i]+b[i]+c
  r.push(v%m)
  c=v//m
 r
print(add([1],[2],0,4))
";
const PRODUCT: &str = "mul(a,f,c,m)=
 for i in range(a.len):
  v=a[i]*f+c
  a[i]=v%m
  c=v//m
 a
print(mul([1],3,0,4))
";

fn check(src: &str, marker: &str, want: bool) {
    for v1 in [false, true] {
        let c = compile_to_c(&mut Source::new("digits.th", src), Options { v1 }).unwrap();
        assert_eq!(c.contains(marker), want, "{src}");
    }
}

#[test]
fn checked_sum() {
    let marker = "/* checked carry prefix */";
    check(SUM, marker, true);
    check(&SUM.replace("b[i]", "(i<b.len?b[i]:0)"), marker, true);
    for s in [
        SUM.replace("a[i]", "a[i+1]"),
        SUM.replace("b[i]", "(i<a.len?b[i]:0)"),
        SUM.replace("b[i]", "(i<b.len?b[i+1]:0)"),
        SUM.replace("r.push", "a.push"),
        SUM.replace("%m", "%2"),
        SUM.replace("v//m", "c//m"),
        SUM.replace("%m", "%i").replace("//m", "//i"),
        SUM.replace("%m", "%c").replace("//m", "//c"),
        SUM.replace("range(a.len)", "range(1,a.len)"),
        SUM.replace("v=a[i]", "print(i)\n  v=a[i]"),
    ] {
        check(&s, marker, false);
    }
}

#[test]
fn checked_product() {
    let marker = "/* checked product prefix */";
    check(PRODUCT, marker, true);
    check(
        &PRODUCT.replace("%m", "%7").replace("//m", "//7"),
        marker,
        true,
    );
    for s in [
        PRODUCT.replace("a[i]=", "a[i+1]="),
        PRODUCT.replace("a[i]*", "a[0]*"),
        PRODUCT.replace("*f", "*c"),
        PRODUCT.replace("*f", "*i"),
        PRODUCT.replace("c=v//m", "c=v//f"),
        PRODUCT.replace("v%m", "f%m"),
        PRODUCT.replace("+c", "+m"),
        PRODUCT.replace("range(a.len)", "range(0,a.len,2)"),
        PRODUCT.replace("v=a[i]", "print(i)\n  v=a[i]"),
    ] {
        check(&s, marker, false);
    }
}
