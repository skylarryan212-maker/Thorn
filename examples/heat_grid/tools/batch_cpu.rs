//! Independent CPU baseline for the synthetic tray pipeline. No crates.
use std::time::Instant;

unsafe extern "C" {
    fn batch_peak_kib() -> i64;
}

fn step(src: &[f32], dst: &mut [f32], side: usize) {
    for y in 1..side - 1 {
        let top = &src[(y - 1) * side..y * side];
        let row = &src[y * side..(y + 1) * side];
        let bottom = &src[(y + 1) * side..(y + 2) * side];
        let target = &mut dst[y * side + 1..(y + 1) * side - 1];
        for (x, value) in target.iter_mut().enumerate() {
            let across = row[x] + row[x + 2];
            let down = top[x + 1] + bottom[x + 1];
            *value = row[x + 1] * 0.5 + (across + down) * 0.125;
        }
    }
}

fn calculate(input: &[Vec<f32>], output: &mut [Vec<f32>], side: usize, steps: usize) {
    let mut scratch = vec![0.0; side * side];
    for (samples, result) in input.iter().zip(output) {
        assert!(samples.len() == side * side && samples.iter().all(|x| (0.0..=1.0).contains(x)));
        let mut a = samples.clone();
        scratch.copy_from_slice(samples);
        for _ in 0..steps {
            step(&a, &mut scratch, side);
            std::mem::swap(&mut a, &mut scratch);
        }
        *result = a;
    }
}

fn run(input: &[Vec<f32>], side: usize, steps: usize, workers: usize) -> Vec<Vec<f32>> {
    let mut out = vec![Vec::new(); input.len()];
    if workers == 0 {
        calculate(input, &mut out, side, steps);
    } else {
        let chunk = input.len().div_ceil(workers);
        std::thread::scope(|scope| {
            for (inbox, outbox) in input.chunks(chunk).zip(out.chunks_mut(chunk)) {
                scope.spawn(move || calculate(inbox, outbox, side, steps));
            }
        });
    }
    out
}

fn main() {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    assert!(matches!(arguments.len(), 5 | 6));
    let params = arguments[..5]
        .iter()
        .map(|a| a.parse::<usize>().unwrap())
        .collect::<Vec<_>>();
    let [side, count, steps, workers, rounds] = params[..] else {
        unreachable!()
    };
    assert!(
        (3..=256).contains(&side) && (1..=512).contains(&count) && side * side * count <= 8388608
    );
    assert!(
        (1..=256).contains(&steps)
            && matches!(workers, 0 | 1 | 2 | 4)
            && (1..=51).contains(&rounds)
    );
    let dump = arguments
        .get(5)
        .is_some_and(|arg| arg == "cells" && side * side * count <= 4096);
    assert!(arguments.len() == 5 || dump);
    for round in 0..rounds {
        let input = (0..count)
            .map(|tray| {
                (0..side * side)
                    .map(|i| {
                        ((i * 18731 + (i / side) * 103 + i / 17 + 73 + tray * 307 + round * 157)
                            % 1024) as f32
                            / 1024.0
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let start = Instant::now();
        let out = run(&input, side, steps, workers);
        let sum = out.iter().flatten().fold(0.0, |sum, &x| sum + f64::from(x));
        let elapsed = start.elapsed().as_nanos();
        println!("peer {round} {elapsed} {sum:.17}");
        if dump {
            for value in out.iter().flatten() {
                println!("cell {:.17}", f64::from(*value));
            }
        }
    }
    // No pointers or input cross this read-only OS measurement.
    println!("host_peak_kib {}", unsafe { batch_peak_kib() });
}
