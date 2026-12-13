use std::env;
use std::io::Write;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match budget::cli::run(&args) {
        Ok(out) => {
            let _ = std::io::stdout().write_all(out.as_bytes());
        }
        Err(msg) => {
            eprintln!("error: {msg}");
            process::exit(1);
        }
    }
}
