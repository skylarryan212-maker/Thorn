//! Replay with: cargo test --locked -p thorn --test signed_divmod -- --nocapture
//! Like guardfuzz, use a fixed seed, real executable and ordinary standard input.
//! Only successful, well-formed numeric answers can be reduced as wrong answers.
use std::cmp::Ordering;
use std::fs;
use std::path::Path;
use std::process::Command;
use thorn::driver::with_scratch;

const PROGRAM: &str = "for line in stdin.lines:\n a,b=line.split.map{int(_)}\n print(a//b,a%b)\n";
const SEEDS: [u64; 3] = [23, 59, 20261213];
type Pair = (i64, i64);
type Differences = (Ordering, Ordering);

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
    // Same xorshift64 sequence and seed convention as bench/guardfuzz.
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as i64
    };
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

fn lines(rows: &[Pair]) -> String {
    rows.iter().map(|(x, y)| format!("{x} {y}\n")).collect()
}

fn infrastructure(e: std::io::Error) -> String {
    format!("infrastructure: {e}")
}

fn run(dir: &Path, rows: &[Pair]) -> Result<Vec<Pair>, String> {
    let input = dir.join("batch.in");
    fs::write(&input, lines(rows)).map_err(infrastructure)?;
    let output = Command::new(dir.join(format!("pairs{}", std::env::consts::EXE_SUFFIX)))
        .stdin(fs::File::open(input).map_err(infrastructure)?)
        .output()
        .map_err(infrastructure)?;
    if !output.status.success() || !output.stderr.is_empty() {
        return Err(format!(
            "candidate execution failed before comparison: {output:?}"
        ));
    }
    let text = std::str::from_utf8(&output.stdout)
        .map_err(|_| format!("candidate emitted non-UTF-8: {output:?}"))?;
    let pairs: Option<Vec<Pair>> = text
        .lines()
        .map(|line| {
            let (a, b) = line.split_once(' ')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .collect();
    pairs
        .filter(|p| p.len() == rows.len())
        .ok_or_else(|| format!("candidate output expected {} pairs: {output:?}", rows.len()))
}

fn difference(pair: Pair, got: Pair) -> Differences {
    let expected = oracle(pair);
    (got.0.cmp(&expected.0), got.1.cmp(&expected.1))
}

// Keep the exact failed columns and directions. If the row needs its
// neighbours to fail, preserve the original batch instead of claiming a
// misleading single-row reproducer. Never shrink a process or I/O error.
fn shrink(
    rows: &[Pair],
    index: usize,
    fault: Differences,
    probe: &impl Fn(&[Pair]) -> Result<Vec<Pair>, String>,
) -> Result<Vec<Pair>, String> {
    let mut pair = rows[index];
    let reproduces =
        |p| -> Result<bool, String> { Ok(valid(p) && difference(p, probe(&[p])?[0]) == fault) };
    if !reproduces(pair)? {
        return Ok(rows.to_vec());
    }
    loop {
        let (x, y) = pair;
        let mut smaller = None;
        for p in [
            (0, y),
            (x.signum(), y),
            (x, y.signum()),
            (x, 2 * y.signum()),
            (x / 2, y),
            (x, y / 2),
        ] {
            if p.0.unsigned_abs() <= x.unsigned_abs()
                && p.1.unsigned_abs() <= y.unsigned_abs()
                && p != pair
                && reproduces(p)?
            {
                smaller = Some(p);
                break;
            }
        }
        match smaller {
            Some(p) => pair = p,
            None => return Ok(vec![pair]),
        }
    }
}

fn check(
    rows: &[Pair],
    out: &Path,
    probe: impl Fn(&[Pair]) -> Result<Vec<Pair>, String>,
) -> Result<(), String> {
    let actual = probe(rows)?;
    let Some(index) = rows
        .iter()
        .enumerate()
        .position(|(i, &p)| actual[i] != oracle(p))
    else {
        return Ok(());
    };
    let fault = difference(rows[index], actual[index]);
    let reduced = shrink(rows, index, fault, &probe)?;
    let at = if reduced.len() == 1 { 0 } else { index };
    let replay = probe(&reduced)?;
    if difference(reduced[at], replay[at]) != fault {
        return Err(format!(
            "nonreproducible result: input {:?}, expected {:?}, got {:?}",
            rows[index],
            oracle(rows[index]),
            actual[index]
        ));
    }
    let expected: Vec<_> = reduced.iter().copied().map(oracle).collect();
    // Never overwrite a checked-in fixture or reuse a stale failure directory.
    fs::create_dir(out).map_err(infrastructure)?;
    fs::write(out.join("signed_divmod.th"), PROGRAM).map_err(infrastructure)?;
    fs::write(out.join("signed_divmod.in"), lines(&reduced)).map_err(infrastructure)?;
    fs::write(out.join("signed_divmod.out"), lines(&expected)).map_err(infrastructure)?;
    Err(format!(
        "wrong result: status 0, stderr empty; {:?}: expected {:?}, got {:?}; {} -> {} rows; golden fixture: {}",
        reduced[at], expected[at], replay[at], rows.len(), reduced.len(), out.display()
    ))
}

#[test]
fn signed_floor_division_and_remainder() -> Result<(), String> {
    with_scratch(|dir| {
        fs::write(dir.join("pairs.th"), PROGRAM).map_err(infrastructure)?;
        let build = Command::new(env!("CARGO_BIN_EXE_thorn"))
            .current_dir(dir)
            .args(["build", "pairs.th"])
            .output()
            .map_err(infrastructure)?;
        if !build.status.success() {
            return Err(format!("build failed before comparison: {build:?}"));
        }
        for seed in SEEDS {
            let rows = cases(seed);
            let out =
                std::env::temp_dir().join(format!("thorn-divmod-{}-{seed}", std::process::id()));
            check(&rows, &out, |r| run(dir, r)).map_err(|e| format!("seed {seed}: {e}"))?;
            println!("seed {seed}: {} pairs matched", rows.len());
        }
        Ok(())
    })
}

#[test]
fn truncation_control_reduces_to_one_golden_row() {
    // Inject truncation instead of flooring only in this mock response.
    with_scratch(|dir| {
        let out = dir.join("control");
        let rows = [(6, 2), (-37, 5), (18, 4)];
        let message = check(&rows, &out, |r| {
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
    let rows = [(-37, 5), (6, 2)];
    let fault = difference(rows[0], (-7, -2));
    let different = shrink(&rows, 0, fault, &|_| Ok(vec![(-8, 4)])).unwrap();
    assert_eq!(different, rows);
    // A missing process during reduction cannot stand in for a bad answer.
    with_scratch(|empty| {
        let err = shrink(&rows, 0, fault, &|r| run(empty, r)).unwrap_err();
        assert!(err.starts_with("infrastructure:"), "{err}");
        Ok(())
    })
    .unwrap();
}
