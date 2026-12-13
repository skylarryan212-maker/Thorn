//! A source package is precisely the version-1 lock preimage: length-prefixed
//! UTF-8 manifest, followed by sorted (module, text) records. Thus a lock's
//! digest can also restore a missing vendor directory without refreshing it.
//! No tar extraction, native payloads, version solving, build scripts or hooks.
use super::*;
use std::io::{Read, Write};
use std::process::Stdio;

pub(super) const LIMIT: usize = 8 * 1024 * 1024;
pub(super) const MAX_MODULES: usize = 1024;
const INVALID: &str = "invalid Thorn source package";
const TOO_BIG: &str = "source package exceeds 8 MiB";

fn versioned(id: &str) -> Result<(&str, &str), String> {
    let Some((name, version)) = id.split_once('@') else {
        return Err("expected NAME@MAJOR.MINOR.PATCH".into());
    };
    if !portable(name) || !valid_version(version) {
        return Err("expected a portable lowercase package name and MAJOR.MINOR.PATCH".into());
    }
    Ok((name, version))
}

pub(super) fn portable(name: &str) -> bool {
    // Only lowercase identifiers: one spelling on all supported filesystems.
    name.len() <= 64
        && plain_name(name)
        && !matches!(name, "aux" | "con" | "nul" | "prn")
        && !matches!(
            name.as_bytes(),
            [b'c', b'o', b'm', b'0'..=b'9'] | [b'l', b'p', b't', b'0'..=b'9']
        )
}

pub(super) fn next_text<'a>(bytes: &mut &'a [u8]) -> Result<&'a str, String> {
    let (n, data) = bytes.split_first_chunk::<8>().ok_or(INVALID)?;
    let len = usize::try_from(u64::from_be_bytes(*n)).map_err(|_| INVALID)?;
    let (s, rest) = data.split_at_checked(len).ok_or(INVALID)?;
    *bytes = rest;
    let text = std::str::from_utf8(s).map_err(|_| INVALID)?;
    if text.contains("\r\n") {
        return Err("package records must use normalized line endings".into());
    }
    Ok(text)
}

struct Image<'a> {
    manifest: &'a str,
    modules: BTreeMap<&'a str, &'a str>,
}

fn decode<'a>(mut bytes: &'a [u8], name: &str, version: &str) -> Result<Image<'a>, String> {
    if bytes.len() > LIMIT {
        return Err(TOO_BIG.into());
    }
    let manifest = next_text(&mut bytes)?;
    let meta = Manifest::parse(manifest)?;
    if meta.name != name || meta.version != version {
        return Err(format!(
            "expected {name}@{version}, got {}@{}",
            meta.name, meta.version
        ));
    }
    if meta.native || !meta.deps.is_empty() {
        return Err("only standalone source libraries can be distributed".into());
    }
    let mut modules = BTreeMap::new();
    while !bytes.is_empty() {
        let key = next_text(&mut bytes)?;
        if key.len() > 128 || !key.split('.').all(portable) || key.split('.').count() > 16 {
            return Err("package modules need portable lowercase names".into());
        }
        if modules.len() >= MAX_MODULES
            || modules
                .last_key_value()
                .is_some_and(|(&last, _)| last >= key)
        {
            return Err("expected at most 1,024 unique, sorted modules".into());
        }
        modules.insert(key, next_text(&mut bytes)?);
    }
    if modules.contains_key("main") || !modules.contains_key("lib") {
        return Err("pack a library with src/lib.th and no src/main.th".into());
    }
    Ok(Image { manifest, modules })
}

pub fn pack() -> Result<(), String> {
    let root = find_root(&std::env::current_dir().map_err(|e| e.to_string())?)?;
    let (manifest, meta) = spec(&root)?;
    if !portable(&meta.name) {
        return Err("package name is not portable".into());
    }
    let mut bytes = Vec::new();
    record(&mut bytes, &manifest);
    for (key, file) in modules(&root.join("src"))? {
        record(&mut bytes, &key);
        record(&mut bytes, &file.text);
        if bytes.len() > LIMIT {
            return Err(TOO_BIG.into());
        }
    }
    // Apply the same checks as the receiving end before writing anything.
    decode(&bytes, &meta.name, &meta.version)?;
    let path =
        directory(root.join("target"))?.join(format!("{}-{}.thpkg", meta.name, meta.version));
    replace_bytes(&path, &bytes)?;
    println!(
        "{}@{} sha256:{} {}",
        meta.name,
        meta.version,
        sha256::digest(&bytes),
        path.display()
    );
    Ok(())
}

