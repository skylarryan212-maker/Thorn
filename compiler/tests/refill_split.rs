//! Repeated whitespace and byte splits can reuse short, uniquely owned
//! destination lists, not dynamic separators or other destination places.
use thorn::{compile_to_c, diag::Source, Options};
fn emitted(code: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("split_reuse.th", code), Options { v1 }).unwrap()
}
#[test]
fn loop_assignments_only() {
    for v1 in [false, true] {
        for (src, hook) in [
            (
                "for s in stdin.lines:\n p=s.split\n print(p)\n",
                "refill_ws_",
            ),
            (
                "for s in stdin.lines:\n p=s.split(\"|\")\n print(p)\n",
                "refill_byte_",
            ),
        ] {
            assert!(emitted(src, v1).contains(hook), "{src}");
        }
        for src in [
            "xs=stdin.split\nprint(xs)\n",
            "sep=\"|\"\nfor s in stdin.lines:\n p=s.split(sep)\n print(p)\n",
            "for s in stdin.lines:\n p=s.split(\"::\")\n print(p)\n",
            "xs=[[\"old\"]]\nfor s in stdin.lines:xs[0]=s.split\nprint(xs)\n",
        ] {
            assert!(!emitted(src, v1).contains("static void refill_"), "{src}");
        }
    }
}
