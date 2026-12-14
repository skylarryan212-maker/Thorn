//! Transfer must not mean fusion. A future read, even one hidden
//! in a closure, keeps ordinary allocation and copy-on-write behavior.
use thorn::{compile_to_c, diag::Source, Options};

fn moves(source: &str, v1: bool) -> usize {
    compile_to_c(&mut Source::new("maps.th", source), Options { v1 })
        .unwrap()
        .matches("/* transferred map */")
        .count()
}

#[test]
fn ordinary_main_map_results_move_but_keep_each_pass() {
    for v1 in [false, true] {
        for (s, n) in [
            ("a=range(4).map{_+1}\nb=a.map{_*2}\nprint(b)\n", 1),
            (
                "a=range(0).map{_+1}\nb=a.map{_*2}\nc=b.map{_//3}\nprint(c)\n",
                2,
            ),
            (
                "a=range(11).map{_-5}\nb=a.map{_<0?-_:_}\nc=b.map{_%3}\nprint(c)\n",
                2,
            ),
        ] {
            assert_eq!(moves(s, v1), n, "{s}");
        }
    }
}

#[test]
fn retain_alternate_owners_effects_and_other_representations() {
    for v1 in [false, true] {
        for s in [
            "a=range(4).map{_+1}\nb=a.map{_*2}\nprint(b,a)\n",
            "a=range(4).map{_+1}\nb=a.map{_*2}\nf={x->a[x]}\nprint(f(0),b)\n",
            "a=range(4).map{_+1}\nb=a.map{_*a[0]}\nprint(b)\n",
            "a=range(4).map{_+1}\nb=a.map{_*2}\na[0]=3\nprint(b)\n",
            "a=range(4).map{_+1}\nb=a.map{_*2}\nprint(b.sum)\n",
            "a=range(4).map{_+1}\ns=a\nb=a.map{_*2}\nprint(s,b)\n",
            "a=range(4).map{_+1}\nb=a[1:].map{_*2}\nprint(b)\n",
            "a=range(4).map{_+1}\na=a.map{_*2}\nprint(a)\n",
            "a=range(4).filter{_>1}\nb=a.map{_*2}\nprint(b)\n",
            "a=stdin.split.map{int(_)}\nb=a.map{_*2}\nprint(b)\n",
            "a=range(4).map{str(_)}\nb=a.map{_.len}\nprint(b)\n",
            "f(x)=\n print(x)\n x\na=range(4).map{_+1}\nb=a.map{f(_)}\nprint(b)\n",
            "for i in range(2):\n a=range(4).map{_+1}\n b=a.map{_*2}\n print(b)\n",
            "f(n)=\n a=range(n).map{_+1}\n b=a.map{_*2}\n b\nprint(f(4))\n",
        ] {
            assert_eq!(moves(s, v1), 0, "{s}");
        }
    }
    // A generic helper is instantiated only when used. Require the macro
    // to prove this control really exercises an active no-alloc program.
    let source = "no_alloc f(x)=x*x\na=range(4).map{_}\nb=a.map{_*2}\nprint(b,f(3))\n";
    let c = compile_to_c(&mut Source::new("maps.th", source), Options { v1: true }).unwrap();
    assert!(c.starts_with("#define THORN_NO_ALLOC 1\n"));
    assert!(!c.contains("/* transferred map */"));
}
