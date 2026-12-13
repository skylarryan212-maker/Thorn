//! Replay with: cargo test --locked -p thorn --test signed_divmod -- --nocapture
mod pair_cases;
use pair_cases::{Family, Pair};
use std::fs;
use thorn::driver::with_scratch;

const PROGRAM: &str = "for line in stdin.lines:\n a,b=line.split.map{int(_)}\n print(a//b,a%b)\n";

const DIVMOD: Family = Family {
    name: "signed_divmod",
    program: PROGRAM,
    valid,
    oracle,
    smaller: |(x, y)| {
        vec![
            (0, y),
            (x.signum(), y),
            (x, y.signum()),
            (x, 2 * y.signum()),
            (x / 2, y),
            (x, y / 2),
        ]
    },
};

fn valid((x, y): Pair) -> bool {
    y != 0 && (x, y) != (i64::MIN, -1)
}

// For negative y reflect both operands. Euclidean division by a positive
// divisor floors; reflecting the remainder restores the original equation.
// Widen before negation so even a minimum signed operand is ordinary data.
fn oracle(pair: Pair) -> Pair {
    assert!(valid(pair));
    let (x, y) = pair;
    let sign = y.signum() as i128;
    let (n, d) = (i128::from(x) * sign, i128::from(y) * sign);
    (n.div_euclid(d) as i64, (n.rem_euclid(d) * sign) as i64)
}

fn cases(seed: u64) -> Vec<Pair> {
    let mut next = pair_cases::numbers(seed);
    let mut rows = Vec::new();
    for x in [i64::MIN, -17, -1, 0, 1, 17, i64::MAX] {
        for y in [i64::MIN, -5, -1, 1, 5, i64::MAX] {
            if valid((x, y)) {
                rows.push((x, y));
            }
        }
    }
    for _ in 0..64 {
        let (x, y) = (next(), next());
        for pair in [(x, y), (x, y % 257)] {
            if valid(pair) {
                rows.push(pair);
            }
        }
    }
    rows
}

#[test]
fn signed_floor_division_and_remainder() -> Result<(), String> {
    DIVMOD.replay(cases)
}

#[test]
fn truncation_control_reduces_to_one_golden_row() {
    // Inject truncation instead of flooring only in this mock response.
    with_scratch(|dir| {
        let out = dir.join("control");
        let rows = [(6, 2), (-37, 5), (18, 4)];
        let message = DIVMOD
            .check(&rows, &out, |r| {
                Ok(r.iter().map(|&(x, y)| (x / y, x % y)).collect())
            })
            .unwrap_err();
        assert!(message.starts_with("wrong result:"), "{message}");
        assert_eq!(
            fs::read_to_string(out.join("signed_divmod.th")).unwrap(),
            PROGRAM
        );
        assert_eq!(
            fs::read_to_string(out.join("signed_divmod.in")).unwrap(),
            "-1 2\n"
        );
        assert_eq!(
            fs::read_to_string(out.join("signed_divmod.out")).unwrap(),
            "-1 1\n"
        );
        println!("synthetic truncation control: 3 -> 1 rows; -1 2 gave 0 -1 instead of -1 1");
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_different_error_is_never_a_smaller_example() {
    with_scratch(|dir| {
        let rows = [(-37, 5), (6, 2)];
        let out = dir.join("control");
        let batch = vec![(-7, -2), (3, 0)];
        // Alone the first row fails in a different column. Keep both rows.
        let err = DIVMOD
            .check(&rows, &out, |r| {
                Ok(if r.len() == 1 {
                    vec![(-8, 4)]
                } else {
                    batch.clone()
                })
            })
            .unwrap_err();
        assert!(err.starts_with("wrong result:"), "{err}");
        assert_eq!(
            fs::read_to_string(out.join("signed_divmod.in")).unwrap(),
            "-37 5\n6 2\n"
        );
        // A missing process during reduction cannot stand in for a bad answer.
        let out = dir.join("missing");
        let err = DIVMOD
            .check(&rows, &out, |r| {
                if r.len() == 1 {
                    pair_cases::run(dir, r)
                } else {
                    Ok(batch.clone())
                }
            })
            .unwrap_err();
        assert!(err.starts_with("infrastructure:"), "{err}");
        assert!(!out.exists());
        Ok(())
    })
    .unwrap();
}
