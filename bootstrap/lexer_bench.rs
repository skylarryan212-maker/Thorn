// Standalone scanner comparison, not part of either compiler.
use std::{env, fs, hint::black_box, io::BufRead, time::Instant};
use thorn::lexer::{lex, Tok::*};

fn main() {
    let inputs: Vec<_> = std::io::stdin()
        .lock()
        .lines()
        .map(|p| fs::read_to_string(p.unwrap()).unwrap())
        .collect();
    if env::args().nth(1).as_deref() == Some("dump") {
        for input in &inputs {
            for x in lex(input).unwrap() {
                let kind = match x.tok {
                    Indent => 1,
                    Dedent => 2,
                    Newline => 3,
                    Eof => 4,
                    Ident(_) | If | Elif | Else | While | For | In | Break | Continue | Return
                    | Match | Type | True | False => 5,
                    Int(_) | Float(_) => 6,
                    Str(_) => 7,
                    _ => 8,
                };
                println!("{kind} {} {}", x.span.lo, x.span.hi);
            }
        }
        return;
    }
    let mut totals = Vec::new();
    for _ in 0..11 {
        let start = Instant::now();
        let mut count = 0;
        for src in &inputs {
            count += black_box(lex(black_box(src)).unwrap()).len();
        }
        totals.push(start.elapsed().as_nanos());
        black_box(count);
    }
    totals.sort();
    println!("{}", totals[5]);
}
