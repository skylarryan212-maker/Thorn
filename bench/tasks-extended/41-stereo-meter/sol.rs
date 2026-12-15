const TAPS: [i64; 17] = [-1, -2, -3, -4, -5, -6, -7, -8, 153, -8, -7, -6, -5, -4, -3, -2, -1];

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let mut samples = input.split_ascii_whitespace().map(|s| s.parse::<i64>().unwrap());
    let mut left = [0; 17];
    let mut right = [0; 17];
    let mut head = 0;
    loop {
        let (mut n, mut peak_l, mut peak_r, mut clips, mut energy, mut weighted) = (0, 0, 0, 0, 0, 0);
        while n < 1024 {
            let Some(x) = samples.next() else { break };
            left[head] = x;
            right[head] = samples.next().unwrap();
            let (mut l, mut r) = (0, 0);
            let mut p = head;
            for k in TAPS {
                l += left[p] * k;
                r += right[p] * k;
                p = if p == 0 { 16 } else { p - 1 };
            }
            head = (head + 1) % 17;
            let x = (7*l + r).div_euclid(648);
            let y = (7*r + l).div_euclid(648);
            let a = x.clamp(-32768, 32767);
            let b = y.clamp(-32768, 32767);
            n += 1;
            peak_l = peak_l.max(a.abs());
            peak_r = peak_r.max(b.abs());
            clips += i32::from(a != x) + i32::from(b != y);
            energy += a*a + b*b;
            weighted += n*(a + 3*b);
        }
        if n == 0 { break; }
        println!("{n} {peak_l} {peak_r} {clips} {energy} {weighted}");
    }
}
