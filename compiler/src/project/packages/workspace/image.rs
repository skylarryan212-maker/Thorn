//! A versioned source image, not a tarball. There are deliberately no general
//! paths, file modes, object files, interpreter hooks or installation actions.
use super::*;
use distribution::{next_text, LIMIT, MAX_MODULES};

const MAGIC: &str = "thorn-release-v1";

pub(super) struct Image {
    pub meta: Manifest,
    manifest: String,
    pub modules: BTreeMap<String, String>,
    pub native: BTreeMap<String, String>,
}

fn header(name: &str) -> bool {
    name.strip_suffix(".h")
        .is_some_and(|n| n != "thorn" && portable(n))
}

fn meta(text: &str) -> Result<Manifest, String> {
    let m = Manifest::parse(text)?;
    if !portable(&m.name)
        || (m.native && !m.c_library)
        || (m.c_library && (m.name.ends_with('_') || m.name.contains("__")))
    {
        return Err(
            "release a portable source or library-v1 package, not an application bridge".into(),
        );
    }
    resolve::validate(&m.deps)?;
    Ok(m)
}

impl Image {
    /// Materialize a review copy only. Builds read the authenticated image,
    /// not whatever a reviewer may have changed in this separate directory.
    pub(super) fn inspect(&self, out: &Path) -> Result<(), String> {
        use std::io::Write;
        fs::create_dir(out).map_err(|e| format!("choose a fresh directory for inspection: {e}"))?;
        let write = |path: PathBuf, text: &str| {
            fs::File::create_new(path)
                .and_then(|mut f| f.write_all(text.as_bytes()))
                .map_err(io)
        };
        write(out.join(MANIFEST), &self.manifest)?;
        for (name, text) in &self.modules {
            let mut path = out.join("src");
            path.extend(name.split('.'));
            path.set_extension("th");
            fs::create_dir_all(path.parent().unwrap()).map_err(io)?;
            write(path, text)?;
        }
        if !self.native.is_empty() {
            fs::create_dir(out.join("native")).map_err(io)?;
            for (file, body) in &self.native {
                write(out.join("native").join(file), body)?;
            }
        }
        Ok(())
    }

    pub(super) fn read(mut bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > LIMIT || next_text(&mut bytes)? != MAGIC {
            return Err("expected a Thorn release v1 of at most 8 MiB".into());
        }
        let text = next_text(&mut bytes)?;
        let manifest = meta(text)?;
        let mut native = BTreeMap::new();
        let mut modules = BTreeMap::new();
        let mut last = "";
        while !bytes.is_empty() {
            let key = next_text(&mut bytes)?;
            if key <= last {
                return Err("expected unique sorted release files".into());
            }
            last = key;
            let text = next_text(&mut bytes)?;
            if let Some(name) = key.strip_prefix("src/") {
                if modules.len() >= MAX_MODULES
                    || name.len() > 128
                    || !name.split('.').all(portable)
                    || name.split('.').count() > 16
                {
                    return Err("invalid release module name or module count".into());
                }
                modules.insert(name.to_string(), text.to_string());
            } else if let Some(name) = key.strip_prefix("native/") {
                if !manifest.c_library
                    || native.len() >= 64
                    || !(matches!(name, "bridge.abi" | "bridge.c") || header(name))
                {
                    return Err(
                        "expected only library-v1 bridge sources and portable headers".into(),
                    );
                }
                native.insert(name.to_string(), text.to_string());
            } else {
                return Err("unexpected release entry".into());
            }
        }
        if !modules.contains_key("lib") || modules.contains_key("main") {
            return Err("release a library with src/lib.th and no src/main.th".into());
        }
        if !(native.is_empty()
            || native.contains_key("bridge.abi") && native.contains_key("bridge.c"))
        {
            return Err("incomplete library-v1 bridge".into());
        }
        Ok(Self {
            meta: manifest,
            manifest: text.to_owned(),
            modules,
            native,
        })
    }
}

pub(super) fn pack(root: &Path) -> Result<(Image, Vec<u8>), String> {
    let (manifest, package) = spec(root)?;
    let mut bytes = vec![];
    record(&mut bytes, MAGIC);
    record(&mut bytes, &manifest);
    let mut fields = BTreeMap::new();
    let native = root.join("native");
    if package.c_library && native.try_exists().map_err(io)? {
        if !fs::symlink_metadata(&native).map_err(io)?.is_dir() {
            return Err("expected a regular native directory".into());
        }
        for f in fs::read_dir(&native).map_err(io)? {
            let f = f.map_err(io)?;
            let file = f
                .file_name()
                .into_string()
                .map_err(|_| "invalid native filename")?;
            if !f.file_type().map_err(io)?.is_file()
                || !(matches!(file.as_str(), "bridge.c" | "bridge.abi") || header(&file))
            {
                return Err(format!("unexpected native file {file:?}"));
            }
            fields.insert(format!("native/{file}"), read(&f.path())?);
        }
        if fields.is_empty() {
            return Err("empty native directory".into());
        }
    }
    for (id, f) in modules(&root.join("src"))? {
        fields.insert(format!("src/{id}"), f.text);
    }
    for (key, value) in fields {
        record(&mut bytes, &key);
        record(&mut bytes, &value);
        if bytes.len() > LIMIT {
            return Err("release exceeds 8 MiB".into());
        }
    }
    Ok((Image::read(&bytes)?, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decode_only_portable_complete_images() {
        let mut good = Vec::new();
        for item in [
            MAGIC,
            "[package]\nname=\"pace\"\nedition=\"v1\"\nversion=\"1.2.0\"\n",
            "src/lib",
            "twice(n:int)=2*n\n",
        ] {
            record(&mut good, item);
        }
        assert!(Image::read(&good).is_ok());
        for n in 0..good.len() {
            assert!(Image::read(&good[..n]).is_err());
        }
        for name in [
            "src/lib",
            "src/not..lower",
            "src/std",
            "src/not-portable",
            "tests/basic",
            "build.sh",
        ] {
            let mut bad = good.clone();
            record(&mut bad, name);
            record(&mut bad, "");
            assert!(Image::read(&bad).is_err());
        }
    }
}
