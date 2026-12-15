use std::collections::HashMap;

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let mut lines = input.lines();
    let mut header = lines.next().unwrap().split_ascii_whitespace();
    let n: usize = header.next().unwrap().parse().unwrap();
    let q: usize = header.next().unwrap().parse().unwrap();
    let mut index: HashMap<&str, Vec<usize>> = HashMap::new();
    let (mut accepted, mut words, mut postings) = (0, 0, 0);
    for id in 1..=n {
        let line = lines.next().unwrap();
        let Some((tag, message)) = line.split_once('|') else { continue };
        if !matches!(tag, "I" | "W" | "E") || message.contains('|') {
            continue;
        }
        accepted += 1;
        for word in message.split([' ', '\t', '\u{3000}']).filter(|s| !s.is_empty()) {
            words += 1;
            let ids = index.entry(word).or_default();
            if ids.last() != Some(&id) {
                ids.push(id);
                postings += 1;
            }
        }
    }
    println!("{accepted} {} {words} {} {postings}", n - accepted, index.len());
    for _ in 0..q {
        let (a, b) = lines.next().unwrap().split_once(' ').unwrap();
        let left = index.get(a).map_or(&[][..], Vec::as_slice);
        let right = index.get(b).map_or(&[][..], Vec::as_slice);
        let (mut i, mut j, mut count, mut total) = (0, 0, 0, 0u64);
        while i < left.len() && j < right.len() {
            match left[i].cmp(&right[j]) {
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => {
                    total += left[i] as u64;
                    count += 1;
                    i += 1;
                    j += 1;
                }
            }
        }
        println!("{count} {total}");
    }
}
