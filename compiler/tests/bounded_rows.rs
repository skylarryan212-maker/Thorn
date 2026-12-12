use thorn::{compile_to_c, diag::Source, Options};

fn check(p: &str, want: bool) {
    for v1 in [false, true] {
        let mut source = Source::new("row.th", p);
        let c = compile_to_c(&mut source, Options { v1 }).unwrap();
        assert_eq!(
            c.matches("/* bounded integer row */").count(),
            usize::from(want),
            "{p}"
        );
        if want {
            assert!(c.contains("int64_t *restrict dest"));
            assert!(c.contains("vect-cost-model=dynamic"));
            assert!(c.contains("rt_add("));
        }
    }
}

fn body(setup: &str, range: &str, rhs: &str) -> String {
    format!("n=int(stdin)\na=[0]*n;b=[0]*n\nfor i in range(n):a[i]=(i*37)%101\n{setup}\nfor t in range(7):\n for i in {range}:b[i]={rhs}\n a,b=b,a\nprint(a,b)\n")
}
const FORM: &str = "(a[i-1]+2*a[i]+a[i+1])//4";
const LOOP: &str = "range(1,n-1)";

#[test]
fn exact_integer_rows() {
    check(&body("", LOOP, FORM), true);
    check(&body("a[0]=-19", LOOP, "(a[i+1]-a[i-1])//2"), true);
    check(&body("snap=b", LOOP, FORM), true);
}
#[test]
fn no_unproven_arithmetic() {
    for init in [
        "a[0]=n",
        "a[0]+=1",
        "a.push(n)",
        "b[0]=n",
        "b[0]=2147483648",
        "a[0]=9223372036854775807",
    ] {
        check(&body(init, LOOP, FORM), false);
    }
    for expr in [
        "(a[i]+a[i-1])//1",
        "(b[i-1]+a[i])//2",
        "(a[i-1]+a[i])//n",
        "(a[i]+a[i+1])//-2",
        "(a[i]*a[i]*a[i]+a[i-1])//4",
    ] {
        check(&body("", LOOP, expr), false);
    }
    check(&body("", "range(n-2,0,-1)", FORM), false);
    check(&body("", "range(1,n-1,2)", FORM), false);
    check(&body("for a in [[1,2,3]]:print(a)", LOOP, FORM), false);
}
