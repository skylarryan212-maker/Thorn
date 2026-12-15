//! A closed list of input words may borrow spans; exposing a scalar or mixing
//! ordinary strings must retain the normal string and list representations.
use thorn::{compile_to_c, diag::Source, Options};

fn selected(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("words.th", src), Options { v1 })
        .unwrap_or_else(|err| panic!("{src}: {err}"))
        .contains("static inline RtWord rt_input_word(")
}

#[test]
fn rearrangements_preserve_word_provenance() {
    for v1 in [false, true] {
        for src in [
            include_str!("../../tests/run/input_word_lists.th"),
            include_str!("../../tests/run/input_word_rows.th"),
            include_str!("../../tests/panic/input_word_bounds.th"),
            "x=stdin.split\ny=x.rev\nprint(y.join)\n",
            "x=stdin.split\nx.push(x[-1])\nprint(x.join(\"\"))\n",
        ] {
            assert!(selected(src, v1), "{src}");
        }
    }
}

#[test]
fn mixed_or_observed_strings_keep_normal_lists() {
    for v1 in [false, true] {
        for src in [
            "x=\"abc def\".split\nprint(x.join(\"\"))\n",
            "x=stdin.split(\",\")\nprint(x.join(\"\"))\n",
            "x=stdin.split\nx.push(\"added\")\nprint(x.join(\"\"))\n",
            "x=stdin.split\nx[-1]=\"new\"\nprint(x.join(\"\"))\n",
            "x=stdin.split\ny=x[0]\nprint(x.join(\"\"))\n",
            "x=stdin.split\nprint(x.join(\"\"))\nprint(x)\n",
            "x=stdin.split\ny=x==x.rev\nprint(x.join(\"\"))\n",
            "x=stdin.split\nfor i in range(3):n=int(x[i])\nprint(x.join(\"\"))\n",
            "x=stdin.split\nwhile int(x[0]):break\nprint(x.join(\"\"))\n",
            "x=stdin.split\nrows=range(4).map{x[_:int(x[1])]}\nprint(x.join(\"\"))\n",
            "x=stdin.split\ny=x.sort\nprint(y.join(\"\"))\n",
            "x=stdin.split\ny=stdin.split\nprint(x.join(\"\"))\n",
            "x=stdin.split\ns=x.join(\" \")\nprint(x.join(s))\n",
            "x=stdin.split\nfor s in x:print(s)\nprint(x.join(\"\"))\n",
            "f(a)=a[0]\nx=stdin.split\nprint(f(x))\nprint(x.join(\"\"))\n",
        ] {
            assert!(!selected(src, v1), "{src}");
        }
    }
    assert!(!selected(
        "x=stdin.split\nn=int(x[0])??0\nprint(x.join(\"\"))\n",
        true
    ));
}
