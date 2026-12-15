fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let mut fields = input.split_ascii_whitespace().map(|s| s.parse::<usize>().unwrap());
    let n = fields.next().unwrap();
    let m = fields.next().unwrap();
    let mut graph = vec![Vec::new(); n];
    let mut transpose = vec![Vec::new(); n];
    for _ in 0..m {
        let u = fields.next().unwrap();
        let v = fields.next().unwrap();
        graph[u].push(v);
        transpose[v].push(u);
    }

    let mut seen = vec![false; n];
    let mut next = vec![0; n];
    let mut stack = Vec::new();
    let mut order = Vec::with_capacity(n);
    for start in 0..n {
        if seen[start] { continue; }
        seen[start] = true;
        stack.push(start);
        while let Some(&u) = stack.last() {
            if let Some(&v) = graph[u].get(next[u]) {
                next[u] += 1;
                if !seen[v] {
                    seen[v] = true;
                    stack.push(v);
                }
            } else {
                order.push(u);
                stack.pop();
            }
        }
    }

    let mut group = vec![n; n];
    let mut labels = Vec::new();
    let mut cyclic = Vec::new();
    let mut largest = 0;
    for &start in order.iter().rev() {
        if group[start] != n { continue; }
        let c = labels.len();
        let (mut first, mut size) = (start, 0);
        stack.push(start);
        group[start] = c;
        while let Some(u) = stack.pop() {
            first = first.min(u);
            size += 1;
            for &v in &transpose[u] {
                if group[v] == n {
                    group[v] = c;
                    stack.push(v);
                }
            }
        }
        largest = largest.max(size);
        labels.push(first as u64 + 1);
        cyclic.push(size > 1);
    }

    let components = labels.len();
    let mut sources = vec![true; components];
    let mut sinks = vec![true; components];
    let mut crossing = 0;
    for (u, edges) in graph.iter().enumerate() {
        for &v in edges {
            if group[u] != group[v] {
                sinks[group[u]] = false;
                sources[group[v]] = false;
                crossing += 1;
            } else if u == v {
                cyclic[group[u]] = true;
            }
        }
    }
    let count = |bits: &[bool]| bits.iter().filter(|&&x| x).count();
    println!("{components} {largest} {} {} {} {crossing}", count(&cyclic), count(&sources), count(&sinks));
    for (block, entries) in group.chunks(512).enumerate() {
        let (mut sum, mut weighted) = (0, 0);
        for (j, &c) in entries.iter().enumerate() {
            sum += labels[c];
            weighted += (block * 512 + j + 1) as u64 * labels[c];
        }
        println!("{sum} {weighted}");
    }
}
