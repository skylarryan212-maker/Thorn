//! Process-local whole-file lexing reuse. No parsed AST, binding, failure
//! or emitted artifact survives between requests.
use super::{StrPart, Tok, Token};
use crate::diag::Result;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const MAX_FILES: usize = 64;
const MAX_FILE_BYTES: usize = 128 * 1024;
const MAX_STORAGE: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default)]
pub struct SyntaxStats {
    pub hits: u64,
    pub misses: u64,
    pub bytes: usize,
}

#[derive(Clone, Default)]
pub struct SyntaxCache(Arc<Mutex<Inner>>);

#[derive(Default)]
struct Inner {
    entries: VecDeque<Entry>,
    stats: SyntaxStats,
}

struct Entry {
    source: String,
    tokens: Arc<Vec<Token>>,
    bytes: usize,
}

impl SyntaxCache {
    pub fn stats(&self) -> SyntaxStats {
        self.0.lock().map(|inner| inner.stats).unwrap_or_default()
    }

    pub(super) fn tokens(&self, source: &str) -> Result<Arc<Vec<Token>>> {
        if let Ok(mut inner) = self.0.lock() {
            // Comparing the complete input, not its time or path, handles
            // edits, rollbacks, virtual imports and same-named packages.
            if let Some(index) = inner
                .entries
                .iter()
                .position(|entry| entry.source == source)
            {
                let entry = inner.entries.remove(index).expect("entry exists");
                let tokens = entry.tokens.clone();
                inner.entries.push_back(entry);
                inner.stats.hits = inner.stats.hits.saturating_add(1);
                return Ok(tokens);
            }
            inner.stats.misses = inner.stats.misses.saturating_add(1);
        }
        let tokens = Arc::new(crate::lexer::lex(source)?);
        if source.len() > MAX_FILE_BYTES {
            return Ok(tokens);
        }
        let bytes = source.len()
            + tokens.capacity() * size_of::<Token>()
            + tokens
                .iter()
                .map(|token| dynamic_bytes(&token.tok))
                .sum::<usize>();
        if bytes <= MAX_STORAGE {
            if let Ok(mut inner) = self.0.lock() {
                while inner.entries.len() >= MAX_FILES || inner.stats.bytes + bytes > MAX_STORAGE {
                    let evicted = inner.entries.pop_front().expect("entry exists");
                    inner.stats.bytes -= evicted.bytes;
                }
                inner.stats.bytes += bytes;
                inner.entries.push_back(Entry {
                    source: source.to_owned(),
                    tokens: tokens.clone(),
                    bytes,
                });
            }
        }
        Ok(tokens)
    }
}

fn dynamic_bytes(tok: &Tok) -> usize {
    match tok {
        Tok::Ident(s) => s.capacity(),
        Tok::Str(parts) => {
            parts.capacity() * size_of::<StrPart>()
                + parts
                    .iter()
                    .map(|part| match part {
                        StrPart::Lit(s) => s.capacity(),
                        StrPart::Expr { spec, .. } => spec.as_ref().map_or(0, String::capacity),
                    })
                    .sum::<usize>()
        }
        _ => 0,
    }
}
