//! A queue-like local must start from singleton values and never escape.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("queue.th", src), Options { v1 })
        .unwrap()
        .contains("rt_narrow_push(&v")
}
#[test]
fn singleton_queue_proof() {
    for v1 in [false, true] {
        for src in [
            "q=[0]\nq.push(q[0]+3)\nprint(q[-1])\n",
            "q=[1]\ni=0\nwhile i<q.len:\n x=q[i]\n i+=1\n if x<5:q.push(x+1)\nprint(q.len)\n",
            "q=[1]\nq.push(-1)\nq=[q[-1]]\nq.push(2147483648)\nq[-2]+=1\nprint(q[1])\n",
        ] {
            assert!(selected(src, v1), "{src}");
        }
        for src in [
            "q=[]\nq.push(1)\nprint(q[0])\n",
            "q=[1,2]\nq.push(3)\nprint(q[0])\n",
            "q=[1]\nr=q\nq.push(2)\nprint(r[0])\n",
            "q=[1]\nq.push(2)\nq=[0]*3\nprint(q[0])\n",
            "q=[1]\nq+=[0]*9\nq.push(2)\nprint(q[0])\n",
            "q=[1]\nq.push(q.pop)\nprint(q[0])\n",
            "q=[1]\nq.push(2)\nprint(q)\n",
            "q=[1]\nq.push(2)\nfor x in q:print(x)\n",
            "q=[1]\nq.push(2)\nprint([0].map{q[_]})\n",
            "q=[1]\nq.push(2)\nprint(q.pop)\n",
            "q=[1.5]\nq.push(2.5)\nprint(q[1])\n",
        ] {
            assert!(!selected(src, v1), "{src}");
        }
    }
    assert!(!selected("q=[1]\nq.push(2)\nprint(q[5]??0)\n", true));
    assert!(!selected(
        "f(&x)=\n x[0]=1\n 0\nq=[1]\nq.push(2)\nprint(f(&q))\n",
        true
    ));
}
