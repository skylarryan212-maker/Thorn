//! Opt-in code-shape and bailout tests. Native behavior is covered by the v1 golden tests.
use thorn::{compile_to_c, diag::Source, Options};

const MARK: &str = "/* guarded list loop */";
fn emits(code: &str, v1: bool) -> bool {
    let mut s = Source::new("guard.th", code);
    compile_to_c(&mut s, Options { v1 }).unwrap().contains(MARK)
}

#[test]
fn requires_both_opt_ins() {
    let prog = "a=[1,2,3]\nfor i in range(3):a[i]=a[i]+a[i]\nprint(a)\n";
    assert!(!emits(prog, false));
    assert_eq!(
        emits(prog, true),
        cfg!(feature = "experimental-guarded-loops")
    );
}

#[cfg(feature = "experimental-guarded-loops")]
#[test]
fn excludes_effects_and_unproved_subscripts() {
    for p in [
        "a=[1,2,3]\nfor i in range(3):\n i=2\n a[i]=a[i]+a[i]\nprint(a)\n",
        "a=[1,2,3]\nfor i in range(3):\n a[i]=a[i]+a[i]\n a.push(4)\nprint(a)\n",
        "a=[1,2,3]\nfor i in range(3):\n a[i]=a[i]+a[i]\n b=a\nprint(a)\n",
        "a=[1,2,3]\nfor i in range(3):a[i]=a[i]+a[0-i]\nprint(a)\n",
        "a=[1,2,3];b=[3,2,1]\nfor i in range(3):a[i]=a[i]+b[i]\nprint(a)\n",
        "f(x)=x+1\na=[1,2,3]\nfor i in range(3):a[i]=a[i]+f(a[i])\nprint(a)\n",
        "f(&a)=\n for i in range(3):a[i]=a[i]+a[i]\n 0\na=[1,2,3];print(f(&a))\n",
        "a=[1,2,3]\nfor i in range(-1,3):a[i]=a[i]+a[i]\nprint(a)\n",
        "a=[1,2,3]\nfor i in range(0,3,2):a[i]=a[i]+a[i]\nprint(a)\n",
    ] {
        assert!(!emits(p, true), "unexpected fast path: {p}");
    }
}
