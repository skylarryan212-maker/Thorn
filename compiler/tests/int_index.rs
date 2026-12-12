//! Insertion order, snapshots, recovery and aliasing keep ordinary maps.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("index.th", src), Options { v1 })
        .unwrap()
        .contains("RtIntIndex v")
}
#[test]
fn integer_accumulators_are_point_only() {
    for v1 in [false, true] {
        for src in [
            "m={}\nm[0]+=4\nm[-1]-=2\nprint(m[0],m[-1],m.len)\n",
            "m={}\nfor i in range(25):m[i%3]+=i\nif 0 in m:print(m[0])\n",
            "m={}\nm[1]+=2\nm={}\nm[3]=12\nprint(1 !in m,m[3])\n",
            "m={}\nx=[4,6]\nm[x[1]]+=2\nprint(m[x[1]])\n",
        ] {
            assert!(selected(src, v1), "{src}");
        }
        for src in [
            "m={}\nm[1]=2\nprint(m.pop(1))\n",
            "m={}\nfor i in range(25):m[i%3]+=i\nif 0 in m:print(m.pop(0))\n",
            "m={}\nx=[4,6]\nm[x[1]]+=2\nprint(m.pop(x[1]))\n",
            "m={1:2}\nm[1]+=1\nprint(m.len)\n",
            "m={}\nm[1]+=2\nprint(m)\n",
            "m={}\nm[1]+=2\nfor k in m.keys:print(k)\n",
            "m={}\nm[1]+=2\nprint(m.items)\n",
            "m={}\nm[1]+=2\nz=m\nm.pop(1)\nprint(z[1])\n",
            "m={}\nm[1]+=2\nprint([1].map{m[_]})\n",
            "m={}\nm[1]+=2\nm[3]+=m.len\nprint(m[3])\n",
            "m={}\nm[1]+=2\nm[3]+=m.pop(1)\nprint(m[3])\n",
            "m={}\nm[1]+=2.1\nprint(m[1])\n",
            "m={}\nm[\"x\"]+=2\nprint(m.len)\n",
            "f(m)=m.len\nm={}\nm[1]+=2\nprint(f(m))\n",
            "f()=\n m={}\n m[1]+=2\n m\nprint(f())\n",
        ] {
            assert!(!selected(src, v1), "{src}");
        }
    }
    assert!(!selected("m={}\nm[1]+=2\nprint(m[7]??0)\n", true));
    assert!(!selected(
        "f(&m)=\n m[2]+=1\n m.len\nm={}\nm[1]+=2\nprint(f(&m))\n",
        true
    ));
}
