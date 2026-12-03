//! The package graph (`docs/decisions.md`, "Dependencies of dependencies
//! (K4)", points 1, 5, 7, 9 and 11).
//!
//! [`resolve`] reads the root's `aye.toml`, then breadth-first the
//! `aye.toml` of every package it reaches, each package's keys in sorted
//! order. A package is its canonical directory (`std::fs::canonicalize`),
//! so two keys that reach one directory, by different relative paths or
//! through a symbolic link, are one package (a diamond). Each package gets
//! one chain: the keys from the root to it joined by `.`, the shortest, and
//! among the shortest the first in segment-by-segment order (the order of
//! the breadth-first walk). A cycle of packages, a path back to the root's
//! own directory included, is E0130 at the `[deps]` line that closes it.
//!
//! URL dependencies are recorded as [`To::Url`], not fetched yet (P4.S4).
//! Errors carry spans whose `file` is an index into [`Graph::files`]; the
//! caller registers those files and moves the spans to its own ids.

use crate::codes::*;
use crate::diag::{Error, Span};
use crate::manifest::{self, LockEntry, ManifestFile, Source};
use std::collections::VecDeque;
use std::path::{Component, Path, PathBuf};

/// What a key of a package names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum To {
    /// A package of the graph (an index into [`Graph::packages`]).
    Package(usize),
    /// A URL dependency, not resolved yet (P4.S4 fetches it).
    Url(String),
    /// A dependency that could not be had; the error is in [`Graph::errors`].
    Broken,
}

/// One `[deps]` line of a package.
#[derive(Debug, Clone)]
pub struct Key {
    pub name: String,
    pub to: To,
    /// The path or URL as written.
    pub source: String,
    /// The line in the package's manifest (`file` is an index into
    /// [`Graph::files`]).
    pub span: Span,
}

#[derive(Debug)]
pub struct Package {
    /// The canonical directory: what the package is.
    pub id: PathBuf,
    /// The keys from the root, joined by `.`; empty for the root.
    pub chain: String,
    /// The top directory as first reached (lexical, for file names).
    pub dir: PathBuf,
    /// Its `[deps]`, sorted by name.
    pub keys: Vec<Key>,
    /// Its `aye.toml` (an index into [`Graph::files`]), if it has one.
    pub manifest: Option<usize>,
}

impl Package {
    /// The package that `key` names, if it is one of the graph.
    pub fn dep(&self, key: &str) -> Option<&To> {
        self.keys.iter().find(|k| k.name == key).map(|k| &k.to)
    }
}

pub struct Graph {
    /// The packages, the root first, in breadth-first order.
    pub packages: Vec<Package>,
    /// The manifest files read, the root's first; the caller registers
    /// them as aux files.
    pub files: Vec<ManifestFile>,
    pub errors: Vec<Error>,
    /// The lock entries to write (URL packages; empty until P4.S4).
    pub lock: Vec<LockEntry>,
}

impl Graph {
    /// The package whose chain is `chain` (`""` is the root).
    pub fn by_chain(&self, chain: &str) -> Option<usize> {
        self.packages.iter().position(|p| p.chain == chain)
    }
}

