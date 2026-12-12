//! Repeated remainder specialization is only for immutable plain integer parameters.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("moduli.th", src), Options { v1 })
        .unwrap()
        .contains(", inv0, ")
}
#[test]
fn divisor_proof() {
    for v1 in [false, true] {
        let src = "f(m,x)=\n for i in range(10):\n  x=(x+i)%m\n  x=(x*7)%m\n x\nprint(f(17,6))\n";
        assert!(selected(src, v1), "{src}");
        for src in [
            "f(m,x)=\n for i in range(10):\n  x=(x%m+x%m)\n  x//=m\n x\nprint(f(17,6))\n",
            "f(m,x)=\n for i in range(10):x=(x%m+x%m+x//m)\n x\nprint(f(17,6))\n",
            "f(m,x)=\n for i in range(10):x=(x+i)%m\n x\nprint(f(17,6))\n",
            "f(m,x)=(x%m+x%m)\nprint(f(17,6))\n",
            "f(m,x)=\n for i in range(10):\n  x=(x+i)%m\n  m+=1\n  x=(x*7)%m\n x\nprint(f(17,6))\n",
            "f(m,x)=\n for m in range(1,10):x=(x%m+x%m)\n x\nprint(f(17,6))\n",
            "f(m,x)=\n for i in range(10):x=(x%m+x%m)\n x\nprint(f(17.0,6.0))\n",
        ] {
            assert!(!selected(src, v1), "{src}");
        }
    }
    let a = "f(&m,x)=\n for i in range(10):x=(x%m+x%m)\n x\nm=17\nprint(f(&m,6))\n";
    assert!(!selected(a, true));
    let b="inc(&x)=\n x+=1\n 1\nf(m,x)=\n for i in range(10):\n  x=x%m\n  x=(x+inc(&m))%m\n x\nprint(f(17,6))\n";
    assert!(!selected(b, true));
}
