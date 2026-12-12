//! Only checker-owned tuple snapshots can end here, after plain local projections.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("unpack.th", src), Options { v1 })
        .unwrap()
        .contains("/* end unpack snapshot */")
}
#[test]
fn tuple_release_requires_hidden_plain_local_unpack() {
    for v1 in [false, true] {
        for src in [
            "a=[1];b=[2]\na,b=b,a\nprint(a,b)\n",
            "a,b,c=[1],[2],[3]\nprint(a,b,c)\n",
            "f(x,y)=(y,x)\na,b=f([2],[3])\nprint(a,b)\n",
            "a={1:3};b={2:5}\na,b=b,a\nprint(a.len,b.len)\n",
        ] {
            assert!(selected(src, v1), "{src}");
        }
        for src in [
            "t=([1],[2])\na=t[0];b=t[1]\na.push(9)\nprint(t,a,b)\n",
            "a=1;b=2\na,b=b,a\nprint(a,b)\n",
            "a,b=[[1],[2]]\nprint(a,b)\n",
        ] {
            assert!(!selected(src, v1), "{src}");
        }
    }
    assert!(!selected(
        "a=[1];b=[2]\nx=[a,b]\nx[0],x[1]=b,a\nprint(x)\n",
        true
    ));
    assert!(!selected(
        "f(&a,b)=\n a,b=b,a\n b\nx=[7]\nprint(f(&x,[9]),x)\n",
        true
    ));
}

#[test]
fn transfer_only_permutations() {
    for v1 in [false, true] {
        let moves = |src: &str| {
            compile_to_c(&mut Source::new("moves.th", src), Options { v1 })
                .unwrap()
                .contains("/* local ownership permutation */")
        };
        for src in [
            "a=[3];b=[4]\na,b=b,a\nprint(a,b)\n",
            "a=[1];b=a;c=[3]\na,b,c=b,c,a\nprint(a,b,c)\n",
            "a={1:7};b={1:5}\na,b=b,a\nprint(a[1],b[1])\n",
            "a=[[1]];b=[[2]];z=a\na,b=b,a\nb[0].push(3)\nprint(a,b,z)\n",
        ] {
            assert!(moves(src), "{src}");
        }
        for src in [
            "a=[3];b=[4]\na,b=b,b\nprint(a,b)\n",
            "a=[3];b=[4];c=[7]\na,b=b,c\nprint(a,b,c)\n",
            "a=[3];b=[4]\na,b=b,a.rev\nprint(a,b)\n",
            "f(a,b)=\n a,b=b,a\n a\nprint(f([3],[4]))\n",
        ] {
            assert!(!moves(src), "{src}");
        }
    }
}