pub(super) fn bounded(input: impl Read) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    input
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read source package: {e}"))?;
    if bytes.len() > LIMIT {
        return Err(TOO_BIG.into());
    }
    Ok(bytes)
}

pub(super) fn obtain(source: &str) -> Result<Vec<u8>, String> {
    if let Some(rest) = source.strip_prefix("https://") {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') || source.contains(char::is_whitespace) {
            return Err("expected a direct HTTPS URL without credentials".into());
        }
        // -q first disables curlrc; curl neither expands URL patterns nor
        // follows redirects. Bound the pipe as well as curl's own limit.
        let mut child = Command::new("curl")
            .args([
                "-q",
                "--proto",
                "=https",
                "--globoff",
                "--fail",
                "--silent",
                "--max-time",
                "60",
                "--max-filesize",
                &LIMIT.to_string(),
                "--url",
                source,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("HTTPS fetch requires curl: {e}"))?;
        let result = bounded(child.stdout.take().expect("piped curl output"));
        if result.is_err() {
            let _ = child.kill();
        }
        let status = child
            .wait()
            .map_err(|e| format!("cannot finish HTTPS fetch: {e}"))?;
        let bytes = result?;
        if !status.success() {
            return Err(format!(
                "HTTPS source fetch failed ({status}); use a direct URL or local package"
            ));
        }
        Ok(bytes)
    } else {
        if source.contains("://") {
            return Err("use a direct HTTPS URL or a local package file".into());
        }
        if !fs::symlink_metadata(source).is_ok_and(|m| m.is_file()) {
            return Err("expected a regular local source package file".into());
        }
        bounded(fs::File::open(source).map_err(|e| format!("cannot open source package: {e}"))?)
    }
}

fn write_image(dir: &Path, image: Image<'_>) -> std::io::Result<()> {
    fs::File::create_new(dir.join(MANIFEST))?.write_all(image.manifest.as_bytes())?;
    for (module, text) in image.modules {
        // Module components have been validated as identifiers, never paths.
        let mut path = dir.join("src");
        path.extend(module.split('.'));
        path.set_extension("th");
        fs::create_dir_all(path.parent().unwrap())?;
        fs::File::create_new(path)?.write_all(text.as_bytes())?;
    }
    Ok(())
}

pub fn fetch(id: &str, source: &str, pin: &str) -> Result<(), String> {
    let (name, version) = versioned(id)?;
    let pin = pin.strip_prefix("sha256:").unwrap_or(pin);
    if pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("supply a trusted SHA-256 pin (64 hex digits)".into());
    }
    let root = find_root(&std::env::current_dir().map_err(|e| e.to_string())?)?;
    spec(&root)?;
    let bytes = obtain(source)?;
    if !sha256::digest(&bytes).eq_ignore_ascii_case(pin) {
        return Err("source package SHA-256 mismatch; nothing installed".into());
    }
    let image = decode(&bytes, name, version)?;
    let vendor = directory(root.join("vendor"))?;
    let leaf = format!("{name}-{}", version.replace('.', "-"));
    let dest = vendor.join(&leaf);
    match fs::symlink_metadata(&dest) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        _ => return Err(format!("refusing to replace vendor/{leaf}")),
    }
    let staging = vendor.join(format!(".thorn-fetch-{}", std::process::id()));
    fs::create_dir(&staging).map_err(|e| format!("cannot stage source package: {e}"))?;
    if let Err(e) = write_image(&staging, image).and_then(|_| fs::rename(&staging, &dest)) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("cannot install vendor/{leaf}: {e}"));
    }
    println!("installed {id} in vendor/{leaf}; manifest and lock unchanged");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_canonical_complete_images() {
        let mut image = Vec::new();
        record(
            &mut image,
            "[package]\nname=\"pace\"\nversion=\"1.0.0\"\nedition=\"v1\"\n",
        );
        record(&mut image, "lib");
        record(&mut image, "id(n:int)=n\n");
        let valid = |bytes: &[u8]| decode(bytes, "pace", "1.0.0").is_ok();
        assert!(valid(&image));
        for n in 0..image.len() {
            assert!(!valid(&image[..n]));
        }
        for name in ["lib", "before", "x.", "y.aux", "x.WRONG", "x..y", "x.z-1"] {
            let mut bad = image.clone();
            record(&mut bad, name);
            record(&mut bad, "id(n:int)=n\n");
            assert!(!valid(&bad));
        }
        assert!(bounded(std::io::repeat(0)).is_err());
    }
}
