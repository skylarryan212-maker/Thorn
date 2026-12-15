//! Prove independence from the types and loop dataflow, not from symbol names.
//! The golden tests exercise lane ordering, shared lists, final locals and faults.
use thorn::{compile_to_c, diag::Source, Options};

const CASE: &str = "\
type Cell(t,q)
cells=[Cell(1.0,0.0),Cell(2.0,0.0),Cell(4.0,0.0)]
steps=int(stdin)
for cycle in range(steps):
 for left in range(3):
  for right in range(left+1,3):
   diff=cells[right].t-cells[left].t
   flux=1.0/sqrt(diff*diff)
   cells[left].q+=flux
   cells[right].q-=flux
print(cells)
";

fn generate(code: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("heat.th", code), Options { v1 }).unwrap()
}

#[test]
fn dispatch_covers_both_tail_widths_and_preserves_checked_loops() {
    for v1 in [false, true] {
        for n in 3..=6 {
            let code = CASE.replace("3)", &format!("{n})"));
            let c = generate(&code, v1);
            assert!(c.contains("/* guarded list loop */"));
            assert!(c.contains("/* checked pairwise reduction */"));
            assert!(c.contains("__builtin_cpu_supports(\"avx\")"));
            // The embedded definition plus both scalar calls (guarded and checked).
            assert!(c.matches("rt_fdiv(").count() >= 3);
            assert!(c.contains("__builtin_ia32_sqrtpd256"));
            assert_eq!(c.contains("__builtin_ia32_sqrtpd("), n == 4 || n == 5);
        }
        let sweep = CASE.replace(
            "print(cells)",
            " for k in range(3):cells[k].t+=cells[k].q*0.1\nprint(cells)",
        );
        assert!(generate(&sweep, v1).contains("/* checked pairwise reduction */"));
    }
}

#[test]
fn refuse_dependencies_other_instructions_and_unproven_bounds() {
    for v1 in [false, true] {
        for (old, new) in [
            ("range(steps)", "range(1,steps)"),
            ("range(3)", "range(steps)"),
            ("range(left+1,3)", "range(left+1,4)"),
            ("range(left+1,3)", "range(left,3)"),
            ("range(left+1,3)", "range(left+1,3,2)"),
            ("cells[right].t", "cells[right].q"),
            ("cells[left].q+=", "cells[left].t+="),
            ("cells[right].q-=", "cells[left+1].q-="),
            ("flux=1.0/sqrt(diff*diff)", "flux=1.0/sqrt(diff)"),
            (
                "flux=1.0/sqrt(diff*diff)",
                "flux=1.0/sqrt(diff*diff);later=2.0/diff",
            ),
            (
                "flux=1.0/sqrt(diff*diff)",
                "flux=1.0/sqrt(diff*diff);diff=flux",
            ),
            (
                "flux=1.0/sqrt(diff*diff)",
                "flux=1.0/sqrt(diff*diff);print(diff)",
            ),
            (
                "flux=1.0/sqrt(diff*diff)",
                "flux=1.0/sqrt(diff*diff);cells.push(Cell(1.0,0.0))",
            ),
            ("cells[left].q+=flux", "cells[left].q+=flux+cells[right].q"),
            ("cells[left].q+=flux", "cells[left].q+=flux+float(cycle)"),
            (
                "print(cells)",
                " for k in range(3):cells[k].t+=cells[0].q\nprint(cells)",
            ),
            (
                "print(cells)",
                " for k in range(3):cells[k].t+=1.0/cells[k].q\nprint(cells)",
            ),
            (
                "print(cells)",
                " for k in range(3):cells[k].t+=flux\nprint(cells)",
            ),
        ] {
            let code = CASE.replace(old, new);
            assert_ne!(code, CASE);
            assert!(
                !generate(&code, v1).contains("/* checked pairwise reduction */"),
                "unexpected fast path: {code}"
            );
        }
    }
}
