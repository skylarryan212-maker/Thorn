//! An explicit workspace, separate from v1 application-local paths and
//! thorn.lock. No automatic discovery of trust roots or network during build.
use super::*;
use distribution::portable;
use index::Index;
use resolve::{Deps, Version};

mod image;
mod index;
mod resolve;
mod snapshot;

const MAX_PACKAGES: usize = 32;
const CONFIG: &str = "thorn.workspace";
const PINS: &str = "thorn.workspace.lock";
const FORMAT: &str = "thorn-workspace-v1\n";
const LOCK_FORMAT: &str = "thorn-workspace-lock-v1\n";
type Members = BTreeMap<String, Manifest>;
type Indexes = BTreeMap<String, Index>;

fn io(e: std::io::Error) -> String {
    e.to_string()
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn existing(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => distribution::bounded(fs::File::open(path).map_err(io)?).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => Err(format!("expected a regular file at {}", path.display())),
    }
}

fn retain(path: &Path, bytes: &[u8]) -> Result<(), String> {
    match existing(path)? {
        None => replace_bytes(path, bytes),
        Some(old) if bytes == old => Ok(()),
        _ => Err(format!(
            "refusing to overwrite changed content at {}",
            path.display()
        )),
    }
}

struct Lock(PathBuf);
impl Lock {
    fn take(root: &Path) -> Result<Self, String> {
        let path = root.join(".thorn-writing");
        fs::File::create_new(&path).map_err(|e| {
            format!(
                "cannot take {}: {e}; check for another writer",
                path.display()
            )
        })?;
        Ok(Self(path))
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct Publisher {
    key: String,
    source: String,
}

impl Publisher {
    fn obtain(&self, file: &str) -> Result<Vec<u8>, String> {
        let path = format!("{}/{file}", self.source.trim_end_matches('/'));
        distribution::obtain(&path).map_err(|e| format!("publisher unavailable for {file}: {e}"))
    }
}

struct Workspace {
    root: PathBuf,
    members: Members,
    publishers: BTreeMap<String, Publisher>,
}

impl Workspace {
    fn read() -> Result<Self, String> {
        let root = std::env::current_dir().map_err(io)?;
        let text =
            existing(&root.join(CONFIG))?.ok_or("run in a workspace containing thorn.workspace")?;
        let text = String::from_utf8(text)
            .map_err(|_| "invalid thorn.workspace encoding")?
            .replace("\r\n", "\n");
        let mut members = Members::new();
        let mut publishers = BTreeMap::new();
        for line in text
            .strip_prefix(FORMAT)
            .ok_or("start thorn.workspace with thorn-workspace-v1")?
            .lines()
        {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if members.len() + publishers.len() >= MAX_PACKAGES {
                return Err("at most 32 workspace packages".into());
            }
            let fields = line.splitn(4, ' ').collect::<Vec<_>>();
            let Some(&n) = fields.get(1).filter(|n| portable(n)) else {
                return Err(format!("invalid workspace entry: {line:?}"));
            };
            if members.contains_key(n) || publishers.contains_key(n) {
                return Err(format!("duplicate workspace name {n}"));
            }
            match &fields[..] {
                ["member", _] => {
                    let path = super::resolve(&root, &root, n)?;
                    let (_, m) = spec(&path)?;
                    if m.name != n || m.native {
                        return Err(format!(
                            "member {n} must have a matching name and no native declaration"
                        ));
                    }
                    resolve::validate(&m.deps)?;
                    members.insert(n.into(), m);
                }
                ["publisher", _, key, source] if digest(key) && !source.is_empty() => {
                    if source.contains("://")
                        && (!source
                            .strip_prefix("https://")
                            .is_some_and(|s| !s.is_empty() && !s.starts_with('/'))
                            || source.contains(['?', '#', '@', '\\'])
                            || source.contains(char::is_whitespace))
                    {
                        return Err("expected a local release directory or direct HTTPS base without credentials, query or fragment".into());
                    }
                    publishers.insert(
                        n.to_string(),
                        Publisher {
                            key: key.to_string(),
                            source: source.to_string(),
                        },
                    );
                }
                _ => {
                    return Err(
                        "use member NAME or publisher NAME ED25519_HEX BASE in thorn.workspace"
                            .into(),
                    )
                }
            }
        }
        if members.is_empty() {
            return Err("no workspace members".into());
        }
        Ok(Self {
            root,
            members,
            publishers,
        })
    }

    fn publisher(&self, n: &str) -> Result<&Publisher, String> {
        self.publishers
            .get(n)
            .ok_or_else(|| format!("no trusted publisher for {n}"))
    }
    fn latest(&self, n: &str, dir: &Path) -> Result<Index, String> {
        let p = self.publisher(n)?;
        Index::read(p.obtain(&format!("{n}.index"))?, n, &p.key, dir)
    }

    // Build/rollback never attempt a download. Restore can fetch missing
    // *exact* objects but may neither refresh nor replace a modified pin.
    fn asset(&self, n: &str, hash: &str, ext: &str, download: bool) -> Result<Vec<u8>, String> {
        let file = format!("{hash}.{ext}");
        let vendor = self.root.join("thorn.vendor");
        let local = match fs::symlink_metadata(&vendor) {
            Ok(m) if m.is_dir() => existing(&vendor.join(&file))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            _ => return Err("expected a regular thorn.vendor directory".into()),
        };
        let bytes = match local {
            Some(bytes) => bytes,
            None if download => self.publisher(n)?.obtain(&file)?,
            None => {
                return Err(format!(
                    "missing {file} for {n}; run thorn workspace restore first"
                ))
            }
        };
        if sha256::digest(&bytes) != hash {
            return Err(format!("SHA-256 mismatch for {n} {file}; lock unchanged"));
        }
        Ok(bytes)
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    thorn::driver::with_scratch(|dir| command(&args, dir))
}

fn command(args: &[&str], dir: &Path) -> Result<(), String> {
    if let ["publish", out, key] = *args {
        return index::publish(Path::new(out), Path::new(key), dir);
    }
    let ws = Workspace::read()?;
    match *args {
        ["search", name] => {
            let index = ws.latest(name, dir)?;
            for (v, r) in index.versions.into_iter().rev() {
                println!("{name}@{v} sha256:{}", r.sha);
            }
            Ok(())
        }
        ["update"] | ["restore"] | ["rollback", _] => ws.change(args, dir),
        ["deps"]
        | ["inspect", _, _]
        | ["build" | "test"]
        | ["build" | "test", "--allow-native", _] => {
            let lock = ws
                .current()?
                .ok_or("missing thorn.workspace.lock; run thorn workspace update")?;
            let snapshot = ws.locked(&lock, false, dir)?;
            if let ["inspect", name, out] = *args {
                let image = snapshot
                    .images
                    .get(name)
                    .ok_or("expected a locked release name")?;
                return image.inspect(Path::new(out));
            }
            if args[0] == "deps" {
                print!("{lock}");
                println!("lock sha256:{}", sha256::digest(lock.as_bytes()));
                return Ok(());
            }
            ws.build(&snapshot, args[0] == "test", args.get(2).copied(), dir)
        }
        _ => Err(concat!(
            "usage: thorn workspace publish OUT KEY | search NAME | update | ",
            "restore | rollback HASH | deps | inspect NAME DIR | build|test [--allow-native NAME]"
        )
        .into()),
    }
}
