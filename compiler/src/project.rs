//! Projects are source-first. Only library-v1 emits a native ABI.
//! Every executable goes through the ordinary whole-program checker and C backend.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use thorn::diag::{ModuleFile, ProjectSources, Source};
use thorn::driver::{BuildArtifact, BuildProfile, CCompiler};
use thorn::parser::SyntaxCache;
use thorn::Options;

pub mod packages;
pub mod semantic;
pub mod session;

/// Publish only a complete file in its own directory. Reject links rather
/// than accidentally replacing a linked source, manifest or lock.
pub fn replace(path: &Path, text: &str) -> Result<(), String> {
    replace_bytes(path, text.as_bytes())
}

fn destination_permissions(path: &Path) -> Result<Option<fs::Permissions>, String> {
    Ok(match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && !m.permissions().readonly() => Some(m.permissions()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        _ => {
            return Err(format!(
                "{} must be a writable regular file",
                path.display()
            ))
        }
    })
}

fn replace_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let old = destination_permissions(path)?;
    let tmp = path.with_file_name(format!(".thorn-tmp-{}", std::process::id()));
    let mut writer =
        fs::File::create_new(&tmp).map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
    let save = || -> std::io::Result<()> {
        writer.write_all(bytes)?;
        if let Some(mode) = old {
            writer.set_permissions(mode)?;
        }
        writer.sync_all()?;
        drop(writer);
        fs::rename(&tmp, path)
    };
    save().map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("cannot publish {}: {e}", path.display())
    })
}

fn directory(dir: PathBuf) -> Result<PathBuf, String> {
    if let Err(e) = fs::create_dir(&dir) {
        if e.kind() != std::io::ErrorKind::AlreadyExists
            || !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir())
        {
            return Err(format!("cannot create {}: {e}", dir.display()));
        }
    }
    Ok(dir)
}

pub const MANIFEST: &str = "thorn.toml";
// A hyphen cannot occur in a manifest package name, which is also the
// basename of a release executable. Reserve a disjoint directory on Unix
// as well as Windows, where executables have a suffix.
const DEV_DIR: &str = "dev-build";

pub fn find_root(start: &Path) -> Result<PathBuf, String> {
    for dir in start.ancestors() {
        let path = dir.join(MANIFEST);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() => return Ok(dir.to_owned()),
            Ok(_) => return Err(format!("{} must be a regular file", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("cannot access {}: {e}", path.display())),
        }
    }
    Err(format!(
        "no {MANIFEST} here or above; use thorn new NAME or pass a .th file"
    ))
}

fn ident(s: &str) -> bool {
    s.starts_with(|ch: char| ch.is_ascii_lowercase())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

fn plain_name(s: &str) -> bool {
    ident(s)
        && !matches!(
            s,
            "std"
                | "native"
                | "pkg"
                | "if"
                | "elif"
                | "else"
                | "while"
                | "for"
                | "in"
                | "break"
                | "continue"
                | "return"
                | "match"
                | "type"
                | "true"
                | "false"
                | "use"
                | "as"
        )
}

pub fn new(path: &Path, library: bool) -> Result<(), String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .replace('-', "_");
    if !plain_name(&name) {
        return Err("choose a lowercase project name starting with a letter; digits, '-' and '_' are allowed".into());
    }
    fs::create_dir(path)
        .map_err(|e| format!("cannot create new directory {}: {e}", path.display()))?;
    let create = || -> std::io::Result<()> {
        fs::create_dir(path.join("src"))?;
        fs::create_dir(path.join("tests"))?;
        fs::write(
            path.join(MANIFEST),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"v1\"\n"),
        )?;
        fs::write(path.join(".gitignore"), "/target/\n")?;
        if library {
            fs::write(path.join("src/lib.th"), "twice(n:int)=n*2\n")?;
            return fs::write(
                path.join("tests/lib.th"),
                "use lib\nif lib.twice(21)!=42:panic(\"wrong answer\")\n",
            );
        }
        fs::write(
            path.join("src/main.th"),
            "use greeting\nprint(greeting.hello(args[0]??\"world\"))\n",
        )?;
        fs::write(
            path.join("src/greeting.th"),
            "hello(name:str)=\"Hello, {name}!\"\n",
        )?;
        fs::write(path.join("tests/greeting.th"), "use greeting\nif greeting.hello(\"Thorn\")!=\"Hello, Thorn!\":panic(\"unexpected greeting\")\n")
    };
    create().map_err(|e| format!("could not finish creating {}: {e}", path.display()))?;
    println!("created {name}; cd {} and run thorn test", path.display());
    Ok(())
}

