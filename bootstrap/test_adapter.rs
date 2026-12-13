//! Test-only ABI adapter for the unmodified public Rust golden harness.
//! This is NOT linked into the compiler and provides no Rust fallback.
//! It simply invokes the standalone CLI and compiles the resulting C.
use std::path::PathBuf;
use std::process::Command;

pub struct Options {
    pub v1: bool,
}

pub mod diag {
    use super::PathBuf;
    pub struct Source {
        pub(crate) name: String,
        pub(crate) text: String,
        pub dir: PathBuf,
    }
    impl Source {
        pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
            Self {
                name: name.into(),
                text: text.into(),
                dir: PathBuf::new(),
            }
        }
    }
}

pub fn compile_to_c(source: &mut diag::Source, opts: Options) -> Result<String, String> {
    // A mismatch is a broken adapter, never a negative test success.
    let mut path = PathBuf::from(&source.name);
    let source_file = if source.dir.as_os_str().is_empty() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        path = PathBuf::from(std::env::var_os("THORN_PROOF_BIN").unwrap())
            .join(format!("case-{n}.th"));
        std::fs::write(&path, source.text.as_bytes()).unwrap();
        path.clone()
    } else {
        source.dir.join(path.file_name().unwrap())
    };
    assert_eq!(
        std::fs::canonicalize(&source_file).unwrap(),
        std::fs::canonicalize(&path).unwrap()
    );
    assert_eq!(
        std::fs::read_to_string(&path)
            .unwrap()
            .replace("\r\n", "\n"),
        source.text
    );
    let mut command = Command::new(std::env::var_os("THORN_STAGE_TEST_CLI").unwrap());
    command.arg("emit-c");
    if opts.v1 {
        command.arg("--v1");
    }
    let output = command.arg(&path).output().expect("standalone compiler");
    if !output.status.success() {
        assert!(output.stdout.is_empty(), "unexpected partial program");
        return Err(String::from_utf8(output.stderr).unwrap());
    }
    assert!(
        output.stderr.is_empty(),
        "unexpected compiler warning: {:?}",
        output.stderr
    );
    Ok(String::from_utf8(output.stdout).unwrap())
}

pub mod driver {
    use super::{Command, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    pub struct CCompiler;
    impl CCompiler {
        pub fn find() -> Result<Self, String> {
            Command::new("gcc")
                .arg("--version")
                .output()
                .map_err(|e| e.to_string())?;
            Ok(CCompiler)
        }
    }

    pub fn build_cached(source: &str, _: &CCompiler, opt: &str) -> Result<PathBuf, String> {
        static INDEX: AtomicUsize = AtomicUsize::new(0);
        assert!(opt == "-O1" || opt == "-O2");
        // One temporary directory per run. Never accept a key collision
        // as proof that two programs have the same generated source.
        use std::collections::HashMap;
        use std::sync::{LazyLock, Mutex};
        type Cache = Mutex<HashMap<(String, String), PathBuf>>;
        static CACHE: LazyLock<Cache> = LazyLock::new(|| Mutex::new(HashMap::new()));
        let key = (opt.to_owned(), source.to_owned());
        if let Some(existing) = CACHE.lock().unwrap().get(&key).cloned() {
            return Ok(existing);
        }
        let i = INDEX.fetch_add(1, Ordering::Relaxed);
        let dest = PathBuf::from(std::env::var_os("THORN_PROOF_BIN").unwrap()).join(i.to_string());
        let input = dest.with_extension("c");
        std::fs::write(&input, source).unwrap();
        let result = Command::new("gcc")
            .args([
                "-std=gnu11",
                opt,
                "-ffp-contract=off",
                "-DTHORN_PLAIN_MALLOC=1",
                "-I",
                env!("THORN_ADAPTER_HEADERS"),
                "-Icompiler/runtime",
            ])
            .arg(&input)
            .arg("-lm")
            .arg("-o")
            .arg(&dest)
            .output()
            .expect("C compiler");
        if !result.status.success() {
            return Err(format!(
                "C compilation: {}",
                String::from_utf8_lossy(&result.stderr)
            ));
        }
        CACHE.lock().unwrap().insert(key, dest.clone());
        Ok(dest)
    }
}
