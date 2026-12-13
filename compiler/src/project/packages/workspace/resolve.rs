//! One version per name across *all* members, including their transitive
//! dependencies. Search order is canonical, never publisher or filesystem order.
use super::*;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Version([u32; 3]);

impl Version {
    pub(super) fn parse(v: &str) -> Result<Self, String> {
        if !valid_version(v) {
            return Err(format!("expected MAJOR.MINOR.PATCH, got {v:?}"));
        }
        let mut n = v.split('.').map(|v| v.parse().unwrap());
        Ok(Self([
            n.next().unwrap(),
            n.next().unwrap(),
            n.next().unwrap(),
        ]))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}

fn accepts(req: &str, actual: Version) -> Result<bool, String> {
    let Some((kind, version)) = req
        .split_at_checked(1)
        .filter(|(k, _)| matches!(*k, "=" | "^"))
    else {
        return Err(format!("expected =1.2.3 or ^1.2.3, not {req:?}"));
    };
    let min = Version::parse(version)?;
    // A caret permits updates to the right of the first nonzero component.
    let first = min.0.iter().position(|&x| x != 0).unwrap_or(2);
    Ok(min == actual || (kind == "^" && actual > min && min.0[..=first] == actual.0[..=first]))
}

pub(super) type Deps = BTreeMap<String, String>;
pub(super) type Selected = BTreeMap<String, Version>;

pub(super) fn validate(deps: &Deps) -> Result<(), String> {
    if deps.len() > MAX_PACKAGES {
        return Err("too many dependencies".into());
    }
    for (n, req) in deps {
        if !portable(n) {
            return Err(format!("invalid dependency name {n}"));
        }
        accepts(req, Version([0; 3])).map_err(|e| format!("{n}: {e}"))?;
    }
    Ok(())
}

struct Choice {
    name: String,
    versions: Vec<Version>,
}

// A partial assignment can be inconsistent even when each package separately
// has a match. Backtrack on version conflicts (not fetch or signature errors).
fn inspect(
    members: &Members,
    indexes: &Indexes,
    chosen: &Selected,
) -> Result<Option<Choice>, String> {
    let mut missing = None;
    let mut edges = BTreeMap::new();
    for (name, m) in members {
        edges.insert(name, &m.deps);
    }
    for (n, v) in chosen {
        edges.insert(
            n,
            &indexes
                .get(n)
                .and_then(|i| i.versions.get(v))
                .ok_or_else(|| format!("missing signed release of {n}@{v}"))?
                .deps,
        );
    }
    for (owner, deps) in &edges {
        for (name, req) in *deps {
            if chosen.contains_key(*owner) && members.contains_key(name) {
                return Err(format!("release {owner} cannot substitute workspace member {name} for a published dependency"));
            }
            let Some(v) = members
                .get(name)
                .map(|m| Version::parse(&m.version))
                .transpose()?
                .or_else(|| chosen.get(name).copied())
            else {
                if !indexes.contains_key(name) {
                    return Err(format!(
                        "no trusted publisher for {name}, required by {owner}"
                    ));
                }
                missing.get_or_insert_with(|| name.clone());
                continue;
            };
            if !accepts(req, v)? {
                return Err(format!("{owner} requires {name} {req}, not {v}"));
            }
        }
    }
    // Never spend a search state on a release already excluded by the graph.
    // Otherwise the final, irrelevant candidate can hide a transitive conflict.
    let mut versions = Vec::new();
    if let Some(name) = &missing {
        'version: for &v in indexes[name].versions.keys().rev() {
            for req in edges.values().filter_map(|deps| deps.get(name)) {
                if !accepts(req, v)? {
                    continue 'version;
                }
            }
            versions.push(v);
        }
        if versions.is_empty() {
            let reasons = edges
                .iter()
                .filter_map(|(owner, deps)| {
                    deps.get(name)
                        .map(|req| format!("{owner} requires {name} {req}"))
                })
                .collect::<Vec<_>>();
            return Err(format!("no matching release: {}", reasons.join("; ")));
        }
    }
    // Topological elimination also covers cycles crossing member boundaries.
    while !edges.is_empty() {
        let Some(&leaf) = edges
            .keys()
            .find(|k| edges[*k].keys().all(|n| !edges.contains_key(n)))
        else {
            return Err(format!("cycle involving {}", edges.keys().next().unwrap()));
        };
        edges.remove(leaf);
    }
    Ok(missing.map(|name| Choice { name, versions }))
}

pub(super) fn solve(members: &Members, indexes: &Indexes) -> Result<Selected, String> {
    fn search(
        members: &Members,
        indexes: &Indexes,
        chosen: &mut Selected,
        budget: &mut usize,
    ) -> Result<(), String> {
        *budget -= 1;
        let Some(Choice { name, versions }) = inspect(members, indexes, chosen)? else {
            return Ok(());
        };
        let mut reason = String::new();
        for v in versions {
            if *budget == 0 {
                reason = "version search limit reached; use narrower constraints".into();
                break;
            }
            chosen.insert(name.clone(), v);
            match search(members, indexes, chosen, budget) {
                Ok(()) => return Ok(()),
                Err(e) => reason = e,
            }
        }
        chosen.remove(&name);
        Err(reason)
    }
    let mut chosen = Selected::new();
    search(members, indexes, &mut chosen, &mut 4096)
        .map_err(|e| format!("workspace resolution failed: {e}"))?;
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compatible_releases() {
        for (req, yes, no) in [
            ("^1.2.3", "1.10.0", "2.0.0"),
            ("^0.1.3", "0.1.10", "0.2.0"),
            ("^0.0.3", "0.0.3", "0.0.4"),
            ("^0.0.0", "0.0.0", "0.0.1"),
            ("=2.3.4", "2.3.4", "2.3.5"),
            ("^1.9.0", "1.10.0", "1.8.9"),
        ] {
            assert!(accepts(req, Version::parse(yes).unwrap()).unwrap());
            assert!(!accepts(req, Version::parse(no).unwrap()).unwrap());
        }
        for req in [
            "",
            "^1.0",
            "^1.0.01",
            "1.0.0",
            "src",
            "~1.2.3",
            "^4294967296.0.0",
        ] {
            assert!(accepts(req, Version([1, 0, 0])).is_err());
        }
    }
}
