//! The Thorn compiler: source text → tokens → AST → typed IR → C → native executable.

pub mod ast;
pub mod check;
mod check_builtins;
pub mod codegen;
pub mod diag;
pub mod driver;
pub mod format;
pub mod lexer;
pub mod modules;
pub mod parser;
pub mod tir;
pub mod types;

use diag::{Diag, DiagnosticCode, Source};

/// Language options chosen on the command line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Enable the Phase 3 prototypes (`--v1`): errors as values, `&` parameters, fixed-width
    /// numbers, wrapping operators and modules. Every v0 program means the same under `--v1`.
    pub v1: bool,
}

/// Parse and type-check without committing to an error presentation. Under `--v1` this loads the
/// modules the program uses into `src`, so render a diagnostic with the same `src`.
pub fn check_source_diagnostic(
    src: &mut Source,
    opts: Options,
) -> Result<tir::TProgram, (DiagnosticCode, Diag)> {
    let ast = modules::load(src, opts.v1)?;
    check::check(&ast, opts).map_err(|d| (DiagnosticCode::Type, d))
}

/// Parse and type-check a program, returning the rendered diagnostic on failure.
pub fn check_source(src: &mut Source, opts: Options) -> Result<tir::TProgram, String> {
    check_source_diagnostic(src, opts).map_err(|(_, d)| src.render(&d))
}

/// Compile a program to a self-contained C translation unit.
pub fn compile_to_c(src: &mut Source, opts: Options) -> Result<String, String> {
    let program = check_source(src, opts)?;
    Ok(codegen::generate(program, src))
}
