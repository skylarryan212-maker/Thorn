//! Pin a complete graph. Verified objects and previous locks are immutable;
//! switching a lock takes one atomic file replacement.
use super::*;
use image::Image;

struct Pin {
    version: Version,
    key: String,
    archive: String,
    index: String,
}

fn pins(text: &str) -> Result<BTreeMap<String, Pin>, String> {
    let mut result = BTreeMap::new();
    for line in text
        .strip_prefix(LOCK_FORMAT)
        .ok_or("not a generated workspace lock")?
        .lines()
    {
        let parts = line.split(' ').collect::<Vec<_>>();
        match parts[..] {
            ["member", n, v, ..] if portable(n) && valid_version(v) => continue,
            ["release", n, v, key, archive, index]
                if portable(n) && digest(key) && digest(archive) && digest(index) =>
            {
                let pin = Pin {
                    version: Version::parse(v)?,
                    key: key.into(),
                    archive: archive.into(),
                    index: index.into(),
                };
                if result.len() >= MAX_PACKAGES || result.insert(n.to_owned(), pin).is_some() {
                    return Err("too many or duplicate pins".into());
                }
            }
            _ => return Err("invalid workspace lock".into()),
        }
    }
    Ok(result)
}

fn lock_file(file: &Path) -> Result<Option<String>, String> {
    existing(file)?
        .map(|b| {
            let text = String::from_utf8(b)
                .map_err(|_| "invalid workspace lock encoding")?
                .replace("\r\n", "\n");
            pins(&text)?;
            Ok(text)
        })
        .transpose()
}

pub(super) struct Snapshot {
    lock: String,
    native_owner: Option<String>,
    pub(super) images: BTreeMap<String, Image>,
}

impl Workspace {
    pub(super) fn current(&self) -> Result<Option<String>, String> {
        lock_file(&self.root.join(PINS))
    }

    pub(super) fn locked(
        &self,
        text: &str,
        download: bool,
        dir: &Path,
    ) -> Result<Snapshot, String> {
        let mut indexes = Indexes::new();
        for (name, pin) in pins(text)? {
            let p = self.publisher(&name)?;
            if p.key != pin.key {
                return Err(format!(
                    "publisher key changed for {name}; review the trust pin"
                ));
            }
            let raw = self.asset(&name, &pin.index, "thidx", download)?;
            let mut index = Index::read(raw, &name, &p.key, dir)?;
            index
                .versions
                .retain(|v, r| *v == pin.version && r.sha == pin.archive);
            if index.versions.is_empty() {
                return Err(format!("locked {name} does not match its signed release"));
            }
            indexes.insert(name, index);
        }
        let snapshot = self.snapshot(indexes, download)?;
        if snapshot.lock != text {
            return Err(
                "stale workspace lock; check manifests and run thorn workspace update".into(),
            );
        }
        Ok(snapshot)
    }

    fn snapshot(&self, indexes: Indexes, download: bool) -> Result<Snapshot, String> {
        let chosen = resolve::solve(&self.members, &indexes)?;
        let mut lock = LOCK_FORMAT.to_owned();
        for (name, m) in &self.members {
            write!(lock, "member {name} {}", m.version).unwrap();
            for (dep, req) in &m.deps {
                write!(lock, " {dep}@{req}").unwrap();
                if self.members.contains_key(dep) {
                    let src = modules(&self.root.join(dep).join("src"))?;
                    if !src.contains_key("lib") || src.contains_key("main") {
                        return Err(format!("{dep} must be a library member"));
                    }
                }
            }
            lock.push('\n');
        }
        let mut images = BTreeMap::new();
        let mut native_owner = None;
        let mut total = 0;
        for (name, v) in chosen {
            let index = &indexes[&name];
            let r = &index.versions[&v];
            let bytes = self.asset(&name, &r.sha, "threl", download)?;
            total += bytes.len();
            if total > 64 * 1024 * 1024 {
                return Err("workspace releases exceed 64 MiB".into());
            }
            let image = Image::read(&bytes)?;
            if image.meta.name != name
                || image.meta.version != v.to_string()
                || image.meta.deps != r.deps
            {
                return Err(format!(
                    "release identity or dependencies for {name}@{v} disagree with signed index"
                ));
            }
            // A graph we cannot build must not displace a usable lock.
            if !image.native.is_empty() {
                if let Some(first) = native_owner.replace(name.clone()) {
                    return Err(format!(
                        "only one library-v1 native release per workspace is supported; found {first} and {name}"
                    ));
                }
            }
            let hash = sha256::digest(&index.raw);
            let key = &self.publishers[&name].key;
            writeln!(lock, "release {name} {v} {key} {} {hash}", r.sha).unwrap();
            if download {
                let vendor = directory(self.root.join("thorn.vendor"))?;
                retain(&vendor.join(format!("{hash}.thidx")), &index.raw)?;
                retain(&vendor.join(format!("{}.threl", r.sha)), &bytes)?;
            }
            images.insert(name, image);
        }
        Ok(Snapshot {
            lock,
            native_owner,
            images,
        })
    }

