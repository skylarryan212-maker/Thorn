use thorn::{compile_to_c, diag::Source, Options};
fn check(p: &str, want: bool) {
    for v1 in [false, true] {
        let mut input = Source::new("balance.th", p);
        let c = compile_to_c(&mut input, Options { v1 }).unwrap();
        assert_eq!(
            c.matches("/* signed split balance */").count(),
            usize::from(want),
            "{p}"
        );
        if want {
            assert!(c.contains("= slot_span_"));
            assert!(c.contains("if (!rt_parse_dec_mem(t"));
        }
    }
}

#[test]
fn both_orders_and_both_directions() {
    for (k, i) in [(0, 1), (1, 0)] {
        for op in ["+=", "-="] {
            check(&format!("m={{}}\nfor r in stdin.lines:\n p=r.split(\"|\")\n m[p[{k}]]{op}int(p[{i}])\nprint(m)\n"),true);
        }
    }
}

#[test]
fn keep_generic_paths() {
    for p in [
        "m={}\nfor r in stdin.lines:\n p=r.split(\"::\")\n m[p[0]]+=int(p[1])\nprint(m)\n",
        "m={}\nfor r in stdin.lines:\n p=r.split(\":\")\n m[p[0]]+=int(p[1])\n print(p)\nprint(m)\n",
        "m={}\nfor r in stdin.lines:\n p=r.split(\":\")\n m[p[0]]+=int(p[0])\nprint(m)\n",
        "m={}\nfor r in stdin.lines:\n p=r.split(\":\")\n m[p[0]]+=int(p[2])\nprint(m)\n",
        "m={}\nfor r in stdin.lines:\n p=r.split(\":\")\n if p.len>1:m[p[0]]+=int(p[1])\nprint(m)\n",
        "m={}\nfor r in stdin.lines:\n p=r.split(\":\")\n m[p[0]]+=int(p[1])+m.len\nprint(m)\n",
        "m={}\nfor r in stdin.lines:\n p=r.split(\":\")\n m[p[0]]+=int(p[1])\n p[0]=\"mut\"\nprint(m)\n",
        "m={}\nfor r in stdin.lines:\n p=r.split(\":\")\n m[p[0]]+=int(p[1])\n z=[1].map{_+p.len}\n print(z)\nprint(m)\n",
        "m={}\nfor r in stdin.lines:\n p=r.split(\":\")\n m[p[0]]+=int(p[1])\n for p in [[\"new\"]]:print(p)\nprint(m)\n",
        "m=[{}]\nfor r in stdin.lines:\n p=r.split(\":\")\n m[0][p[0]]+=int(p[1])\nprint(m)\n",
    ] {check(p,false);}
}
