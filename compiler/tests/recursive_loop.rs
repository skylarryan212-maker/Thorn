//! The split requires an effect-free local test and return, not just recursion.
use thorn::{compile_to_c, diag::Source, Options};

const SCORE: &str = include_str!("../../tests/run/recursive_loop.th");
fn split(text: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("recursive.th", text), Options { v1 })
        .unwrap()
        .contains("recursive_loop_")
}

#[test]
fn only_small_scalar_recursive_loops() {
    for v1 in [false, true] {
        assert!(split(SCORE, v1));
        for text in [
            SCORE.replace("while w:", "while w>0:"),
            SCORE.replace("s+=score(d,2)", "s+=d"),
            SCORE.replace("s+=score(d,2)", "print(d);s+=score(d,2)"),
            SCORE.replace("s=d", "items=[d];s=items[0]"),
            SCORE.replace("\n s\n", "\n s+1\n"),
            SCORE.replace("s=d", "a=d;b=a;c=b;e=c;s=e"),
        ] {
            assert!(!split(&text, v1), "{text}");
        }
    }
}
