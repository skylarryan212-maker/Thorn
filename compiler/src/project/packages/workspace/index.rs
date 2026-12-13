//! A publisher signs the name, key, version list, archive digests and
//! dependency constraints together. Never acquire trust from the index.
use super::*;
use std::process::Stdio;

const LIMIT: usize = 1024 * 1024;
const MAX_VERSIONS: usize = 128;
// DER SubjectPublicKeyInfo prefix for Ed25519 (RFC 8410 sections 3, 10.1).
const ED25519: &[u8] = &[0x30, 0x2a, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 3, 0x21, 0];

fn bytes(s: &str, n: usize) -> Result<Vec<u8>, String> {
    if s.len() != n * 2
        || !s
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err(format!("expected {} lowercase hex digits", 2 * n));
    }
    (0..n)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn hex(data: &[u8]) -> String {
    let mut s = String::new();
    for b in data {
        write!(s, "{b:02x}").unwrap();
    }
    s
}

fn openssl(cmd: &str) -> Command {
    let mut c = Command::new("openssl");
    c.arg(cmd).stdin(Stdio::null());
    c
}

fn run(c: &mut Command, purpose: &str) -> Result<Vec<u8>, String> {
    let output = c
        .output()
        .map_err(|e| format!("{purpose} requires openssl 3 on PATH: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{purpose} failed (requires OpenSSL 3 and an Ed25519 key)"
        ));
    }
    Ok(output.stdout)
}

fn signed_data(body: &[u8], dir: &Path) -> Result<Command, String> {
    let path = dir.join("metadata");
    fs::write(&path, body).map_err(io)?;
    let mut cmd = openssl("pkeyutl");
    cmd.args(["-rawin", "-in"]).arg(path);
    Ok(cmd)
}

fn verify(body: &[u8], key: &str, sig: &str, dir: &Path) -> Result<(), String> {
    let pk = dir.join("public.der");
    let signature = dir.join("signature");
    fs::write(&pk, [ED25519, &bytes(key, 32)?].concat()).map_err(io)?;
    fs::write(&signature, bytes(sig, 64)?).map_err(io)?;
    run(
        signed_data(body, dir)?
            .args(["-verify", "-pubin", "-keyform", "DER", "-inkey"])
            .arg(pk)
            .arg("-sigfile")
            .arg(signature),
        "publisher signature verification",
    )?;
    Ok(())
}

pub(super) struct Release {
    pub sha: String,
    pub deps: Deps,
}

pub(super) struct Index {
    pub versions: BTreeMap<Version, Release>,
    pub raw: Vec<u8>,
}

fn header(name: &str, key: &str) -> String {
    format!("thorn-releases-v1 {name} {key}\n")
}

impl Index {
    pub(super) fn read(raw: Vec<u8>, name: &str, key: &str, dir: &Path) -> Result<Self, String> {
        if raw.len() > LIMIT {
            return Err("release index exceeds 1 MiB".into());
        }
        let source = std::str::from_utf8(&raw).map_err(|_| "invalid release index encoding")?;
        let Some((body, sig)) = source.rsplit_once("ed25519 ") else {
            return Err("missing signed release index".into());
        };
        let records = body
            .strip_prefix(&header(name, key))
            .ok_or_else(|| format!("publisher key or name mismatch for {name}"))?;
        if !body.ends_with('\n') {
            return Err("incomplete release index".into());
        }
        verify(
            body.as_bytes(),
            key,
            sig.strip_suffix('\n')
                .ok_or("incomplete publisher signature")?,
            dir,
        )?;
        let mut versions = BTreeMap::new();
        for line in records.lines() {
            let mut fields = line.split(' ');
            let v = Version::parse(fields.next().unwrap_or(""))?;
            let sha = fields
                .next()
                .filter(|s| digest(s))
                .ok_or("missing release SHA-256")?
                .to_string();
            let mut deps = Deps::new();
            for field in fields {
                let (n, req) = field.split_once('@').ok_or("invalid release dependency")?;
                if deps.insert(n.to_string(), req.to_string()).is_some() {
                    return Err("duplicate release dependency".into());
                }
            }
            resolve::validate(&deps)?;
            if versions.len() >= MAX_VERSIONS
                || versions
                    .last_key_value()
                    .is_some_and(|(&last, _)| last >= v)
            {
                return Err("expected at most 128 distinct sorted releases per package".into());
            }
            versions.insert(v, Release { sha, deps });
        }
        if versions.is_empty() {
            return Err("empty release index".into());
        }
        Ok(Self { versions, raw })
    }
}

pub(super) fn publish(out: &Path, private: &Path, dir: &Path) -> Result<(), String> {
    let root = find_root(&std::env::current_dir().map_err(io)?)?;
    let (image, archive) = image::pack(&root)?;
    let name = &image.meta.name;
    let v = Version::parse(&image.meta.version)?;
    let der = run(
        openssl("pkey")
            .args(["-passin", "pass:", "-pubout", "-outform", "DER", "-in"])
            .arg(private),
        "reading local release key",
    )?;
    let key = hex(der
        .strip_prefix(ED25519)
        .filter(|k| k.len() == 32)
        .ok_or("expected an Ed25519 release key")?);
    let out = directory(out.to_owned())?;
    let _guard = Lock::take(&out)?;
    let pointer = out.join(format!("{name}.index"));
    let mut versions = match existing(&pointer)? {
        Some(raw) => Index::read(raw, name, &key, dir)?.versions,
        None => BTreeMap::new(),
    };
    let sha = sha256::digest(&archive);
    if versions
        .insert(
            v,
            Release {
                sha: sha.clone(),
                deps: image.meta.deps,
            },
        )
        .is_some()
    {
        return Err(format!("refusing to replace {name}@{v}"));
    }
    let mut body = header(name, &key);
    for (version, r) in versions {
        write!(body, "{version} {}", r.sha).unwrap();
        for (dep, req) in r.deps {
            write!(body, " {dep}@{req}").unwrap();
        }
        body.push('\n');
    }
    let sig = run(
        signed_data(body.as_bytes(), dir)?
            .args(["-sign", "-passin", "pass:", "-inkey"])
            .arg(private),
        "signing local release index",
    )?;
    writeln!(body, "ed25519 {}", hex(&sig)).unwrap();
    let index = Index::read(body.into_bytes(), name, &key, dir)?;
    // Stage immutable assets first. Only the final atomic rename advertises
    // the new version; interrupted publication can be retried.
    retain(&out.join(format!("{sha}.threl")), &archive)?;
    retain(
        &out.join(format!("{}.thidx", sha256::digest(&index.raw))),
        &index.raw,
    )?;
    replace_bytes(&pointer, &index.raw)?;
    println!(
        "staged {name}@{v} sha256:{sha}\npublisher {name} {key} {}",
        out.display()
    );
    Ok(())
}