    pub(super) fn change(&self, action: &[&str], dir: &Path) -> Result<(), String> {
        let _guard = Lock::take(&self.root)?;
        let old = self.current()?;
        let history = directory(self.root.join("thorn.history"))?;
        let next = match action {
            ["restore"] => {
                let text = old
                    .as_deref()
                    .ok_or("nothing locked; run thorn workspace update first")?;
                self.locked(text, true, dir)?;
                println!("verified and restored exact locked releases");
                return Ok(());
            }
            ["rollback", hash] => {
                if !digest(hash) {
                    return Err("rollback requires a lowercase SHA-256 lock id".into());
                }
                let text =
                    lock_file(&history.join(format!("{hash}.lock")))?.ok_or("unknown lock id")?;
                if sha256::digest(text.as_bytes()) != *hash {
                    return Err("saved lock SHA-256 mismatch".into());
                }
                self.locked(&text, false, dir)?
            }
            ["update"] => {
                let mut indexes = Indexes::new();
                for name in self.publishers.keys() {
                    indexes.insert(name.clone(), self.latest(name, dir)?);
                }
                if let Some(text) = &old {
                    for (name, p) in pins(text)? {
                        if let Some(index) = indexes.get(&name) {
                            if self.publishers[&name].key == p.key
                                && index
                                    .versions
                                    .get(&p.version)
                                    .is_none_or(|r| r.sha != p.archive)
                            {
                                return Err(format!(
                                    "publisher omits or changed locked {name}@{}; lock unchanged",
                                    p.version
                                ));
                            }
                        }
                    }
                }
                self.snapshot(indexes, true)?
            }
            _ => unreachable!(),
        };
        let save = |text: &str| -> Result<String, String> {
            let hash = sha256::digest(text.as_bytes());
            retain(&history.join(format!("{hash}.lock")), text.as_bytes())?;
            Ok(hash)
        };
        let id = save(&next.lock)?;
        if old.as_deref() != Some(&next.lock) {
            if let Some(text) = old {
                println!("previous lock: {}", save(&text)?);
            }
            replace(&self.root.join(PINS), &next.lock)?;
        }
        println!("{}lock sha256:{id}", next.lock);
        Ok(())
    }
}

// Source libraries from members remain editable; release sources come only
// from the just-verified bytes, never from a second load of a vendor tree.
impl Workspace {
    pub(super) fn build(
        &self,
        s: &Snapshot,
        test: bool,
        allowed: Option<&str>,
        dir: &Path,
    ) -> Result<(), String> {
        let bridge = if let Some(name) = &s.native_owner {
            let image = &s.images[name];
            if Some(name.as_str()) != allowed {
                return Err(format!(
                    "review {name}'s native code before using --allow-native {name}"
                ));
            }
            for (file, body) in &image.native {
                fs::write(dir.join(file), body).map_err(io)?;
            }
            Some((name, &image.native["bridge.abi"]))
        } else {
            if allowed.is_some() {
                return Err("--allow-native does not match a locked native release".into());
            }
            None
        };
        for (name, m) in &self.members {
            let mut files = ProjectSources::default();
            files
                .package_deps
                .insert(String::new(), m.deps.keys().cloned().collect());
            let mut todo = m.deps.keys().cloned().collect::<BTreeSet<_>>();
            let mut bridge_path = None;
            while let Some(dep) = todo.pop_first() {
                if files.package_deps.contains_key(&dep) {
                    continue;
                }
                let (deps, modules) = if let Some(image) = s.images.get(&dep) {
                    let mut entries = BTreeMap::new();
                    for (id, text) in &image.modules {
                        let path = PathBuf::from(format!(
                            "<{dep}@{}>/{}.th",
                            image.meta.version,
                            id.replace('.', "/")
                        ));
                        entries.insert(
                            id.clone(),
                            ModuleFile {
                                path,
                                text: text.clone(),
                            },
                        );
                    }
                    if let Some((owner, abi)) = bridge.filter(|(owner, _)| *owner == &dep) {
                        files.native_owner = owner.clone();
                        files.bind(abi, false)?;
                        bridge_path = Some(dir.join("bridge.c"));
                    }
                    (&image.meta.deps, entries)
                } else {
                    (
                        &self.members[&dep].deps,
                        modules(&self.root.join(&dep).join("src"))?,
                    )
                };
                todo.extend(deps.keys().cloned());
                files
                    .package_deps
                    .insert(dep.clone(), deps.keys().cloned().collect());
                for (module, file) in modules {
                    let path = if module == "lib" {
                        format!("pkg.{dep}")
                    } else {
                        format!("pkg.{dep}.{module}")
                    };
                    files.modules.insert(path, file);
                }
            }
            let member =
                Project::prepare(self.root.join(name), m.clone(), Some(files), bridge_path)?;
            println!("member {name}");
            if test {
                member.test()?
            } else {
                member.build()?
            }
        }
        Ok(())
    }
}
