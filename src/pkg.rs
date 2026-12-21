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
//! A URL dependency is fetched here (`fetch::fetch`), at any depth, with
//! the hash that the root's `aye.lock` pins for its URL (point 8: lines are
//! matched by URL alone, never by name), and its package is the archive's
//! directory in the cache. Two manifests that name one URL reach one
//! package. [`Graph::lock`] is one entry per URL reached, named by the
//! package's chain with `-` for `.` (`web-json`); a dependency's own
//! `aye.lock` is never read.
//!
//! A package reached by URL starts an archive's tree (its directory in the
//! cache), and a path package reached from inside a tree belongs to that
//! tree. A `path` named in a package of a tree must stay inside it (point
//! 10): an absolute path, or one whose canonical directory (or, when it
//! does not exist, its lexical one) is outside the tree, is E0129 at that
//! line, since no hash pins those bytes. A path package of the developer's
//! own tree is not confined (point 11).
//!
//! Errors carry spans whose `file` is an index into [`Graph::files`]; the
//! caller registers those files and moves the spans to its own ids.

use crate::codes::*;
use crate::diag::{Error, Span};
use crate::fetch;
use crate::manifest::{self, LockEntry, ManifestFile, Source};
use crate::module::SourceFile;
use std::collections::{HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// What a key of a package names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum To {
    /// A package of the graph (an index into [`Graph::packages`]).
    Package(usize),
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
    /// Is `source` a URL (else a path)?
    pub url: bool,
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
    /// The URL package whose archive's tree it is in (itself for a URL
    /// package); `None` for the developer's own tree.
    pub tree: Option<usize>,
    /// True if this package (or its enclosing archive) came from an `https://`
    /// URL; such packages may not depend on local `file://` URLs.
    pub remote: bool,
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
    /// The lock entries of the URL packages reached, one per URL, named by
    /// chain (`web-json`). The caller writes them only when `errors` is
    /// empty (the whole graph was had).
    pub lock: Vec<LockEntry>,
}

impl Graph {
    /// The package whose chain is `chain` (`""` is the root).
    pub fn by_chain(&self, chain: &str) -> Option<usize> {
        self.packages.iter().position(|p| p.chain == chain)
    }
}

/// How URL dependencies are had.
struct Urls<'a> {
    /// The cache directory; `None`: there is none (E0121 for a URL).
    cache: Option<&'a Path>,
    /// The entries of the root's `aye.lock`; `None`: it could not be read
    /// (already reported), so no URL is fetched.
    locked: Option<&'a [LockEntry]>,
    /// The URLs reached so far, with their package (`None`: failed).
    seen: HashMap<String, Option<usize>>,
}

/// The package graph of the root whose manifest is `root`. `cache` is the
/// cache directory for URL packages (`None`: there is none); `locked` is
/// the root's `aye.lock` (`None` when it could not be read: its error is
/// the caller's, and URL dependencies are then left [`To::Broken`]).
pub fn resolve(root: ManifestFile, cache: Option<&Path>, locked: Option<&[LockEntry]>) -> Graph {
    let mut urls = Urls {
        cache,
        locked,
        seen: HashMap::new(),
    };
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
            tree: None,
            remote: false,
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
            let chain = if g.packages[i].chain.is_empty() {
                key.clone()
            } else {
                format!("{}.{key}", g.packages[i].chain)
            };
            let (source, url, to) = match d.source {
                Source::Url(url) if bad => (url, true, To::Broken),
                Source::Path(p) if bad => (p, false, To::Broken),
                Source::Url(url) => {
                    if g.packages[i].remote && url.starts_with("file://") {
                        let msg = format!(
                            "dependency `{chain}`: a package fetched over `https://` may not depend on a local `file://` URL (`{url}`)"
                        );
                        g.errors.push(Error::new(E0129, span, msg));
                        (url, true, To::Broken)
                    } else {
                        let to = url_dep(&mut g, &mut queue, &mut urls, &url, chain, span);
                        (url, true, to)
                    }
                }
                Source::Path(p) => {
                    let tree = g.packages[i].tree;
                    let to = path_dep(&mut g, &mut queue, &mdir, tree, &p, chain, span);
                    (p, false, to)
                }
            };
            keys.push(Key {
                name: key,
                to,
                source,
                url,
                span,
            });
        }
        g.packages[i].keys = keys;
    }
    enforce_remote(&mut g);
    cycles(&mut g, &root_name);
    g
}

