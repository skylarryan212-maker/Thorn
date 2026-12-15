//! Replay with: cargo test --locked -p thorn --test nested_snapshot -- --nocapture
mod pair_cases;
use pair_cases::{Family, Pair};
use std::fs;
use thorn::driver::with_scratch;

// Four byte-sized values fit exactly in each output column, in key/index order.
const PROGRAM: &str = "pack(m)=((m[0][0]*256+m[0][1])*256+m[1][0])*256+m[1][1]
for line in stdin.lines:
 slot,value=line.split.map{int(_)}
 row=[1,2]
 live={0:row,1:row}
 saved=live
 live[slot//2][slot%2]=value
 print(pack(live),pack(saved))
";

fn model((slot, value): Pair) -> Pair {
    // Flat bytes, not a map of lists. Only one live cell may change.
    let saved = [1, 2, 1, 2];
    let mut live = saved;
    live[slot as usize] = value as u8;
    (
        u32::from_be_bytes(live).into(),
        u32::from_be_bytes(saved).into(),
    )
}

const SNAPSHOT: Family = Family {
    name: "nested_snapshot",
    program: PROGRAM,
    valid: |(slot, value)| (0..4).contains(&slot) && (3..=255).contains(&value),
    oracle: model,
    smaller: |(i, v)| vec![(0, v), (i, 3), (i / 2, v), (i, 3 + (v - 3) / 2)],
};

fn cases(seed: u64) -> Vec<Pair> {
    // Every cell and replacement, in a different repeatable order per seed.
    let mut rows: Vec<_> = (0..4)
        .flat_map(|i| (3..=255).map(move |v| (i, v)))
        .collect();
    let mut next = pair_cases::numbers(seed);
    for i in 1..rows.len() {
        rows.swap(i, next().rem_euclid(i as i64 + 1) as usize);
    }
    rows
}

#[test]
fn replacing_one_cell_preserves_the_other_key_and_the_saved_map() -> Result<(), String> {
    SNAPSHOT.replay(cases)
}

#[test]
fn shared_writes_reduce_to_one_replacement() {
    with_scratch(|dir| {
        for leak_saved in [false, true] {
            let out = dir.join(if leak_saved { "saved" } else { "sibling" });
            let err = SNAPSHOT
                .check(&[(3, 255), (2, 17)], &out, |rows| {
                    Ok(rows
                        .iter()
                        .map(|&(i, v)| {
                            let (live, saved) = model((i, v));
                            if leak_saved {
                                (live, live)
                            } else {
                                // Also change the same index under the other key.
                                let (sibling, _) = model((i ^ 2, v));
                                (live + sibling - saved, saved)
                            }
                        })
                        .collect())
                })
                .unwrap_err();
            assert!(err.starts_with("wrong result:"), "{err}");
            let read =
                |ext| fs::read_to_string(out.join(format!("nested_snapshot.{ext}"))).unwrap();
            assert_eq!(read("th"), PROGRAM);
            assert_eq!(read("in"), "0 3\n");
            // [3,2,1,2] and [1,2,1,2] in big-endian order.
            assert_eq!(read("out"), "50462978 16908546\n");
        }
        Ok(())
    })
    .unwrap();
}
