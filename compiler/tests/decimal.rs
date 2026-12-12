use thorn::{compile_to_c, diag::Source, Options};

fn check(p: &str, expected: usize) {
    for v1 in [false, true] {
        let mut input = Source::new("decimal.th", p);
        let c = compile_to_c(&mut input, Options { v1 }).unwrap();
        assert_eq!(
            c.matches("/* bounded decimal row */").count(),
            expected,
            "{p}"
        );
        assert_eq!(
            c.matches("static size_t rt_decimal_field(").count(),
            usize::from(expected != 0),
            "{p}"
        );
    }
}

#[test]
fn prints_only_bounded_local_rows() {
    check("for i in range(8):print(\"{i:02d}\")\n", 1);
    check(
        "n=int(stdin)\nprint(\"a{n:3}|{n:020}b{n}\")\nprint(\"{n:0128d}\")\n",
        2,
    );
    check("n=int(stdin)\nprint(\"{n:0129d}\")\n", 0);
    for (n, want) in [(491, 1), (492, 1), (493, 0)] {
        check(
            &format!("n=int(stdin)\nprint(\"{}{{n:02}}\")\n", "x".repeat(n)),
            want,
        );
    }
}

#[test]
fn generic_formatting_stays_generic() {
    for p in [
        "n=int(stdin)\nprint(\"{n:+02d}\")\n",
        "n=int(stdin)\nprint(\"{n:>3}\")\n",
        "n=int(stdin)\nprint(\"{n:,}\")\n",
        "n=int(stdin)\nprint(\"{n:04x}\")\n",
        "n=int(stdin)\nprint(\"{n:04d}|{n:.3f}\")\n",
        "n=int(stdin)\nprint(\"{n}\")\n",
        "n=int(stdin)\nprint(\"{n:04d}\",n)\n",
        "n=int(stdin)\nprint(\"{n:04d}{1//n:03d}\")\n",
        "n=int(stdin)\ns=\"{n:04d}\"\nprint(s)\n",
        "n=int(stdin)\nprint(\"π{n:04d}{stdin}\")\n",
        "f(n)=print(\"{n:04d}\")\nf(1)\n",
    ] {
        check(p, 0);
    }
}