/// The package graph of the root whose manifest is `root`. `cache` is the
/// cache directory for URL packages (unused until P4.S4).
pub fn resolve(root: ManifestFile, cache: Option<&Path>) -> Graph {
    let _ = cache;
    let dir = if root.dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        root.dir.clone()
    };
    let mut g = Graph {
        packages: vec![Package {
            id: std::fs::canonicalize(&dir).unwrap_or_else(|_| normalize(&dir)),
            chain: String::new(),
            dir,
            keys: Vec::new(),
            manifest: Some(0),
        }],
        files: vec![root],
        errors: Vec::new(),
        lock: Vec::new(),
    };
    let mut root_name = "app".to_string();
    let mut queue = VecDeque::from([0]);
    while let Some(i) = queue.pop_front() {
        let Some(fi) = g.packages[i].manifest else {
            continue;
        };
        let at = |mut e: Error| {
            e.span.file = fi as u16;
            e
        };
        let mf = match manifest::parse(&g.files[fi].file.text) {
            Ok(m) => m,
            Err(errs) => {
                g.errors.extend(errs.into_iter().map(at));
                continue;
            }
        };
        if i == 0 {
            root_name = mf.name.clone();
        }
        let mdir = g.files[fi].dir.clone();
        let mut deps = mf.deps;
        deps.sort_by(|a, b| a.key.cmp(&b.key));
        let mut keys = Vec::new();
        for d in deps {
            let key = d.key;
            let mut span = d.span;
            span.file = fi as u16;
            let bad = key == "std" || crate::lexer::is_keyword(&key) || !manifest::is_ident(&key);
            if bad {
                let why = if key == "std" {
                    "is the embedded standard library"
                } else {
                    "is not an identifier an `import` can name"
                };
                let msg = format!("the dependency key `{key}` {why}; rename the key");
                g.errors.push(Error::new(E0120, span, msg));
            }
            let (source, to) = match d.source {
                Source::Url(url) if bad => (url, To::Broken),
                Source::Path(p) if bad => (p, To::Broken),
                Source::Url(url) => (url.clone(), To::Url(url)),
                Source::Path(p) => {
                    let chain = if g.packages[i].chain.is_empty() {
                        key.clone()
                    } else {
                        format!("{}.{key}", g.packages[i].chain)
                    };
                    let to = path_dep(&mut g, &mut queue, &mdir, &p, &key, chain, span);
                    (p, to)
                }
            };
            keys.push(Key {
                name: key,
                to,
                source,
                span,
            });
        }
        g.packages[i].keys = keys;
    }
    cycles(&mut g, &root_name);
    g
}

/// The package of the path dependency `key = { path = p }` in the
/// manifest in `mdir`: a known one, or a new one named `chain` and queued.
fn path_dep(
    g: &mut Graph,
    queue: &mut VecDeque<usize>,
    mdir: &Path,
    p: &str,
    key: &str,
    chain: String,
    span: Span,
) -> To {
    let dir = normalize(&mdir.join(p));
    let id = match std::fs::canonicalize(&dir) {
        Ok(id) if id.is_dir() => id,
        _ => {
            let msg = format!(
                "dependency `{key}`: the path `{p}` is not a directory (looked for {})",
                dir.display()
            );
            g.errors.push(Error::new(E0121, span, msg));
            return To::Broken;
        }
    };
    if let Some(n) = g.packages.iter().position(|q| q.id == id) {
        return To::Package(n);
    }
    let manifest = match ManifestFile::read(&dir) {
        Err(msg) => {
            g.errors.push(Error::new(E0121, span, msg));
            return To::Broken;
        }
        Ok(None) => None,
        Ok(Some(m)) => {
            g.files.push(m);
            Some(g.files.len() - 1)
        }
    };
    g.packages.push(Package {
        id,
        chain,
        dir,
        keys: Vec::new(),
        manifest,
    });
    queue.push_back(g.packages.len() - 1);
    To::Package(g.packages.len() - 1)
}

/// Report each cycle of packages (E0130), depth-first from the root in key
/// order, at the `[deps]` line that closes it.
fn cycles(g: &mut Graph, root_name: &str) {
    // 0: not seen, 1: on the path, 2: done.
    let mut state = vec![0u8; g.packages.len()];
    // The path from the root: (package, index of the key followed next).
    let mut path: Vec<(usize, usize)> = vec![(0, 0)];
    state[0] = 1;
    let mut errors = Vec::new();
    while let Some(&(p, k)) = path.last() {
        let Some(key) = g.packages[p].keys.get(k) else {
            state[p] = 2;
            path.pop();
            continue;
        };
        path.last_mut().unwrap().1 += 1;
        let To::Package(q) = key.to else {
            continue;
        };
        match state[q] {
            0 => {
                state[q] = 1;
                path.push((q, 0));
            }
            1 => {
                let name = |n: usize| {
                    if n == 0 {
                        format!("`{root_name}`")
                    } else {
                        format!("`{}`", g.packages[n].chain)
                    }
                };
                let mut text = name(0);
                for w in path.windows(2) {
                    let (from, k) = w[0];
                    let via = &g.packages[from].keys[k - 1];
                    text.push_str(&format!(" -> {} (path {})", name(w[1].0), via.source));
                }
                text.push_str(&format!(" -> {}", name(q)));
                let msg = format!("packages form a cycle: {text}");
                errors.push(Error::new(E0130, key.span, msg));
            }
            _ => {}
        }
    }
    g.errors.extend(errors);
}

