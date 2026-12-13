//! Pair-in/pair-out cases exercised through a real Thorn executable.
//! Each family owns its domain, model and reduction candidates. Only well-formed
//! numeric responses from successful processes can be reduced as wrong answers.
use std::cmp::Ordering;
use std::fs;
use std::path::Path;
use std::process::Command;
use thorn::driver::with_scratch;

const SEEDS: [u64; 3] = [23, 59, 20261213];
pub type Pair = (i64, i64);
type Differences = (Ordering, Ordering);

pub struct Family {
    pub name: &'static str,
    pub program: &'static str,
    pub valid: fn(Pair) -> bool,
    pub oracle: fn(Pair) -> Pair,
    pub smaller: fn(Pair) -> Vec<Pair>,
}

// Same xorshift64 sequence and seed convention as bench/guardfuzz.
pub fn numbers(seed: u64) -> impl FnMut() -> i64 {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as i64
    }
}

fn lines(rows: &[Pair]) -> String {
    rows.iter().map(|(x, y)| format!("{x} {y}\n")).collect()
}

fn infrastructure(e: std::io::Error) -> String {
    format!("infrastructure: {e}")
}

pub fn run(dir: &Path, rows: &[Pair]) -> Result<Vec<Pair>, String> {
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

impl Family {
    fn difference(&self, pair: Pair, got: Pair) -> Differences {
        let expected = (self.oracle)(pair);
        (got.0.cmp(&expected.0), got.1.cmp(&expected.1))
    }

    // Keep the exact failed columns and directions. If the row needs its
    // neighbours to fail, preserve the original batch instead of claiming a
    // misleading single-row reproducer. Never shrink a process or I/O error.
    fn shrink(
        &self,
        rows: &[Pair],
        index: usize,
        fault: Differences,
        probe: &impl Fn(&[Pair]) -> Result<Vec<Pair>, String>,
    ) -> Result<Vec<Pair>, String> {
        let mut pair = rows[index];
        let reproduces = |p| -> Result<bool, String> {
            Ok((self.valid)(p) && self.difference(p, probe(&[p])?[0]) == fault)
        };
        if !reproduces(pair)? {
            return Ok(rows.to_vec());
        }
        let size = |(x, y): Pair| u128::from(x.unsigned_abs()) + u128::from(y.unsigned_abs());
        'reduce: loop {
            for p in (self.smaller)(pair) {
                if size(p) < size(pair) && reproduces(p)? {
                    pair = p;
                    continue 'reduce;
                }
            }
            return Ok(vec![pair]);
        }
    }

    pub fn check(
        &self,
        rows: &[Pair],
        out: &Path,
        probe: impl Fn(&[Pair]) -> Result<Vec<Pair>, String>,
    ) -> Result<(), String> {
        assert!(!rows.is_empty() && rows.iter().copied().all(self.valid));
        let actual = probe(rows)?;
        let Some(index) = rows
            .iter()
            .enumerate()
            .position(|(i, &p)| actual[i] != (self.oracle)(p))
        else {
            return Ok(());
        };
        let fault = self.difference(rows[index], actual[index]);
        let reduced = self.shrink(rows, index, fault, &probe)?;
        let at = if reduced.len() == 1 { 0 } else { index };
        let replay = probe(&reduced)?;
        if self.difference(reduced[at], replay[at]) != fault {
            return Err(format!(
                "nonreproducible result: input {:?}, expected {:?}, got {:?}",
                rows[index],
                (self.oracle)(rows[index]),
                actual[index]
            ));
        }
        let expected: Vec<_> = reduced.iter().copied().map(self.oracle).collect();
        // Never overwrite a checked-in fixture or reuse a stale failure directory.
        fs::create_dir(out).map_err(infrastructure)?;
        let file = out.join(self.name);
        fs::write(file.with_extension("th"), self.program).map_err(infrastructure)?;
        fs::write(file.with_extension("in"), lines(&reduced)).map_err(infrastructure)?;
        fs::write(file.with_extension("out"), lines(&expected)).map_err(infrastructure)?;
        Err(format!(
            "wrong result: status 0, stderr empty; {:?}: expected {:?}, got {:?}; \
             {} -> {} rows; golden fixture: {}",
            reduced[at],
            expected[at],
            replay[at],
            rows.len(),
            reduced.len(),
            out.display()
        ))
    }

    pub fn replay(&self, cases: fn(u64) -> Vec<Pair>) -> Result<(), String> {
        with_scratch(|dir| {
            fs::write(dir.join("pairs.th"), self.program).map_err(infrastructure)?;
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
                let out = std::env::temp_dir().join(format!(
                    "thorn-{}-{}-{seed}",
                    self.name,
                    std::process::id()
                ));
                self.check(&rows, &out, |r| run(dir, r))
                    .map_err(|e| format!("seed {seed}: {e}"))?;
                println!("seed {seed}: {} pairs matched", rows.len());
            }
            Ok(())
        })
    }
}
