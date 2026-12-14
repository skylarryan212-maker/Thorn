//! Disk-only project queries. No C compiler, native hooks, package resolution
//! network, build output or source edits. Plan a rename by rechecking a copy.
use super::{sources, Manifest, Project, MANIFEST};
use crate::project::packages::sha256;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use thorn::check::semantic::{self, Form, Roots};
use thorn::diag::{json_string, ProjectSources, Source, Span};
use thorn::lexer::{self, StrPart, Tok};

const VERSION: u32 = 1;
const MAX_FILES: usize = 256;
const MAX_TESTS: usize = 32;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_FILE: usize = 256 * 1024;
const MAX_EDITS: usize = 64;
const MAX_DIAGNOSTICS: usize = 16;
const DETAIL_LIMIT: usize = 8;
const USAGE: &str = "\
usage: thorn query snapshot | deps | symbols [PREFIX]
       thorn query inspect FILE BYTE
       thorn query refs SNAPSHOT SYMBOL
       thorn query rename SNAPSHOT SYMBOL NEW_NAME
Versioned JSON, disk-only; positions are zero-based UTF-8 bytes.
Only a checked project function can be renamed; previews never write files.
";

type Range = std::ops::Range<usize>;

#[derive(Clone)]
struct Word {
    name: String,
    end: usize,
}

#[derive(Clone)]
struct Input {
    raw: String,
    text: String,
    /// Positions of removed CR bytes, in the normalized text. At one of
    /// these boundaries, an identifier ends before the original CRLF.
    crlf: Vec<usize>,
    words: std::result::Result<BTreeMap<usize, Word>, String>,
}

impl Input {
    fn new(raw: String) -> Self {
        let mut count = 0;
        let crlf = raw
            .match_indices("\r\n")
            .map(|(i, _)| {
                let normalized = i - count;
                count += 1;
                normalized
            })
            .collect();
        let text = raw.replace("\r\n", "\n");
        let words = (|| {
            let tokens = lexer::lex(&text).map_err(|d| d.msg)?;
            let mut words = BTreeMap::new();
            collect_words(&text, tokens, &mut words, 0)?;
            Ok(words)
        })();
        Self {
            raw,
            text,
            crlf,
            words,
        }
    }

    fn raw_offset(&self, pos: usize) -> usize {
        pos + self.crlf.partition_point(|&cr| cr < pos)
    }

    fn token(&self, byte: usize) -> Option<usize> {
        // Map a raw byte back to the compiler token. Positions inside CRLF
        // cannot match an identifier. Use binary search without changing bytes.
        let words = self.words.as_ref().ok()?;
        let removed = self.crlf.partition_point(|&cr| self.raw_offset(cr) < byte);
        let pos = byte.checked_sub(removed)?;
        let (&lo, w) = words.range(..=pos).next_back()?;
        (byte < self.raw_offset(w.end)).then_some(lo)
    }
}

fn collect_words(
    text: &str,
    tokens: Vec<lexer::Token>,
    words: &mut BTreeMap<usize, Word>,
    depth: usize,
) -> Result<(), String> {
    if depth > 64 {
        return Err("snapshot interpolation exceeds 64 levels".into());
    }
    for token in tokens {
        match token.tok {
            Tok::Ident(name) => {
                words.insert(
                    token.span.lo as usize,
                    Word {
                        name,
                        end: token.span.hi as usize,
                    },
                );
            }
            Tok::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr { lo, hi, .. } = p {
                        let inner = lexer::lex_fragment(&text[lo..hi], lo).map_err(|d| d.msg)?;
                        collect_words(text, inner, words, depth + 1)?;
                    }
                }
            }
            _ => (),
        }
    }
    Ok(())
}

/// Same immutable bytes for hash, checker, byte ranges and the overlay.
struct Snapshot {
    project: Project,
    files: BTreeMap<String, Input>,
    owned: BTreeSet<String>,
    tests: Vec<String>,
    hash: String,
}

