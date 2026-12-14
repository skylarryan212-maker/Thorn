//! Replay with: cargo test --locked -p thorn --test unicode_slice -- --nocapture
mod pair_cases;
use pair_cases::{Family, Pair};
use std::fs;
use thorn::driver::with_scratch;

// Six scalars, one through four UTF-8 bytes wide. The final e and accent
// are separate positions. Encode each group of up to three scalars in one
// nonnegative i64: 21 bits each, adding one to reserve zero for empty space.
const TEXT: &str = "Aé雪🙂e\u{301}";
const PROGRAM: &str = r#"s="Aé雪🙂e\u{301}"
for line in stdin.lines:
 lo,hi=line.split.map{int(_)}
 a=0;b=0;n=0
 for c in s[lo:hi]:
  if n<3:a=a*2097152+ord(c)+1
  else:b=b*2097152+ord(c)+1
  n+=1
 print(a,b)
"#;

fn model((lo, hi): Pair) -> Pair {
    // Select scalar positions, not byte offsets. Testing membership against
    // the actual positions handles out-of-range and reversed bounds directly.
    let len = TEXT.chars().count() as i64;
    let end = |i: i64| if i < 0 { len + i } else { i };
    let selected = end(lo)..end(hi);
    let mut chars = (0..)
        .zip(TEXT.chars())
        .filter(|(i, _)| selected.contains(i));
    let mut pack = || {
        chars.by_ref().take(3).fold(0, |word, (_, c)| {
            (word << 21) | (i64::from(u32::from(c)) + 1)
        })
    };
    (pack(), pack())
}

const LIMIT: i64 = 4096;
const SLICE: Family = Family {
    name: "unicode_slice",
    program: PROGRAM,
    valid: |(lo, hi)| (-LIMIT..=LIMIT).contains(&lo) && (-LIMIT..=LIMIT).contains(&hi),
    oracle: model,
    smaller: |(lo, hi)| {
        let mut rows = Vec::new();
        for bound in [0, -1, 1, -6, 6, -7, 7] {
            rows.extend([(bound, hi), (lo, bound)]);
        }
        rows.extend([(lo / 2, hi), (lo, hi / 2)]);
        rows
    },
};

fn cases(seed: u64) -> Vec<Pair> {
    let mut rows = Vec::new();
    for lo in -7..=7 {
        for hi in -7..=7 {
            rows.push((lo, hi));
        }
    }
    let mut next = pair_cases::numbers(seed);
    for _ in 0..16 {
        let near = next().rem_euclid(15) - 7;
        let far = 8 + next().rem_euclid(LIMIT - 7);
        rows.extend([(-far, near), (near, far), (far, near), (near, -far)]);
    }
    rows
}

#[test]
fn signed_bounds_select_the_exact_unicode_scalars() -> Result<(), String> {
    SLICE.replay(cases)
}

#[test]
fn dropped_final_mark_reduces_to_one_scalar() {
    with_scratch(|dir| {
        let out = dir.join("reduced");
        let rows = [(4, 2), (-2, 4096), (0, 6)];
        // Simulate cutting off the last scalar. A whole-string slice would
        // lose it from the other column, so it is not a valid reduction.
        let err = SLICE
            .check(&rows, &out, |r| {
                Ok(r.iter().map(|&(lo, hi)| model((lo, hi.min(5)))).collect())
            })
            .unwrap_err();
        assert!(err.starts_with("wrong result:"), "{err}");
        assert_eq!(
            fs::read_to_string(out.join("unicode_slice.th")).unwrap(),
            PROGRAM
        );
        assert_eq!(
            fs::read_to_string(out.join("unicode_slice.in")).unwrap(),
            "-1 6\n"
        );
        // U+0301 is 769; the encoded scalar is 770.
        assert_eq!(
            fs::read_to_string(out.join("unicode_slice.out")).unwrap(),
            "770 0\n"
        );
        Ok(())
    })
    .unwrap();
}
