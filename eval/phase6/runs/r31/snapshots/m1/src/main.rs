use std::env;
use std::fs;
use std::io::Write;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match budget::run(&args, |f| fs::read_to_string(f).ok()) {
        Ok(out) => {
            let mut stdout = std::io::stdout();
            let _ = stdout.write_all(out.as_bytes());
            let _ = stdout.flush();
        }
        Err(msg) => {
            eprintln!("error: {msg}");
            process::exit(1);
        }
    }
}