fn regular(path: &Path) -> Result<String, String> {
    let err = |error| format!("cannot read {}: {error}", path.display());
    let meta = fs::symlink_metadata(path).map_err(err)?;
    if !meta.is_file() || meta.len() > MAX_FILE as u64 {
        return Err(format!(
            "expected a regular file of at most 256 KiB at {}",
            path.display()
        ));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(err)?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() > MAX_FILE {
        return Err("snapshot file grew past its size limit".into());
    }
    String::from_utf8(bytes).map_err(|_| format!("expected UTF-8 in {}", path.display()))
}

fn normalized(s: &str) -> String {
    s.replace("\r\n", "\n")
}

fn field(bytes: &mut Vec<u8>, s: &str) {
    bytes.extend_from_slice(&(s.len() as u64).to_be_bytes());
    bytes.extend_from_slice(s.as_bytes());
}

fn relative(root: &Path, path: &Path) -> Result<String, String> {
    let path = if path.is_absolute() {
        path.strip_prefix(root)
            .map_err(|_| "source is outside the selected project")?
    } else if path.starts_with("<std>") {
        path
    } else if path == Path::new("native/bridge.abi") {
        // The ordinary loader synthesized Thorn wrappers from this ABI.
        // Label them as virtual; these offsets are not original ABI bytes.
        return Ok("<native>/bridge.abi".into());
    } else {
        return Err("source has no stable project path".into());
    };
    Ok(path.to_str().ok_or("path is not UTF-8")?.replace('\\', "/"))
}

impl Snapshot {
    fn load() -> Result<Self, String> {
        let project = Project::here()?;
        let mut bytes = Vec::new();
        field(&mut bytes, "thorn-query-v1");
        field(
            &mut bytes,
            option_env!("THORN_PREVIEW_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")),
        );
        let manifest = regular(&project.root.join(MANIFEST))?;
        if Manifest::parse(&manifest)? != project.manifest {
            return Err("manifest changed while reading the project; retry".into());
        }
        field(&mut bytes, &manifest);
        let lock = match fs::symlink_metadata(project.root.join("thorn.lock")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            _ => Some(regular(&project.root.join("thorn.lock"))?),
        };
        if lock.as_deref().map(normalized) != project.verified_lock {
            return Err("dependency lock changed while reading the project; retry".into());
        }
        field(&mut bytes, lock.as_deref().unwrap_or(""));
        if project.manifest.native {
            let path = project.root.join("native/bridge.abi");
            if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
                field(&mut bytes, &regular(&path)?);
            }
        }
        let tests_dir = project.root.join("tests");
        let tests = match fs::symlink_metadata(&tests_dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            _ => sources(&tests_dir, false)?,
        };
        if project.files.modules.len() + tests.len() > MAX_FILES || tests.len() > MAX_TESTS {
            return Err("query supports at most 256 sources and 32 test entry points".into());
        }

        // Freeze module identities as well as the bytes. Keep read-only
        // dependency/stdlib files in the snapshot and in rename's name audit.
        let mut files = BTreeMap::new();
        let mut owned = BTreeSet::new();
        for (module, file) in &project.files.modules {
            let path = relative(&project.root, &file.path)?;
            let raw = if file.path.is_absolute() {
                regular(&file.path)?
            } else {
                file.text.clone()
            };
            if normalized(&raw) != file.text {
                return Err(format!("{path} changed while reading the project; retry"));
            }
            field(&mut bytes, module);
            field(&mut bytes, &path);
            field(&mut bytes, &raw);
            if bytes.len() > MAX_BYTES {
                return Err("query snapshot exceeds 2 MiB".into());
            }
            // Folder placement doesn't confer ownership. A pinned package
            // can live inside src/ and must remain immutable all the same.
            if file.path.is_absolute() && !module.starts_with("pkg.") {
                owned.insert(path.clone());
            }
            files.insert(path, Input::new(raw));
        }
        let mut entries = Vec::new();
        for test in tests {
            let path = relative(&project.root, &test)?;
            let raw = regular(&test)?;
            field(&mut bytes, &path);
            field(&mut bytes, &raw);
            if bytes.len() > MAX_BYTES {
                return Err("query snapshot exceeds 2 MiB".into());
            }
            entries.push(path.clone());
            files.insert(path, Input::new(raw));
        }
        let hash = sha256::digest(&bytes);
        Ok(Self {
            project,
            files,
            owned,
            tests: entries,
            hash,
        })
    }

    fn editable(&self, p: &Pos) -> bool {
        self.owned.contains(&p.file) || self.tests.contains(&p.file)
    }

    fn at(&self, src: &Source, span: Span, spelling: &str) -> Option<Pos> {
        let file = src.file_of(span.lo);
        let path = relative(&self.project.root, &file.disk_path).ok()?;
        let input = self.files.get(&path)?;
        let lo = span.lo.checked_sub(file.base)? as usize;
        let hi = span.hi.checked_sub(file.base)? as usize;
        // Module rewriting retains the original range. For a value
        // written as alias.name, the final identifier is the edited token.
        let (&at, w) = input.words.as_ref().ok()?.range(lo..hi).next_back()?;
        (w.name == short(spelling) && w.end <= hi).then_some(Pos { file: path, at })
    }

    fn build_index(&self, files: Arc<ProjectSources>) -> Index {
        let mut index = Index::default();
        let mut main = self.project.main();
        if !self.project.library {
            main = self.project.source(
                &files.modules["main"].path,
                files.modules["main"].text.clone(),
            );
        }
        main.project = Some(files.clone());
        let main_roots = if self.project.c_library() {
            Roots::NativeLibrary
        } else if self.project.library {
            Roots::SourceLibrary
        } else {
            Roots::Program
        };
        let tests = self.tests.iter().map(|path| {
            let mut src = self
                .project
                .source(&self.project.root.join(path), self.files[path].text.clone());
            src.project = Some(files.clone());
            (src, Roots::Program)
        });
        for (mut src, roots) in std::iter::once((main, main_roots)).chain(tests) {
            match semantic::analyze(&mut src, roots) {
                Ok(facts) => {
                    index.roots += 1;
                    index.indirect += facts.indirect;
                    let map = |at: Span| {
                        let file = src.file_of(at.lo);
                        let offset = at.lo.checked_sub(file.base)? as usize;
                        let path = relative(&self.project.root, &file.disk_path).ok()?;
                        let w = self.files.get(&path)?.words.as_ref().ok()?.get(&offset)?;
                        self.at(&src, at, &w.name)
                    };
                    for symbol in facts.symbols {
                        let Some(p) = self.at(&src, symbol.at, &symbol.name) else {
                            continue;
                        };
                        let def = index.defs.entry(p).or_insert_with(|| Definition {
                            form: symbol.form,
                            name: symbol.name,
                            types: BTreeSet::new(),
                        });
                        def.types.extend(symbol.types);
                    }
                    for fact in facts.sites {
                        let Some(p) = self.at(&src, fact.at, &fact.word) else {
                            continue;
                        };
                        let definition = fact.definition.and_then(map);
                        let evidence = if fact.definition.is_some() && definition.is_none() {
                            "unmapped"
                        } else {
                            fact.role
                        };
                        index.uses.entry(p).or_default().insert(Hit {
                            definition,
                            evidence,
                            ty: fact.ty,
                        });
                    }
                }
                Err((code, diag)) => {
                    // Reuse normal diagnostic positions but never make the
                    // machine-readable query authoritative after a failed check.
                    if index.problems.len() < MAX_DIAGNOSTICS {
                        let file = src.file_of(diag.span.lo);
                        let path = relative(&self.project.root, &file.disk_path)
                            .unwrap_or_else(|_| "<unmapped>".into());
                        index.add_problem(src.render_check_json_at_path(&diag, code, &path));
                    }
                }
            }
        }
        for (path, input) in &self.files {
            if !path.starts_with('<') && index.problems.len() < MAX_DIAGNOSTICS {
                if let Err(error) = thorn::parser::parse(&input.text, true) {
                    let src = Source::new(path, &input.text);
                    index.add_problem(
                        src.render_check_json(&error, thorn::diag::DiagnosticCode::Parse),
                    );
                }
            }
        }
        index
    }

    fn words<'s>(&'s self, word: &'s str) -> impl Iterator<Item = Pos> + 's {
        self.files.iter().flat_map(move |(file, f)| {
            f.words
                .iter()
                .flatten()
                .filter(move |(_, w)| w.name == word)
                .map(move |(&at, _)| Pos {
                    file: file.clone(),
                    at,
                })
        })
    }

    fn range(&self, p: &Pos) -> Range {
        let f = &self.files[&p.file];
        let end = f.words.as_ref().expect("indexed")[&p.at].end;
        f.raw_offset(p.at)..f.raw_offset(end)
    }

    fn id(&self, p: &Pos) -> String {
        format!("{}@{}", p.file, self.range(p).start)
    }

    fn position(&self, id: &str) -> Option<Pos> {
        let (path, byte) = id.rsplit_once('@')?;
        self.files
            .get(path)?
            .token(byte.parse().ok()?)
            .map(|at| Pos {
                file: path.to_owned(),
                at,
            })
    }

    fn location(&self, p: &Pos) -> String {
        let r = self.range(p);
        let f = &self.files[&p.file];
        let left = &f.raw[..r.start];
        let line = 1 + left.bytes().filter(|&b| b == b'\n').count();
        let col = 1 + left.rsplit('\n').next().unwrap().chars().count();
        format!(
            r#"{{"file":{},"start":{},"end":{},"line":{line},"column":{col}}}"#,
            quote(&p.file),
            r.start,
            r.end
        )
    }
}