/// Propagate `remote` across any package reached via an `https://` URL (and
/// every vendored path package in its archive tree) and reject any `file://`
/// dependency from a remote package with E0129, independent of traversal order.
fn enforce_remote(g: &mut Graph) {
    loop {
        let mut changed = false;
        for i in 0..g.packages.len() {
            if let Some(t) = g.packages[i].tree
                && g.packages[t].remote
                && !g.packages[i].remote
            {
                g.packages[i].remote = true;
                changed = true;
            }
            for k in 0..g.packages[i].keys.len() {
                let key = &g.packages[i].keys[k];
                if key.url
                    && key.source.starts_with("https://")
                    && let To::Package(q) = key.to
                    && !g.packages[q].remote
                {
                    g.packages[q].remote = true;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for i in 0..g.packages.len() {
        if !g.packages[i].remote {
            continue;
        }
        let pkg_chain = g.packages[i].chain.clone();
        for k in &mut g.packages[i].keys {
            if k.url && k.source.starts_with("file://") {
                k.to = To::Broken;
                let already = g.errors.iter().any(|e| e.code == E0129 && e.span == k.span);
                if !already {
                    let chain = if pkg_chain.is_empty() {
                        k.name.clone()
                    } else {
                        format!("{pkg_chain}.{}", k.name)
                    };
                    let msg = format!(
                        "dependency `{chain}`: a package fetched over `https://` may not depend on a local `file://` URL (`{}`)",
                        k.source
                    );
                    g.errors.push(Error::new(E0129, k.span, msg));
                }
            }
        }
    }
}

/// The package of the path dependency `path = p`, reached by `chain`, in
/// the manifest in `mdir` of a package in the archive's tree `tree` (if
/// any): a known one, or a new one named `chain` and queued.
fn path_dep(
    g: &mut Graph,
    queue: &mut VecDeque<usize>,
    mdir: &Path,
    tree: Option<usize>,
    p: &str,
    chain: String,
    span: Span,
) -> To {
    let dir = normalize(&mdir.join(p));
    let canonical = std::fs::canonicalize(&dir);
    if let Some(t) = tree {
        let top = &g.packages[t];
        let why = if Path::new(p).is_absolute() {
            Some("is absolute".to_string())
        } else {
            let inside = match &canonical {
                Ok(id) => id.starts_with(&top.id),
                Err(_) => dir.starts_with(normalize(&top.dir)),
            };
            (!inside).then(|| format!("leads outside the archive of `{}`", top.chain))
        };
        if let Some(why) = why {
            let msg = format!(
                "dependency `{chain}`: the path `{p}` {why}; a package from an archive may name only paths inside that archive, whose hash pins their bytes"
            );
            g.errors.push(Error::new(E0129, span, msg));
            return To::Broken;
        }
    }
    let id = match canonical {
        Ok(id) if id.is_dir() => id,
        _ => {
            let msg = format!(
                "dependency `{chain}`: the path `{p}` is not a directory (looked for {})",
                dir.display()
            );
            g.errors.push(Error::new(E0121, span, msg));
            return To::Broken;
        }
    };
    let remote = tree.is_some_and(|t| g.packages[t].remote);
    add_package(g, queue, id, dir, chain, tree, remote, span)
}

/// The package of the directory whose canonical form is `id`: a known one,
/// or a new one named `chain` in the archive's tree `tree`, with its
/// `aye.toml` read, and queued.
#[allow(clippy::too_many_arguments)]
fn add_package(
    g: &mut Graph,
    queue: &mut VecDeque<usize>,
    id: PathBuf,
    dir: PathBuf,
    chain: String,
    tree: Option<usize>,
    remote: bool,
    span: Span,
) -> To {
    if let Some(n) = g.packages.iter().position(|q| q.id == id) {
        if remote {
            g.packages[n].remote = true;
        }
        return To::Package(n);
    }
    if let Some(t) = tree {
        let (root, archive_chain) = if t == g.packages.len() {
            (id.as_path(), chain.as_str())
        } else {
            (g.packages[t].id.as_path(), g.packages[t].chain.as_str())
        };
        if manifest::leaves_archive(&dir, root) {
            let msg = format!(
                "dependency `{chain}`: `{}` leads outside the archive of `{archive_chain}`; a package from an archive may use only files inside that archive",
                manifest::FILE
            );
            g.errors.push(Error::new(E0129, span, msg));
            return To::Broken;
        }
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
        tree,
        remote,
    });
    queue.push_back(g.packages.len() - 1);
    To::Package(g.packages.len() - 1)
}

/// The package of the URL dependency `url`, reached by `chain` (its line is
/// `span`): in the cache, downloaded if need be, with the hash the root's
/// lock pins for that URL. A failure is reported once per URL.
fn url_dep(
    g: &mut Graph,
    queue: &mut VecDeque<usize>,
    urls: &mut Urls,
    url: &str,
    chain: String,
    span: Span,
) -> To {
    if let Some(&seen) = urls.seen.get(url) {
        return seen.map_or(To::Broken, To::Package);
    }
    let to = fetch_url(g, queue, urls, url, chain, span);
    let seen = match to {
        To::Package(n) => Some(n),
        To::Broken => None,
    };
    urls.seen.insert(url.to_string(), seen);
    to
}

fn fetch_url(
    g: &mut Graph,
    queue: &mut VecDeque<usize>,
    urls: &Urls,
    url: &str,
    chain: String,
    span: Span,
) -> To {
    let Some(locked) = urls.locked else {
        return To::Broken;
    };
    let Some(cache) = urls.cache else {
        let msg = format!(
            "dependency `{chain}`: there is no cache directory; set AYE_CACHE, XDG_CACHE_HOME or HOME"
        );
        g.errors.push(Error::new(E0121, span, msg));
        return To::Broken;
    };
    let pin = locked.iter().find(|e| e.url == url);
    match fetch::fetch(cache, url, pin.map(|e| e.sha256.as_str())) {
        Ok(got) => {
            g.lock.push(LockEntry {
                key: chain.replace('.', "-"),
                url: url.to_string(),
                sha256: got.sha256,
            });
            let id = std::fs::canonicalize(&got.dir).unwrap_or_else(|_| got.dir.clone());
            // A new URL package starts its own tree.
            let tree = Some(g.packages.len());
            let remote = url.starts_with("https://");
            add_package(g, queue, id, got.dir, chain, tree, remote, span)
        }
        Err(fetch::Fail::Unavailable(why)) => {
            let msg = format!("dependency `{chain}`: {why}");
            g.errors.push(Error::new(E0121, span, msg));
            To::Broken
        }
        Err(fetch::Fail::Mismatch { got }) => {
            let pin = pin.expect("a mismatch needs a pinned hash");
            let msg = format!(
                "dependency `{chain}`: {url} hashes to {got}, but aye.lock pins {}; if the change is intended, delete the line of `{}` in aye.lock and build again",
                pin.sha256, pin.key
            );
            g.errors.push(Error::new(E0122, span, msg));
            To::Broken
        }
    }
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
                    let kind = if via.url { "url" } else { "path" };
                    text.push_str(&format!(" -> {} ({kind} {})", name(w[1].0), via.source));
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

/// The package graph of a root as every command that loads a program has
/// it (O4 (a); `aye doc` of a dependency too, decision 6), with the root's
/// `aye.lock`.
pub struct Rooted {
    /// The packages of [`Graph::packages`]; their keys' spans index `files`.
    pub packages: Vec<Package>,
    /// The files to register, in order: the graph's manifests (the root's
    /// first), then the root's `aye.lock` if it exists.
    pub files: Vec<SourceFile>,
    /// Every error, with spans indexing `files`.
    pub errors: Vec<Error>,
}

/// The locks [`resolve_root`] keeps in place of writing `aye.lock`
/// (`write` false), by the canonical directory of the root: what this
/// process resolved once is not fetched again.
static KEPT: OnceLock<Mutex<HashMap<PathBuf, Vec<LockEntry>>>> = OnceLock::new();

/// The lock [`resolve_root`] keeps for the root whose canonical directory
/// is `id`, if it keeps one: what navigation may use where no `aye.lock`
/// is written, without a download of its own.
pub fn kept(id: &Path) -> Vec<LockEntry> {
    KEPT.get()
        .and_then(|m| m.lock().ok()?.get(id).cloned())
        .unwrap_or_default()
}

/// Read the root's `aye.lock` (only when its manifest `root` parses: O4),
/// [`resolve`] the graph with it and `cache`, and, with `write`, write
/// `aye.lock` from the graph when the whole graph was had (point 8),
/// announcing each new line on stderr; without `write`, keep that lock in
/// [`KEPT`] and use it in place of `aye.lock` the next time; a kept pin
/// that no longer matches (E0122) drops that lock, so the next time
/// resolves afresh. A lock that cannot be read is reported at the top of
/// `aye.toml`, and no URL is fetched then.
pub fn resolve_root(root: ManifestFile, cache: Option<&Path>, write: bool) -> Rooted {
    let dir = root.dir.clone();
    let id = std::fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
    let kept = KEPT.get_or_init(|| Mutex::new(HashMap::new()));
    // `old` is `None` when the lock cannot be read.
    let mut old: Option<Vec<LockEntry>> = Some(Vec::new());
    let mut lock = None;
    let mut lock_errors = Vec::new();
    let mut used_kept = false;
    if manifest::parse(&root.file.text).is_ok() {
        let remembered = if write {
            None
        } else {
            kept.lock().ok().and_then(|m| m.get(&id).cloned())
        };
        if remembered.is_some() {
            used_kept = true;
            old = remembered;
        } else {
            match manifest::read_lock(&dir) {
                Err(msg) => {
                    old = None;
                    lock_errors.push(Error::new(E0119, Span::new(1, 1), msg));
                }
                Ok(None) => {}
                Ok(Some(file)) => {
                    match manifest::parse_lock(&file.text) {
                        Ok(entries) => old = Some(entries.into_iter().map(|(e, _)| e).collect()),
                        Err(errs) => {
                            old = None;
                            lock_errors = errs;
                        }
                    }
                    lock = Some(file);
                }
            }
        }
    }
    let Graph {
        packages,
        files,
        mut errors,
        lock: entries,
    } = resolve(root, cache, old.as_deref());
    let complete = errors.is_empty();
    if used_kept
        && errors.iter().any(|e| e.code == E0122)
        && let Ok(mut m) = kept.lock()
    {
        m.remove(&id);
    }
    let mut files: Vec<SourceFile> = files.into_iter().map(|f| f.file).collect();
    let exists = lock.is_some();
    let lock_id = lock.map_or(0, |f| {
        files.push(f);
        files.len() - 1
    });
    for mut e in lock_errors {
        e.span.file = lock_id as u16;
        errors.push(e);
    }
    if let (Some(old), true) = (old, complete) {
        if write {
            let span = packages[0].keys.first().map_or(Span::new(1, 1), |k| k.span);
            if let Err(msg) = write_lock(&dir, old, entries, exists) {
                errors.push(Error::new(E0121, span, msg));
            }
        } else if let Ok(mut m) = kept.lock() {
            m.insert(id, entries);
        }
    }
    Rooted {
        packages,
        files,
        errors,
    }
}

/// Write `aye.lock` in `dir` with exactly `new` (one line per URL package
/// reached) if that differs from `old`, and announce each new line on
/// stderr. No file is made for a graph without URL packages.
fn write_lock(
    dir: &Path,
    mut old: Vec<LockEntry>,
    mut new: Vec<LockEntry>,
    exists: bool,
) -> Result<(), String> {
    old.sort_by(|a, b| a.key.cmp(&b.key));
    new.sort_by(|a, b| a.key.cmp(&b.key));
    if new == old || new.is_empty() && !exists {
        return Ok(());
    }
    manifest::write_lock(dir, &new)?;
    for e in new.iter().filter(|e| !old.contains(e)) {
        eprintln!("aye.lock: {} sha256 {}", e.key, e.sha256);
    }
    Ok(())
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
        resolve(ManifestFile::read(root).unwrap().unwrap(), None, Some(&[]))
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
    fn a_missing_path_or_a_url_without_a_cache_is_e0121() {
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
            [
                "E0121 4:1 dependency `lib`: there is no cache directory; set AYE_CACHE, XDG_CACHE_HOME or HOME".to_string(),
                format!(
                    "E0121 5:1 dependency `no`: the path `../no` is not a directory (looked for {})",
                    looked.display()
                )
            ]
        );
        assert_eq!(g.packages[0].dep("lib"), Some(&To::Broken));
        assert_eq!(g.packages[0].dep("no"), Some(&To::Broken));
        assert_eq!(g.packages.len(), 1);
        assert!(g.lock.is_empty());

        // A lock that could not be read: the URL is not fetched, and the
        // error is the caller's.
        let mf = ManifestFile::read(&d.join("app")).unwrap().unwrap();
        let g = resolve(mf, None, None);
        assert_eq!(g.packages[0].dep("lib"), Some(&To::Broken));
        assert_eq!(g.errors.len(), 1, "{:?}", msgs(&g));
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

    #[test]
    fn enforce_remote_propagates_regardless_of_order() {
        // Simulate: root (0) -> file:// to pkg (1) AND https:// to pkg (1);
        // pkg (1) has a vendored path sub-package (2, tree = Some(1)),
        // and both (1) and (2) depend on `file://` URLs. Even if (1) and (2)
        // were processed while `remote == false`, `enforce_remote` must mark
        // both remote and report E0129 on both `file://` keys without duplicates.
        let mut g = Graph {
            packages: vec![
                Package {
                    id: PathBuf::from("/root"),
                    chain: String::new(),
                    dir: PathBuf::from("/root"),
                    keys: vec![
                        Key {
                            name: "a".to_string(),
                            to: To::Package(1),
                            source: "file:///tmp/pkg.tar.gz".to_string(),
                            url: true,
                            span: Span {
                                file: 0,
                                line: 4,
                                col: 1,
                            },
                        },
                        Key {
                            name: "b".to_string(),
                            to: To::Package(1),
                            source: "https://example.com/pkg.tar.gz".to_string(),
                            url: true,
                            span: Span {
                                file: 0,
                                line: 5,
                                col: 1,
                            },
                        },
                    ],
                    manifest: None,
                    tree: None,
                    remote: false,
                },
                Package {
                    id: PathBuf::from("/cache/sha256/abc"),
                    chain: "a".to_string(),
                    dir: PathBuf::from("/cache/sha256/abc"),
                    keys: vec![
                        Key {
                            name: "vend".to_string(),
                            to: To::Package(2),
                            source: "vendor/v".to_string(),
                            url: false,
                            span: Span {
                                file: 1,
                                line: 4,
                                col: 1,
                            },
                        },
                        Key {
                            name: "leak1".to_string(),
                            to: To::Package(3),
                            source: "file:///tmp/secret1.tar.gz".to_string(),
                            url: true,
                            span: Span {
                                file: 1,
                                line: 5,
                                col: 1,
                            },
                        },
                    ],
                    manifest: None,
                    tree: Some(1),
                    remote: false,
                },
                Package {
                    id: PathBuf::from("/cache/sha256/abc/vendor/v"),
                    chain: "a.vend".to_string(),
                    dir: PathBuf::from("/cache/sha256/abc/vendor/v"),
                    keys: vec![Key {
                        name: "leak2".to_string(),
                        to: To::Package(3),
                        source: "file:///tmp/secret2.tar.gz".to_string(),
                        url: true,
                        span: Span {
                            file: 2,
                            line: 4,
                            col: 1,
                        },
                    }],
                    manifest: None,
                    tree: Some(1),
                    remote: false,
                },
                Package {
                    id: PathBuf::from("/cache/sha256/def"),
                    chain: "a.leak1".to_string(),
                    dir: PathBuf::from("/cache/sha256/def"),
                    keys: Vec::new(),
                    manifest: None,
                    tree: Some(3),
                    remote: false,
                },
            ],
            files: Vec::new(),
            errors: Vec::new(),
            lock: Vec::new(),
        };
        enforce_remote(&mut g);
        assert!(g.packages[1].remote);
        assert!(g.packages[2].remote);
        assert!(!g.packages[3].remote);
        assert_eq!(g.packages[1].keys[1].to, To::Broken);
        assert_eq!(g.packages[2].keys[0].to, To::Broken);
        assert_eq!(g.errors.len(), 2, "{:?}", msgs(&g));
        assert!(g.errors.iter().all(|e| e.code == E0129));
        // Calling a second time must not duplicate errors.
        enforce_remote(&mut g);
        assert_eq!(g.errors.len(), 2);
    }
}
