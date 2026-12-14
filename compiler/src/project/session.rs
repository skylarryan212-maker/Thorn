//! A small, opt-in local edit loop. Reload sources and pins on every action;
//! retain only exact whole-file tokens. Do not execute anything on check.
use super::{find_root, Project};
use std::io::{self, BufRead, Read, Write};
use std::process::ExitCode;
use thorn::driver::BuildProfile;
use thorn::parser::SyntaxCache;
use thorn::Options;

const HELP: &str = "usage: thorn session [--fresh] [--dev]\n\
    Save edits, then type check, build, test, or quit on its own line.\n\
    --fresh repeats all lexing too, for comparison. --dev selects native dev builds.\n";

pub fn run(args: &[String]) -> Result<(), String> {
    if matches!(args, [flag] if flag == "--help" || flag == "-h") {
        print!("{HELP}");
        return Ok(());
    }
    let mut fresh = false;
    let mut profile = BuildProfile::Release;
    for flag in args {
        match flag.as_str() {
            "--fresh" if !fresh => fresh = true,
            "--dev" if profile == BuildProfile::Release => profile = BuildProfile::Dev,
            _ => return Err(HELP.into()),
        }
    }
    let root = find_root(&std::env::current_dir().map_err(|e| e.to_string())?)?;
    let cache = (!fresh).then(SyntaxCache::default);
    let mut input = io::stdin().lock();
    loop {
        let mut line = String::new();
        let read = (&mut input)
            .take(64)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if read == 0 {
            return Ok(());
        }
        if read == 64 && !line.ends_with('\n') {
            return Err("session expected a command of fewer than 64 bytes".into());
        }
        let cmd = match line.trim() {
            "" => continue,
            "quit" => return Ok(()),
            cmd @ ("check" | "build" | "test") => cmd,
            _ => {
                eprintln!("session: expected check, build, test, or quit");
                continue;
            }
        };
        let project = Project::load(root.clone()).map(|mut project| {
            project.syntax = cache.clone();
            project.profiled(profile)
        });
        let result = match cmd {
            "check" => crate::run_check(&[], Options::default(), Some(project)),
            "build" => project.and_then(|p| p.build()).map(|()| ExitCode::SUCCESS),
            "test" => project
                .and_then(|p| p.test_with_input(false))
                .map(|()| ExitCode::SUCCESS),
            _ => unreachable!(),
        };
        let ok = match result {
            Ok(code) => code == ExitCode::SUCCESS,
            Err(message) => {
                crate::print_error(&message);
                false
            }
        };
        let stats = cache.as_ref().map(SyntaxCache::stats).unwrap_or_default();
        println!(
            r#"thorn-session {{"version":1,"command":"{cmd}","ok":{ok},"lexHits":{},"lexMisses":{},"retainedBytes":{}}}"#,
            stats.hits, stats.misses, stats.bytes,
        );
        io::stdout().flush().map_err(|e| e.to_string())?;
    }
}
