//! Early release is a lifetime change, not transformation fusion. End only
//! the direct input of a completed, materializing non-terminal consumer.
use thorn::{compile_to_c, diag::Source, Options};

fn moved(source: &str, v1: bool) -> usize {
    compile_to_c(&mut Source::new("lists.th", source), Options { v1 })
        .unwrap()
        .matches("/* eager input consumed */")
        .count()
}

#[test]
fn release_before_the_next_materialization() {
    for v1 in [false, true] {
        for source in [
            "x=range(8).map{_+1}.filter{_>3}.map{_*2}\nprint(x)\n",
            "x=[\"x\",\"ab\"].filter{true}.sort{_.len}.map{_+_}\nprint(x)\n",
            "x=range(7).map{[_]}.map{_}.filter{true}\nprint(x)\n",
        ] {
            assert_eq!(moved(source, v1), 1, "{source}");
        }
        assert_eq!(
            moved(
                "x=range(6).map{[_]}.map{_}.filter{true}.map{_[0]}\nprint(x)\n",
                v1
            ),
            2
        );
    }
}

#[test]
fn leave_repeatable_or_unproved_regions_alone() {
    for v1 in [false, true] {
        for source in [
            "x=range(7).map{_+1}.filter{true}\nprint(x.sum)\n",
            "x=[3,1]\ny=x.map{_+1}\nprint(x,y)\n",
            "x=range(8).map{_}[1:].filter{true}.map{_}\nprint(x)\n",
            "x=range(8).map{_}.rev.filter{true}.map{_}\nprint(x)\n",
            "x=[\"abc\",\"x\"].map{_+_}.filter{true}.min{_.len}\nprint(x)\n",
            "for i in range(3):\n x=range(5).map{_+i}.filter{true}.map{_}\n print(x)\n",
            "f(n)=\n x=range(n).map{_}.map{_}.map{_}\n x\nprint(f(3))\n",
            "if true:\n x=range(5).map{_}.map{_}.map{_}\n print(x)\n",
            "while range(1).map{_}.map{_}.map{_}[0]>0:break\n",
            "xs=[[2]]\nxs[0]=range(2).map{_}.filter{true}.map{_}\nprint(xs)\n",
            "xs=range(7).map{_}.filter{true}.sort{_}[:3]\nprint(xs)\n",
        ] {
            assert_eq!(moved(source, v1), 0, "{source}");
        }
    }
    assert_eq!(
        moved(
            "no_alloc f(x)=x*x\nx=range(4).map{f(_)}.filter{true}.map{_}\nprint(x)\n",
            true
        ),
        0
    );
}
