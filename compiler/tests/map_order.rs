//! Replay with: cargo test --locked -p thorn --test map_order -- --nocapture
mod pair_cases;
use pair_cases::{Family, Pair};
use std::fs;
use thorn::driver::with_scratch;

// Alternate signs so insertion order differs from sorted key order.
const PROGRAM: &str = "key(i)=i%2==0?-i:i
for line in stdin.lines:
 n,pos=line.split.map{int(_)}
 m={}
 for i in range(n):m[key(i)]=i
 k=key(pos)
 m[k]=-1
 saved=m
 m.pop(k)
 m[k]=pos
 print(m.keys.find(k),saved.keys.find(k))
";

const MAX: i64 = 257;
const ORDER: Family = Family {
    name: "map_order",
    program: PROGRAM,
    valid: |(n, pos)| (1..=MAX).contains(&n) && (0..n).contains(&pos),
    // Updating a key leaves it in place. Removing and reinserting it puts
    // it last in the changed map without changing its saved position.
    oracle: |(n, pos)| (n - 1, pos),
    smaller: |(n, pos)| {
        vec![
            (n, 0),
            (n / 2, pos),
            (pos + 1, pos),
            (pos + 2, pos),
            (n, pos / 2),
        ]
    },
};

fn cases(seed: u64) -> Vec<Pair> {
    let mut rows = Vec::new();
    for n in 1..=8 {
        for pos in 0..n {
            rows.push((n, pos));
        }
    }
    for power in [16, 32, 64, 128, 256] {
        for n in [power - 1, power, power + 1] {
            rows.extend([(n, 0), (n, n / 2), (n, n - 1)]);
        }
    }
    let mut next = pair_cases::numbers(seed);
    for _ in 0..64 {
        let n = 1 + next().rem_euclid(MAX);
        rows.push((n, next().rem_euclid(n)));
    }
    rows
}

#[test]
fn reinserted_key_is_last_and_the_copy_keeps_its_position() -> Result<(), String> {
    ORDER.replay(cases)
}

#[test]
fn wrong_positions_reduce_to_two_keys() {
    with_scratch(|dir| {
        let rows = [(1, 0), (37, 16), (31, 30)];
        // Simulate retaining the old rank, then moving the saved key too.
        for shared in [false, true] {
            let out = dir.join(if shared { "shared" } else { "retained" });
            let err = ORDER
                .check(&rows, &out, |r| {
                    Ok(r.iter()
                        .map(|&(n, pos)| if shared { (n - 1, n - 1) } else { (pos, pos) })
                        .collect())
                })
                .unwrap_err();
            assert!(err.starts_with("wrong result:"), "{err}");
            assert_eq!(
                fs::read_to_string(out.join("map_order.th")).unwrap(),
                PROGRAM
            );
            assert_eq!(
                fs::read_to_string(out.join("map_order.in")).unwrap(),
                "2 0\n"
            );
            assert_eq!(
                fs::read_to_string(out.join("map_order.out")).unwrap(),
                "1 0\n"
            );
        }
        Ok(())
    })
    .unwrap();
}
