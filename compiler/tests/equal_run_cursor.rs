//! The ASCII inner scan and checked Unicode outer cursor must coexist.
use thorn::{compile_to_c, diag::Source, Options};

#[test]
fn nested_run_dispatch_keeps_both_guards() {
    let src = include_str!("../../tests/run/equal_run_cursor.th");
    for v1 in [false, true] {
        let c = compile_to_c(&mut Source::new("runs.th", src), Options { v1 }).unwrap();
        assert!(c.contains("if (rt_unicode_view(&uview"));
        assert!(c.contains("/* guarded ASCII equal-byte run */"));
        assert!(c.contains("rt_unicode_ch(&uview"));
        let observed = src.replace("j+=1", "j+=1;print(j)");
        let c = compile_to_c(&mut Source::new("runs.th", observed), Options { v1 }).unwrap();
        assert!(!c.contains("/* guarded ASCII equal-byte run */"));
    }
}
