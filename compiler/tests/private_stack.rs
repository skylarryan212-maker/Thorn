//! Private dynamic stacks cannot escape the function or share storage.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("stack.th", src), Options { v1 })
        .unwrap()
        .contains("RtIntStack v")
}
#[test]
fn private_stack_proof() {
    for v1 in [false, true] {
        for src in [
            "s=[]\ns.push(1)\nprint(s.pop)\n",
            "s=[]\ns.push(1)\ns.push(s[0])\ns[-2]+=1\ns.pop\nprint(s.len,s[0])\n",
            "s=[]\ns.push(2147483648)\ns=[]\ns.push(1)\nprint(s.pop)\n",
        ] {
            assert!(selected(src, v1), "{src}");
        }
        for src in [
            "s=[]\ns.push(1)\nprint(s[0])\n",
            "s=[1]\ns.push(2)\nprint(s.pop)\n",
            "s=[]\ns.push(1)\nr=s\nprint(s.pop,r)\n",
            "s=[]\ns.push(1)\ns=[0]*3\nprint(s.pop)\n",
            "s=[]\ns.push(1)\ns+=[0]*9\nprint(s.pop)\n",
            "s=[]\ns.push(1)\ns.push(s.pop)\nprint(s.pop)\n",
            "s=[]\ns.push(1)\nprint(s,s.pop)\n",
            "s=[]\ns.push(1)\nfor x in s:print(x)\nprint(s.pop)\n",
            "s=[]\ns.push(1)\nprint([0].map{s[_]})\nprint(s.pop)\n",
            "s=[]\ns.push(2.5)\nprint(s.pop)\n",
            "f(q)=q.len\ns=[]\ns.push(1)\nprint(f(s),s.pop)\n",
            "f()=\n s=[]\n s.push(1)\n s.pop\n s\nprint(f())\n",
        ] {
            assert!(!selected(src, v1), "{src}");
        }
    }
    assert!(!selected(
        "s=[]\ns.push(1)\nprint(s[5]??0)\nprint(s.pop)\n",
        true
    ));
    assert!(!selected(
        "f(&x)=\n x[0]=1\n 0\ns=[]\ns.push(2)\nprint(f(&s))\nprint(s.pop)\n",
        true
    ));
}