/// `path` with `.` and `a/..` removed lexically; follows no symbolic link
/// (the "looked for" text of E0121).
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir
                if out
                    .components()
                    .next_back()
                    .is_some_and(|l| matches!(l, Component::Normal(_))) =>
            {
                out.pop();
            }
            c => out.push(c),
        }
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty directory for the test `name`.
    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aye-pkg-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Write `text` to `dir/rel`, making its directories.
    fn put(dir: &Path, rel: &str, text: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn manifest(name: &str, deps: &[(&str, &str)]) -> String {
        let mut s = format!("name = \"{name}\"\n\n[deps]\n");
        for (k, p) in deps {
            s.push_str(&format!("{k} = {{ path = \"{p}\" }}\n"));
        }
        s
    }

    fn graph(root: &Path) -> Graph {
        resolve(ManifestFile::read(root).unwrap().unwrap(), None)
    }

    fn chains(g: &Graph) -> Vec<&str> {
        g.packages.iter().map(|p| p.chain.as_str()).collect()
    }

    fn msgs(g: &Graph) -> Vec<String> {
        g.errors
            .iter()
            .map(|e| format!("{} {}:{} {}", e.code, e.span.line, e.span.col, e.msg))
            .collect()
    }

    #[test]
    fn chain_of_three() {
        let d = tmp("chain");
        put(&d, "app/aye.toml", &manifest("app", &[("a", "../a")]));
        put(&d, "a/aye.toml", &manifest("a", &[("b", "../b")]));
        put(&d, "b/b.aye", "pub fn two() i64 {\n    return 2\n}\n");
        let g = graph(&d.join("app"));
        assert!(g.errors.is_empty(), "{:?}", msgs(&g));
        assert_eq!(chains(&g), ["", "a", "a.b"]);
        let b = &g.packages[2];
        assert_eq!(b.id, std::fs::canonicalize(d.join("b")).unwrap());
        assert_eq!(b.manifest, None);
        assert!(b.keys.is_empty());
        assert_eq!(g.packages[0].dep("a"), Some(&To::Package(1)));
        assert_eq!(g.packages[1].dep("b"), Some(&To::Package(2)));
        assert_eq!(g.packages[1].keys[0].source, "../b");
        assert_eq!(g.files.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// `app` -> `a`, `c`; `a` -> `d` by `../d`, `c` -> `d` through a
    /// symbolic link; the `[deps]` lines of `app` in the order given.
    fn diamond(name: &str, app_deps: &[(&str, &str)]) -> (PathBuf, Graph) {
        let d = tmp(name);
        put(&d, "app/aye.toml", &manifest("app", app_deps));
        put(&d, "a/aye.toml", &manifest("a", &[("d", "../d")]));
        put(&d, "c/aye.toml", &manifest("c", &[("d", "../links/d")]));
        put(&d, "d/d.aye", "pub fn four() i64 {\n    return 4\n}\n");
        std::fs::create_dir_all(d.join("links")).unwrap();
        std::os::unix::fs::symlink("../d", d.join("links/d")).unwrap();
        let g = graph(&d.join("app"));
        (d, g)
    }

    #[test]
    fn diamond_is_one_package() {
        let (d, g) = diamond("diamond", &[("a", "../a"), ("c", "../c")]);
        assert!(g.errors.is_empty(), "{:?}", msgs(&g));
        assert_eq!(chains(&g), ["", "a", "c", "a.d"]);
        let a = g.by_chain("a").unwrap();
        let c = g.by_chain("c").unwrap();
        let shared = g.by_chain("a.d").unwrap();
        assert_eq!(g.packages[a].dep("d"), Some(&To::Package(shared)));
        assert_eq!(g.packages[c].dep("d"), Some(&To::Package(shared)));
        assert_eq!(
            g.packages[shared].id,
            std::fs::canonicalize(d.join("d")).unwrap()
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn chains_do_not_depend_on_the_order_of_lines() {
        let (d, g) = diamond("order", &[("c", "../c"), ("a", "../a")]);
        assert!(g.errors.is_empty(), "{:?}", msgs(&g));
        assert_eq!(chains(&g), ["", "a", "c", "a.d"]);
        let names: Vec<&str> = g.packages[0].keys.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, ["a", "c"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_cycle_is_e0130_at_the_line_that_closes_it() {
        let d = tmp("cycle");
        put(&d, "app/aye.toml", &manifest("app", &[("a", "../a")]));
        put(&d, "a/aye.toml", &manifest("a", &[("b", "../b")]));
        put(&d, "b/aye.toml", &manifest("b", &[("a", "../a")]));
        let g = graph(&d.join("app"));
        assert_eq!(
            msgs(&g),
            [
                "E0130 4:1 packages form a cycle: `app` -> `a` (path ../a) -> `a.b` (path ../b) -> `a`"
            ]
        );
        let file = &g.files[g.errors[0].span.file as usize];
        assert_eq!(
            std::fs::canonicalize(&file.dir).unwrap(),
            std::fs::canonicalize(d.join("b")).unwrap()
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_path_back_to_the_root_is_a_cycle() {
        let d = tmp("back");
        put(&d, "app/aye.toml", &manifest("app", &[("a", "../a")]));
        put(
            &d,
            "a/aye.toml",
            &manifest("a", &[("up", "../app"), ("me", ".")]),
        );
        let g = graph(&d.join("app"));
        assert_eq!(
            msgs(&g),
            [
                "E0130 5:1 packages form a cycle: `app` -> `a` (path ../a) -> `a`",
                "E0130 4:1 packages form a cycle: `app` -> `a` (path ../a) -> `app`",
            ]
        );
        for e in &g.errors {
            assert_eq!(g.files[e.span.file as usize].dir, d.join("a"));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_path_is_e0121_and_a_url_is_left_unresolved() {
        let d = tmp("missing");
        put(
            &d,
            "app/aye.toml",
            "name = \"app\"\n\n[deps]\nlib = { url = \"https://example.com/lib.tar.gz\" }\nno = { path = \"../no\" }\n",
        );
        let g = graph(&d.join("app"));
        let looked = normalize(&d.join("app/../no"));
        assert_eq!(
            msgs(&g),
            [format!(
                "E0121 5:1 dependency `no`: the path `../no` is not a directory (looked for {})",
                looked.display()
            )]
        );
        assert_eq!(
            g.packages[0].dep("lib"),
            Some(&To::Url("https://example.com/lib.tar.gz".to_string()))
        );
        assert_eq!(g.packages[0].dep("no"), Some(&To::Broken));
        assert_eq!(g.packages.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_bad_key_or_manifest_is_reported_in_its_file() {
        let d = tmp("bad");
        put(
            &d,
            "app/aye.toml",
            &manifest("app", &[("std", "../a"), ("a", "../a")]),
        );
        put(&d, "a/aye.toml", "name = \"a\"\n[oops]\n");
        let g = graph(&d.join("app"));
        let m = msgs(&g);
        assert_eq!(m.len(), 2, "{m:?}");
        assert!(
            m[0].starts_with("E0120 4:1 the dependency key `std`"),
            "{m:?}"
        );
        assert!(m[1].starts_with("E0119 2:2 "), "{m:?}");
        assert_eq!(g.errors[0].span.file, 0);
        assert_eq!(g.errors[1].span.file, 1);
        assert_eq!(chains(&g), ["", "a"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