fn short(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Pos {
    file: String,
    at: usize,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Hit {
    definition: Option<Pos>,
    evidence: &'static str,
    ty: Option<String>,
}

struct Definition {
    name: String,
    form: Form,
    types: BTreeSet<String>,
}

#[derive(Default)]
struct Index {
    defs: BTreeMap<Pos, Definition>,
    uses: BTreeMap<Pos, BTreeSet<Hit>>,
    problems: Vec<String>,
    roots: usize,
    indirect: usize,
}

impl Index {
    fn add_problem(&mut self, problem: String) {
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    fn mentions(&self, p: &Pos, def: &Pos) -> bool {
        p == def
            || self
                .uses
                .get(p)
                .is_some_and(|hits| hits.iter().any(|h| h.definition.as_ref() == Some(def)))
    }

    fn unambiguous(&self, p: &Pos, def: &Pos) -> bool {
        self.mentions(p, def)
            && (p == def || !self.defs.contains_key(p))
            && self
                .uses
                .get(p)
                .is_none_or(|hits| hits.iter().all(|h| h.definition.as_ref() == Some(def)))
    }

    fn seen(&self, p: &Pos) -> bool {
        self.defs.contains_key(p)
            || self
                .uses
                .get(p)
                .is_some_and(|hits| hits.iter().all(|h| h.evidence != "unmapped"))
    }

    fn unresolved(&self, site: &Pos, definition: &Pos, form: Form) -> bool {
        if !self.seen(site)
            || (self.mentions(site, definition) && !self.unambiguous(site, definition))
        {
            return true;
        }
        // A known non-function token can safely be left alone in a function
        // rename. That doesn't prove its own binding (e.g. a captured local).
        // Never report complete refs for a form with untracked matching sites.
        form != Form::Function
            && self
                .uses
                .get(site)
                .is_some_and(|hits| hits.iter().any(|hit| hit.definition.is_none()))
    }
}

fn quote(s: &str) -> String {
    let mut result = String::new();
    json_string(&mut result, s);
    result
}

fn strings<'a>(values: impl IntoIterator<Item = &'a str>) -> String {
    let items = values.into_iter().map(quote).collect::<Vec<_>>().join(",");
    format!("[{items}]")
}

fn write_array(out: &mut String, values: impl IntoIterator<Item = String>) {
    out.push('[');
    for (i, value) in values.into_iter().enumerate() {
        if i != 0 {
            out.push(',');
        }
        out.push_str(&value);
    }
    out.push(']');
}

const PAGE: usize = 24;

fn problem(snapshot: Option<&Snapshot>, code: &str, message: &str) -> ExitCode {
    let id = snapshot
        .map(|s| quote(&s.hash))
        .unwrap_or_else(|| "null".into());
    println!(
        r#"{{"version":{VERSION},"snapshot":{id},"error":{{"code":{},"message":{}}}}}"#,
        quote(code),
        quote(&message.chars().take(1024).collect::<String>())
    );
    ExitCode::FAILURE
}

impl Snapshot {
    fn header(&self) -> String {
        format!(
            r#"{{"version":{VERSION},"snapshot":{},"scope":"project-disk","project":{{"name":{},"version":{}}}"#,
            quote(&self.hash),
            quote(&self.project.manifest.name),
            quote(&self.project.manifest.version),
        )
    }

    fn symbol(&self, p: &Pos, def: &Definition) -> String {
        format!(
            r#"{{"id":{},"name":{},"kind":{},"at":{},"types":{},"typeCount":{}}}"#,
            quote(&self.id(p)),
            quote(&def.name),
            quote(def.form.as_str()),
            self.location(p),
            strings(def.types.iter().take(DETAIL_LIMIT).map(String::as_str)),
            def.types.len(),
        )
    }

    fn site(&self, p: &Pos, index: &Index, target: Option<&Pos>) -> String {
        let hits = index.uses.get(p);
        let definitions: BTreeSet<&Pos> = hits
            .into_iter()
            .flatten()
            .filter_map(|h| h.definition.as_ref())
            .collect();
        let types: BTreeSet<&str> = hits
            .into_iter()
            .flatten()
            .filter_map(|h| h.ty.as_deref())
            .collect();
        let roles: BTreeSet<&str> = hits.into_iter().flatten().map(|h| h.evidence).collect();
        let exact = definitions.len() == 1
            && hits.is_some_and(|hs| hs.iter().all(|h| h.definition.is_some()));
        let definition_count = definitions.len();
        let mut shown: Vec<_> = definitions.iter().copied().take(DETAIL_LIMIT).collect();
        // A refs result must display the definition being asked about.
        // If it sorts beyond the cap, reserve the final slot for it.
        if let Some(target) = target.filter(|t| definitions.contains(t) && !shown.contains(t)) {
            shown[DETAIL_LIMIT - 1] = target;
        }
        let mut out = format!(
            r#"{{"at":{},"exact":{exact},"roles":{},"definitions":"#,
            self.location(p),
            strings(roles)
        );
        write_array(&mut out, shown.into_iter().map(|d| quote(&self.id(d))));
        write!(
            out,
            r#","definitionCount":{definition_count},"definitionsTruncated":{},"types":{},"typeCount":{}}}"#,
            definition_count > DETAIL_LIMIT,
            strings(types.iter().take(DETAIL_LIMIT).copied()),
            types.len()
        )
        .unwrap();
        out
    }

    fn coverage(&self, out: &mut String, index: &Index) {
        write!(
            out,
            r#","coverage":{{"checkedRoots":{},"roots":{},"uninstantiated":{},"observedIndirectCalls":{},"editorOverlays":false}},"problems":"#,
            index.roots, self.tests.len() + 1,
            index.defs.values().filter(|d| d.form == Form::Function && d.types.is_empty()).count(),
            index.indirect
        ).unwrap();
        write_array(out, index.problems.iter().cloned());
    }

    fn dependencies(&self, out: &mut String) {
        let lock = self.project.verified_lock.as_deref().unwrap_or("");
        let direct: BTreeSet<&str> = lock
            .lines()
            .filter_map(|l| l.strip_prefix("direct "))
            .collect();
        let count = lock.lines().filter(|s| s.starts_with("package ")).count();
        write!(
            out,
            r#","total":{count},"truncated":{},"items":"#,
            count > PAGE
        )
        .unwrap();
        write_array(
            out,
            lock.lines()
                .filter_map(|line| {
                    let parts = line.split_whitespace().collect::<Vec<_>>();
                    let ["package", name, version, path, pin] = parts[..] else {
                        return None;
                    };
                    Some(format!(
                        r#"{{"name":{},"version":{},"path":{},"pin":{},"direct":{}}}"#,
                        quote(name),
                        quote(version),
                        quote(path),
                        quote(pin),
                        direct.contains(name),
                    ))
                })
                .take(PAGE),
        );
    }

    fn check_rename(&self, index: &Index, def: &Pos, new: &str) -> Result<Vec<Pos>, String> {
        let symbol = &index.defs[def];
        if symbol.form != Form::Function
            || !self.owned.contains(&def.file)
            || self.project.library
            || self.project.manifest.native
        {
            return Err("rename supports only application-owned functions, not libraries, dependencies, native projects, types or locals".into());
        }
        if !index.problems.is_empty()
            || index.roots != self.tests.len() + 1
            || self.files.values().any(|f| f.words.is_err())
        {
            return Err("the snapshot has parse or type errors; fix them before renaming".into());
        }
        let old = short(&symbol.name);
        if !semantic::rename_word(new) || new == old || old.starts_with('_') != new.starts_with('_')
        {
            return Err("choose a new non-reserved function name with the same visibility".into());
        }
        if symbol.types.is_empty() {
            return Err("the function has no checked specialization".into());
        }
        if let Some(p) = self.words(new).next() {
            return Err(format!(
                "the proposed name already occurs at {}; choose an unused name",
                self.id(&p)
            ));
        }
        let mut edits = Vec::new();
        for p in self.words(old) {
            if !index.seen(&p) {
                return Err(format!(
                    "binding not checked at {}; no complete rename can be promised",
                    self.id(&p)
                ));
            }
            if index.mentions(&p, def) {
                if !index.unambiguous(&p, def) {
                    return Err(format!(
                        "ambiguous binding at {}; no edits returned",
                        self.id(&p)
                    ));
                }
                if !self.editable(&p) {
                    return Err(format!("{} is read-only; no edits returned", p.file));
                }
                if edits.len() >= MAX_EDITS {
                    return Err("rename exceeds the 64-edit limit; no partial plan returned".into());
                }
                edits.push(p);
            }
        }
        self.validate(index, def, new, &edits)?;
        // A concurrent save in the editor is not consent to edit a newer
        // snapshot. The caller must also check expected bytes before applying.
        if Self::load().map(|s| s.hash).ok().as_deref() != Some(&self.hash) {
            return Err("snapshot changed during validation; no edits returned".into());
        }
        Ok(edits)
    }

    fn validate(&self, before: &Index, def: &Pos, new: &str, edits: &[Pos]) -> Result<(), String> {
        let mut overlay = Self {
            project: self.project.clone(),
            files: self.files.clone(),
            owned: self.owned.clone(),
            tests: self.tests.clone(),
            hash: self.hash.clone(),
        };
        let old = short(&before.defs[def].name);
        let mut offsets = BTreeMap::<&str, Vec<usize>>::new();
        for p in edits {
            offsets.entry(&p.file).or_default().push(p.at);
        }
        // Ranges are in ascending order. Apply descending raw byte offsets,
        // then verify binding positions in the newly normalized source text.
        let moved = |p: &Pos| {
            let n = offsets
                .get(p.file.as_str())
                .map_or(0, |sites| sites.partition_point(|&x| x < p.at));
            let at = p.at - n * old.len() + n * new.len();
            Pos {
                at,
                file: p.file.clone(),
            }
        };
        for p in edits.iter().rev() {
            let file = overlay.files.get_mut(&p.file).unwrap();
            file.raw.replace_range(self.range(p), new);
        }
        for path in offsets.keys() {
            let file = overlay.files.get_mut(*path).unwrap();
            *file = Input::new(std::mem::take(&mut file.raw));
        }
        for m in Arc::make_mut(&mut overlay.project.files)
            .modules
            .values_mut()
        {
            let path = relative(&self.project.root, &m.path)?;
            if offsets.contains_key(path.as_str()) {
                m.text = overlay.files[&path].text.clone();
            }
        }
        let after = overlay.build_index(overlay.project.files.clone());
        if !after.problems.is_empty() || before.roots != after.roots {
            return Err(
                "the in-memory result did not pass the same application and test checks".into(),
            );
        }
        let target = moved(def);
        let candidate = after
            .defs
            .get(&target)
            .ok_or("renamed declaration not resolved")?;
        if short(&candidate.name) != new
            || candidate.form != Form::Function
            || !edits.iter().all(|p| after.unambiguous(&moved(p), &target))
        {
            return Err(
                "the edited references did not keep their binding; no edits returned".into(),
            );
        }
        let before_bindings: BTreeSet<_> = before
            .uses
            .iter()
            .flat_map(|(at, sites)| {
                sites
                    .iter()
                    .map(|h| (moved(at), h.definition.as_ref().map(&moved), h.evidence))
            })
            .collect();
        let after_bindings: BTreeSet<_> = after
            .uses
            .iter()
            .flat_map(|(at, sites)| {
                sites
                    .iter()
                    .map(|h| (at.clone(), h.definition.clone(), h.evidence))
            })
            .collect();
        if before_bindings != after_bindings {
            return Err("the in-memory edit changed another binding; no edits returned".into());
        }
        Ok(())
    }
}

pub(crate) fn run(args: &[String]) -> Result<ExitCode, String> {
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    let args = args.as_slice();
    if matches!(args, [] | ["--help" | "-h"]) {
        print!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    }
    if !matches!(
        args,
        ["snapshot" | "deps" | "symbols"]
            | ["symbols", _]
            | ["inspect" | "refs", _, _]
            | ["rename", _, _, _]
    ) {
        return Err(USAGE.into());
    }
    let s = match Snapshot::load() {
        Ok(value) => value,
        Err(why) => return Ok(problem(None, "QUERY_READ", &why)),
    };
    if matches!(args, ["refs" | "rename", hash, ..] if *hash != s.hash) {
        return Ok(problem(
            Some(&s),
            "QUERY_STALE",
            "snapshot changed; request fresh bindings",
        ));
    }
    let mut out = s.header();
    if args == ["deps"] {
        s.dependencies(&mut out);
    } else {
        let i = s.build_index(s.project.files.clone());
        s.coverage(&mut out, &i);
        match args {
            ["snapshot"] => (),
            ["symbols", prefix @ ..] => {
                let prefix = prefix.first().copied().unwrap_or("");
                let matches = || {
                    i.defs.iter().filter(|(_, d)| {
                        d.name.starts_with(prefix) || short(&d.name).starts_with(prefix)
                    })
                };
                let n = matches().count();
                write!(out, r#","total":{n},"truncated":{},"items":"#, n > PAGE).unwrap();
                write_array(&mut out, matches().take(PAGE).map(|(p, d)| s.symbol(p, d)));
            }
            ["inspect", path, byte] => {
                if let Some(p) = s.position(&format!("{path}@{byte}")) {
                    if let Some(d) = i.defs.get(&p) {
                        write!(out, r#","symbol":{}"#, s.symbol(&p, d)).unwrap();
                    } else {
                        write!(out, r#","site":{}"#, s.site(&p, &i, None)).unwrap();
                    }
                } else {
                    out.push_str(r#","site":null"#);
                }
            }
            ["refs" | "rename", _, id, tail @ ..] => {
                let Some(p) = s
                    .position(id)
                    .filter(|p| i.defs.contains_key(p) && s.id(p) == *id)
                else {
                    return Ok(problem(
                        Some(&s),
                        "QUERY_SYMBOL",
                        "expected a symbol ID from this snapshot",
                    ));
                };
                let symbol = &i.defs[&p];
                write!(out, r#","symbol":{}"#, s.symbol(&p, symbol)).unwrap();
                if let [new] = tail {
                    let edits = match s.check_rename(&i, &p, new) {
                        Ok(edits) => edits,
                        Err(why) => return Ok(problem(Some(&s), "QUERY_RENAME", &why)),
                    };
                    out.push_str(r#","validated":true,"edits":"#);
                    write_array(
                        &mut out,
                        edits.iter().map(|x| {
                            format!(
                                r#"{{"at":{},"old":{},"new":{}}}"#,
                                s.location(x),
                                quote(short(&symbol.name)),
                                quote(new),
                            )
                        }),
                    );
                } else {
                    let matches = || i.uses.keys().filter(|x| i.mentions(x, &p));
                    let total = matches().count();
                    let unresolved = s
                        .words(short(&symbol.name))
                        .filter(|x| i.unresolved(x, &p, symbol.form))
                        .count();
                    let complete =
                        unresolved == 0 && i.problems.is_empty() && !symbol.types.is_empty();
                    write!(
                        out,
                        r#","complete":{complete},"unresolved":{unresolved},"total":{total},"truncated":{},"items":"#,
                        total > PAGE,
                    ).unwrap();
                    write_array(
                        &mut out,
                        matches().take(PAGE).map(|x| s.site(x, &i, Some(&p))),
                    );
                }
            }
            _ => unreachable!(),
        }
    }
    println!("{out}}}");
    Ok(ExitCode::SUCCESS)
}