// This is deliberately a small, strict TOML subset: no inline tables, multiline
// values or escapes. Never silently interpret misspellings as default settings.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Manifest {
    name: String,
    native: bool,
    c_library: bool,
    version: String,
    deps: BTreeMap<String, String>,
}

fn valid_version(version: &str) -> bool {
    version.split('.').count() == 3
        && version
            .split('.')
            .all(|x| x.parse::<u32>().is_ok_and(|n| n.to_string() == x))
}

impl Manifest {
    fn parse(s: &str) -> Result<Self, String> {
        let mut package = BTreeMap::new();
        let mut deps = BTreeMap::new();
        let mut table = "";
        for (n, raw) in s.lines().enumerate() {
            let line = raw.split('#').next().unwrap().trim();
            if line.is_empty() {
                continue;
            }
            if line == "[package]" && table.is_empty() {
                table = "package";
                continue;
            }
            if line == "[dependencies]" && table == "package" {
                table = "dependencies";
                continue;
            }
            let bad = || {
                format!(
                    "line {}: expected [package], [dependencies] or a supported key = \"value\" entry",
                    n + 1
                )
            };
            let (key, value) = line.split_once('=').ok_or_else(bad)?;
            let key = key.trim();
            let value = value
                .trim()
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or_else(bad)?;
            if value.contains(['"', '\\']) || value.chars().any(char::is_control) {
                return Err(bad());
            }
            if table == "dependencies" && plain_name(key) {
                if deps.insert(key.to_owned(), value.to_owned()).is_some() {
                    return Err(format!("line {}: duplicate dependency {key}", n + 1));
                }
                continue;
            }
            if table != "package" || !matches!(key, "name" | "version" | "edition" | "native") {
                return Err(bad());
            }
            if package.insert(key, value).is_some() {
                return Err(format!("line {}: duplicate key {key}", n + 1));
            }
        }
        let field = |k| {
            package
                .get(k)
                .copied()
                .ok_or_else(|| format!("missing package.{k}"))
        };
        let name = field("name")?;
        if !plain_name(name) {
            return Err("package.name must be a lowercase Thorn identifier".into());
        }
        if field("edition")? != "v1" {
            return Err("set package.edition = \"v1\"".into());
        }
        let version = field("version")?;
        if !valid_version(version) {
            return Err("package.version must be MAJOR.MINOR.PATCH".into());
        }
        Ok(Self {
            name: name.to_owned(),
            version: version.to_owned(),
            deps,
            c_library: package.get("native") == Some(&"library-v1"),
            native: match package.get("native") {
                None => false,
                Some(&"bridge-v1" | &"library-v1") => true,
                _ => return Err("supported native interfaces are bridge-v1 and library-v1".into()),
            },
        })
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

pub fn sources(dir: &Path, recursive: bool) -> Result<Vec<PathBuf>, String> {
    scan_sources(dir, recursive, true)
}

// A nested package owns its files even when placed in src/ or tests/. The
// formatter and loader must agree on that boundary: otherwise formatting a
// parent can invalidate a dependency pin or expose a second module identity.
pub(super) fn scan_sources(
    dir: &Path,
    recursive: bool,
    stop_at_projects: bool,
) -> Result<Vec<PathBuf>, String> {
    let err = |e| format!("cannot list {}: {e}", dir.display());
    if !fs::symlink_metadata(dir).map_err(err)?.is_dir() {
        return Err(format!("{} must be a directory, not a link", dir.display()));
    }
    if stop_at_projects {
        match fs::symlink_metadata(dir.join(MANIFEST)) {
            Ok(m) if m.is_file() => return Ok(vec![]),
            Ok(_) => {
                return Err(format!(
                    "{} must be a regular file",
                    dir.join(MANIFEST).display()
                ))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(err(e)),
        }
    }
    let mut list = vec![];
    for file in fs::read_dir(dir).map_err(err)? {
        let f = file.map_err(err)?;
        let path = f.path();
        let ty = f.file_type().map_err(err)?;
        if ty.is_symlink() {
            return Err(format!(
                "{}: source links are not supported",
                path.display()
            ));
        }
        if ty.is_dir() && recursive {
            list.extend(scan_sources(&path, true, stop_at_projects)?);
        }
        if ty.is_file() && path.extension().is_some_and(|e| e == "th") {
            list.push(path);
        }
    }
    list.sort();
    Ok(list)
}

fn modules(dir: &Path) -> Result<BTreeMap<String, ModuleFile>, String> {
    let mut result = BTreeMap::new();
    for path in sources(dir, true)? {
        let rel = path.strip_prefix(dir).unwrap().with_extension("");
        let mut names = vec![];
        for part in &rel {
            let name = part.to_str().unwrap_or("");
            if name.is_empty()
                || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || name.as_bytes()[0].is_ascii_digit()
            {
                return Err(format!("invalid module path {}", path.display()));
            }
            names.push(name);
        }
        if matches!(names[0], "pkg" | "std" | "native") {
            return Err(format!("reserved project namespace in {}", path.display()));
        }
        result.insert(
            names.join("."),
            ModuleFile {
                text: read(&path)?,
                path,
            },
        );
    }
    Ok(result)
}

#[derive(Clone)]
pub struct Project {
    pub root: PathBuf,
    manifest: Manifest,
    pub library: bool,
    pub files: Arc<ProjectSources>,
    external_bridge: Option<PathBuf>,
    verified_lock: Option<String>,
    syntax: Option<SyntaxCache>,
    profile: BuildProfile,
}

impl Project {
    pub fn load(root: PathBuf) -> Result<Self, String> {
        let manifest = Manifest::parse(&read(&root.join(MANIFEST))?)
            .map_err(|e| format!("{MANIFEST}: {e}"))?;
        Self::prepare(root, manifest, None, None)
    }

    fn prepare(
        root: PathBuf,
        manifest: Manifest,
        workspace: Option<ProjectSources>,
        external_bridge: Option<PathBuf>,
    ) -> Result<Self, String> {
        let locked = workspace.is_some();
        let mut files = workspace.unwrap_or_default();
        files.modules.extend(modules(&root.join("src"))?);
        let library = !files.modules.contains_key("main");
        if library && !files.modules.contains_key("lib") {
            return Err("missing src/main.th or src/lib.th".into());
        }
        if manifest.c_library && !library {
            return Err("library-v1 requires src/lib.th without src/main.th".into());
        }
        if manifest.c_library && (manifest.name.ends_with('_') || manifest.name.contains("__")) {
            return Err("library-v1 package names must not end in _ or contain __".into());
        }
        if library && manifest.native && !manifest.c_library {
            return Err("a source library cannot provide a native bridge".into());
        }
        let verified_lock = if locked {
            None
        } else {
            packages::verify(&root, &manifest, &mut files)?
        };
        insert_std(&mut files);
        files.bind(include_str!("../std/host.abi"), true)?;
        if manifest.native
            && (!manifest.c_library
                || !matches!(fs::symlink_metadata(root.join("native")), Err(e) if e.kind()==std::io::ErrorKind::NotFound))
        {
            for (name, dir) in [
                ("native", true),
                ("native/bridge.abi", false),
                ("native/bridge.c", false),
            ] {
                let meta = fs::symlink_metadata(root.join(name))
                    .map_err(|e| format!("cannot inspect {name}: {e}"))?;
                if (dir && !meta.is_dir()) || (!dir && !meta.is_file()) {
                    return Err(format!("invalid project native path {name}"));
                }
            }
            files.bind(&read(&root.join("native/bridge.abi"))?, false)?;
        }
        Ok(Self {
            root,
            manifest,
            library,
            files: Arc::new(files),
            external_bridge,
            verified_lock,
            syntax: None,
            profile: BuildProfile::Release,
        })
    }

    pub fn here() -> Result<Self, String> {
        Self::load(find_root(
            &std::env::current_dir().map_err(|e| e.to_string())?,
        )?)
    }

    pub fn profiled(mut self, profile: BuildProfile) -> Self {
        self.profile = profile;
        self
    }

    pub fn main(&self) -> Source {
        if self.library {
            return self.source(&self.root.join("<library>"), "use lib\n".to_string());
        }
        let entry = &self.files.modules["main"];
        self.source(&entry.path, entry.text.clone())
    }
    pub fn source(&self, path: &Path, text: String) -> Source {
        let mut src = Source::new(path.display().to_string(), text);
        src.project = Some(self.files.clone());
        if let Some(cache) = &self.syntax {
            src.reuse_syntax(cache);
        }
        src
    }
    fn compile(&self, mut src: Source, cc: &CCompiler) -> Result<BuildArtifact, String> {
        let code = thorn::compile_to_c(&mut src, Options { v1: true })?;
        let uses = |name: &str| src.imports.iter().any(|(_, m)| m == name);
        if uses("native") || uses("std._host") {
            let bridge = self
                .external_bridge
                .clone()
                .unwrap_or_else(|| self.root.join("native/bridge.c"));
            thorn::driver::build_native(
                &code,
                cc,
                &self.files.header(),
                uses("native").then_some(bridge.as_path()),
                host_source(&src).as_deref(),
                self.profile,
            )
        } else {
            self.profile.build(&code, cc)
        }
    }

    /// Keep the builder's home out of distributed diagnostics and debugger
    /// traces. Only change paths on the already loaded in-memory snapshot.
    fn relative_sources(&mut self, prefix: &Path) {
        for file in Arc::make_mut(&mut self.files).modules.values_mut() {
            if let Ok(relative) = file.path.strip_prefix(&self.root) {
                file.path = prefix.join(relative);
            }
        }
    }

    /// Use the same checker, optimizer and C generator as native.
    pub fn build_web(mut self) -> Result<(), String> {
        use thorn::tir::{visit_block, Builtin, Node, TExprKind};
        if self.library || self.manifest.native {
            return Err("--web requires an application without a native bridge".into());
        }
        self.relative_sources(Path::new(""));
        let mut src = self.main();
        let program = thorn::check_source(&mut src, Options { v1: true })?;
        if src
            .imports
            .iter()
            .any(|(_, m)| m == "native" || m == "std._host")
        {
            return Err(
                "--web does not support native or OS services; pass data through stdin".into(),
            );
        }
        for function in &program.fns {
            let mut error = None;
            visit_block(&function.body, &mut |node| {
                if let Node::Expr(e) = node {
                    if matches!(
                        e.kind,
                        TExprKind::Builtin(Builtin::ReadFile | Builtin::WriteFile, _)
                    ) {
                        error = Some(thorn::diag::Diag::new(
                            e.span,
                            "--web has no filesystem; use stdin and print",
                        ));
                    }
                }
            });
            if let Some(d) = error {
                return Err(src.render(&d));
            }
        }
        let bytes = thorn::driver::build_web(&thorn::codegen::generate(program, &src))?;
        let target = directory(self.root.join("target"))?;
        replace(
            &target.join("thorn.mjs"),
            include_str!("../runtime/thorn.mjs"),
        )?;
        replace_bytes(&target.join(format!("{}.wasm", self.manifest.name)), &bytes)
    }

    pub fn c_library(&self) -> bool {
        self.manifest.c_library
    }

    fn build_library(&self) -> Result<(), String> {
        // Only embed project-relative source locations in a reusable artifact.
        let mut src = self.source(Path::new("<library>"), "use lib\n".to_string());
        for module in Arc::make_mut(src.project.as_mut().unwrap())
            .modules
            .values_mut()
        {
            if let Ok(path) = module.path.strip_prefix(&self.root) {
                module.path = path.to_owned();
            }
        }
        let library =
            thorn::check_c_library_diagnostic(&mut src).map_err(|(_, d)| src.render(&d))?;
        let name = &self.manifest.name;
        let output = thorn::codegen::generate_library(library, &src, name, &self.manifest.version);
        // Compile the generated code and the author's adapter as separate units
        // with identical declarations. Keep bridge symbols package-local.
        let mut private = String::new();
        for b in self.files.bindings.iter().filter(|b| !b.host) {
            private.push_str(&format!(
                "#define {} th_{name}_v1_native_{}\n",
                b.symbol, b.symbol
            ));
        }
        private.push_str(&self.files.header());
        private.push_str(&output.header);
        let bridge = self.root.join("native/bridge.c");
        let archive = thorn::driver::build_c_library(
            &output.code,
            &private,
            self.files
                .modules
                .contains_key("native")
                .then_some(bridge.as_path()),
            &CCompiler::find()?,
            &output.probe,
            self.profile,
        )?;
        let dir = self.target()?;
        let stem = dir.join(format!("{name}_v1"));
        // Reject a bad destination before publishing either file. Like other
        // builds, only a successful exit makes the outputs consumable.
        destination_permissions(&stem.with_extension("a"))?;
        replace(&stem.with_extension("h"), &output.header)?;
        replace_bytes(&stem.with_extension("a"), &archive)?;
        let folder = if self.profile == BuildProfile::Dev {
            format!("target/{DEV_DIR}")
        } else {
            "target".into()
        };
        println!("built {folder}/{name}_v1.h and {folder}/{name}_v1.a");
        Ok(())
    }

    fn target(&self) -> Result<PathBuf, String> {
        let target = directory(self.root.join("target"))?;
        if self.profile == BuildProfile::Dev {
            directory(target.join(DEV_DIR))
        } else {
            Ok(target)
        }
    }

    pub fn build(&self) -> Result<(), String> {
        if self.c_library() {
            return self.build_library();
        }
        if self.library {
            let mut src = self.main();
            thorn::check_library_diagnostic(&mut src).map_err(|(_, d)| src.render(&d))?;
            println!("checked {} (source library)", self.manifest.name);
            return Ok(());
        }
        let binary = self.compile(self.main(), &CCompiler::find()?)?;
        let dir = self.target()?;
        let dest = dir
            .join(&self.manifest.name)
            .with_extension(std::env::consts::EXE_EXTENSION);
        let tmp = dir.join(format!(".thorn-build-{}", std::process::id()));
        let mut f = fs::File::create_new(&tmp)
            .map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
        let publish = || -> std::io::Result<()> {
            let mut r = fs::File::open(&*binary)?;
            std::io::copy(&mut r, &mut f)?;
            f.set_permissions(r.metadata()?.permissions())?;
            drop(f);
            fs::rename(&tmp, &dest)
        };
        if let Err(e) = publish() {
            let _ = fs::remove_file(&tmp);
            return Err(format!("cannot publish build: {e}"));
        }
        Ok(())
    }

    pub fn debug(mut self, location: &str, args: &[String]) -> Result<ExitCode, String> {
        if self.library || self.manifest.native {
            return Err("thorn debug requires an application without a native bridge".into());
        }
        let display_root = Path::new(".");
        self.relative_sources(display_root);
        let mut src = self.main();
        let program = thorn::check_source(&mut src, Options { v1: true })?;
        let code = thorn::codegen::generate_debug(program, &src, display_root, location)?;
        let host = host_source(&src);
        let exe = thorn::driver::build_debug(
            &code,
            &CCompiler::find()?,
            &self.files.header(),
            host.as_deref(),
        )?;
        self.execute(exe, args)
    }

    pub fn run(&self, args: &[String]) -> Result<ExitCode, String> {
        if self.library {
            return Err("a library has no executable; run thorn test".into());
        }
        let exe = self.compile(self.main(), &CCompiler::find()?)?;
        self.execute(exe, args)
    }
    fn execute(&self, exe: BuildArtifact, args: &[String]) -> Result<ExitCode, String> {
        let status = Command::new(&exe)
            .current_dir(&self.root)
            .args(args)
            .status()
            .map_err(|e| format!("cannot run {}: {e}", self.manifest.name))?;
        Ok(ExitCode::from(
            status.code().unwrap_or(1).clamp(0, 255) as u8
        ))
    }

    pub fn test(&self) -> Result<(), String> {
        self.test_with_input(true)
    }

    fn test_with_input(&self, inherit_stdin: bool) -> Result<(), String> {
        let tests = sources(&self.root.join("tests"), false)?;
        if tests.is_empty() {
            return Err("no tests in tests/*.th".into());
        }
        let cc = CCompiler::find()?;
        // An independently passing test must never hide a broken application.
        if self.library {
            self.build()?
        } else {
            self.compile(self.main(), &cc)?;
        }
        let mut failed = 0;
        for path in &tests {
            let test = self.source(path, read(path)?);
            let result = self.compile(test, &cc).and_then(|exe| {
                let mut command = Command::new(&exe);
                command.current_dir(&self.root);
                if !inherit_stdin {
                    command.stdin(std::process::Stdio::null());
                }
                command.status().map_err(|e| e.to_string())
            });
            let name = path.file_name().unwrap().to_string_lossy();
            match result {
                Ok(s) if s.success() => println!("ok {name}"),
                other => {
                    failed += 1;
                    match other {
                        Err(e) => eprintln!("FAILED {name}: {e}"),
                        Ok(s) => eprintln!("FAILED {name}: {s}"),
                    }
                }
            }
        }
        if failed == 0 {
            println!("{} passed", tests.len());
            Ok(())
        } else {
            Err(format!("{failed} of {} tests failed", tests.len()))
        }
    }
}

/// Do not make an existing clock/HTTP project compile data adapters.
fn host_source(src: &Source) -> Option<String> {
    let uses = |name: &str| src.imports.iter().any(|(_, m)| m == name);
    if !uses("std._host") {
        return None;
    }
    let mut text = include_str!("../runtime/host.c").to_owned();
    if uses("std.stream") {
        text.push_str(include_str!("../runtime/stream.c"));
    }
    if uses("std.sqlite") {
        text.push_str(include_str!("../runtime/sqlite.c"));
    }
    Some(text)
}

fn insert_std(files: &mut ProjectSources) {
    for (name, text) in [
        ("collections", include_str!("../std/collections.th")),
        ("strings", include_str!("../std/strings.th")),
        ("unicode", include_str!("../std/unicode.th")),
        ("math", include_str!("../std/math.th")),
        ("time", include_str!("../std/time.th")),
        ("tasks", include_str!("../std/tasks.th")),
        ("http", include_str!("../std/http.th")),
        ("process", include_str!("../std/process.th")),
        ("files", include_str!("../std/files.th")),
        ("path", include_str!("../std/path.th")),
        ("json", include_str!("../std/json.th")),
        ("stream", include_str!("../std/stream.th")),
        ("csv", include_str!("../std/csv.th")),
        ("jsonl", include_str!("../std/jsonl.th")),
        ("sqlite", include_str!("../std/sqlite.th")),
    ] {
        files.modules.insert(
            format!("std.{name}"),
            ModuleFile {
                path: PathBuf::from(format!("<std>/{name}.th")),
                text: text.replace("\r\n", "\n"),
            },
        );
    }
}
