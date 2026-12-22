//! `@cimport`: Aye declarations generated from a C header with libclang.
//!
//! `let c = @cimport("zlib.h", "-DFOO=1")` parses the header (with the
//! flags, the `pkg-config --cflags` of the module's `@link` libraries and
//! the platform's include directories) and turns its declarations into the
//! source of an Aye module: `pub extern fn`, `pub extern struct` and
//! `extern union`, opaque structs, `pub let` constants for enum values and
//! `#define`d numbers and strings, and type aliases for typedefs. The module
//! loader parses that source like any other module and binds it to the name.
//!
//! The generated source is cached in `$AYE_CACHE_DIR/cimport`, else
//! `$AYE_CACHE/cimport`, else `$XDG_CACHE_HOME/aye/cimport` or
//! `~/.cache/aye/cimport` (`cache_dir_from`), keyed by the header, the
//! flags, the libraries, the source file's directory and the archive root,
//! and checked against the modification times and sizes of every file the
//! header included. A cached header needs no libclang. `aye cimport HEADER`
//! prints the source.
//!
//! For a request from a URL archive, the header and the `-I`/`-F` flags
//! must stay inside the archive (`validate_request`), and every file
//! libclang opened must be inside it or under `trusted_include_roots`;
//! without clang's dependency file the files cannot be verified and the
//! import fails (E0129). A cache entry for such a request is used only when
//! its listed files pass that check too; on a failed check libclang is
//! loaded (its resource directory becomes trusted) and the check repeated,
//! and only then is the entry made again.

mod clang;
mod generate;

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::ffi::{OsStr, OsString};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

/// Bump when the generated source or `.deps` tracking changes, so old cache entries are not used.
const GENERATOR_VERSION: u32 = 3;

/// A header to import.
#[derive(Clone, Debug, Hash)]
pub struct Request {
    /// As written: `zlib.h`, `SDL2/SDL.h`, or a path relative to `dir`.
    pub header: String,
    /// `-I`, `-D`, `-U`, `-F` and `-std=` flags, as written.
    pub flags: Vec<String>,
    /// The directory of the source file: relative headers and `-I` paths
    /// start there.
    pub dir: PathBuf,
    /// The module's `@link` and `@linkOptional` libraries: their
    /// `pkg-config --cflags` are used.
    pub links: Vec<String>,
    /// Canonical root directory of the enclosing URL archive, if any: headers,
    /// `-I`/`-F` flags, and every non-system included file must stay inside it.
    pub archive: Option<PathBuf>,
}

/// Why a header cannot be imported.
#[derive(Debug)]
pub enum Failure {
    /// libclang cannot be loaded (E0114).
    NoLibclang(String),
    /// The header is missing or does not compile (E0113).
    Header(String),
    /// A header, flag, or included file escapes its package archive (E0129).
    Archive(String),
}

/// What `@cimport` makes of a header: the Aye source and the file it is
/// cached in (the name of the module's file in messages).
pub struct Imported {
    pub source: String,
    pub path: PathBuf,
}

/// Is libclang available (tests skip `@cimport` programs without it)?
pub fn libclang_available() -> bool {
    clang::lib().is_ok()
}

/// The flags that `@cimport` accepts: why `flag` is not one of them.
pub fn check_flag(flag: &str) -> Result<(), String> {
    let ok = !flag.contains('\0')
        && (["-I", "-D", "-U", "-F"]
            .iter()
            .any(|p| flag.len() > 2 && flag.starts_with(p))
            || flag.starts_with("-std=") && flag.len() > 5);
    if ok {
        Ok(())
    } else {
        Err(format!(
            "`{flag}` is not a flag `@cimport` takes: an include directory (`-Iinclude`), a definition (`-DNAME` or `-DNAME=value`), `-UNAME`, a framework directory (`-Fdir`) or `-std=c11`"
        ))
    }
}

/// Is `name` a plain library/pkg-config package name (not a `.pc` file path or flag)?
pub fn is_valid_pkg_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with(".pc")
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+'))
}

/// Check `req` before touching the cache or libclang: reject header syntax
/// injection (`"`, `<`, `>`, CR/LF/NUL) and disallowed clang flags for every
/// request, and confine header names and `-I`/`-F` flags when the request
/// comes from a URL archive.
fn validate_request(req: &Request) -> Result<(), Failure> {
    if req.header.is_empty()
        || req
            .header
            .bytes()
            .any(|b| matches!(b, b'"' | b'<' | b'>' | b'\n' | b'\r' | 0))
    {
        return Err(Failure::Header(format!(
            "invalid C header name `{}`",
            req.header
        )));
    }
    for flag in &req.flags {
        check_flag(flag).map_err(Failure::Header)?;
    }
    let Some(ref root) = req.archive else {
        return Ok(());
    };
    let header_path = Path::new(&req.header);
    if header_path.is_absolute() {
        return Err(Failure::Archive(format!(
            "`@cimport` header `{}` leads outside its archive; a package from an archive may name only headers inside that archive or system headers",
            req.header
        )));
    }
    let local = req.dir.join(header_path);
    if local.symlink_metadata().is_ok() {
        if !std::fs::canonicalize(&local).is_ok_and(|c| c.starts_with(root)) {
            return Err(Failure::Archive(format!(
                "`@cimport` header `{}` leads outside its archive; a package from an archive may name only headers inside that archive or system headers",
                req.header
            )));
        }
    } else if header_path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        // Not a file inside the archive: clang would resolve `#include <...>`
        // against system/Homebrew include paths, where `..` can traverse anywhere.
        return Err(Failure::Archive(format!(
            "`@cimport` header `{}` uses `..` outside its archive; a package from an archive may name only headers inside that archive or system headers",
            req.header
        )));
    }
    let canon_dir = std::fs::canonicalize(&req.dir).unwrap_or_else(|_| req.dir.clone());
    for flag in &req.flags {
        if let Some(p) = flag.strip_prefix("-I").or_else(|| flag.strip_prefix("-F")) {
            let p = Path::new(p.trim());
            let full = req.dir.join(p);
            let escapes = if p.is_absolute() {
                true
            } else {
                match std::fs::canonicalize(&full) {
                    Ok(c) => !c.starts_with(root),
                    Err(_) => {
                        full.symlink_metadata().is_ok()
                            || !crate::pkg::normalize(&canon_dir.join(p)).starts_with(root)
                    }
                }
            };
            if escapes {
                return Err(Failure::Archive(format!(
                    "`@cimport` flag `{flag}` leads outside its archive; a package from an archive may name only paths inside that archive"
                )));
            }
            let inc_header = full.join(header_path);
            if inc_header.symlink_metadata().is_ok()
                && !std::fs::canonicalize(&inc_header).is_ok_and(|c| c.starts_with(root))
            {
                return Err(Failure::Archive(format!(
                    "`@cimport` header `{}` leads outside its archive; a package from an archive may name only headers inside that archive or system headers",
                    req.header
                )));
            }
        }
    }
    Ok(())
}

/// Canonical directories whose headers an archived package may transitively
/// `#include` (clang's own system/env search list, SDK/toolchain headers,
/// libclang's resource directory, Homebrew headers, and `pkg-config` include
/// directories of valid `@link` libraries).
fn trusted_include_roots(req: &Request) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut push = |p: PathBuf| {
        let c = std::fs::canonicalize(&p).unwrap_or(p);
        if !roots.contains(&c) {
            roots.push(c);
        }
    };
    for p in [
        "/usr/include",
        "/usr/local/include",
        "/usr/local/lib/clang",
        "/usr/lib",
        "/usr/lib64",
        "/Library/Developer",
    ] {
        let path = Path::new(p);
        if path.exists() {
            push(path.to_path_buf());
        }
    }
    if let Some(sdk) = macos_sdk() {
        let sdk_path = PathBuf::from(&sdk);
        push(sdk_path.clone());
        // Include the outermost enclosing Developer / CommandLineTools dir so
        // Xcode.app's toolchain clang resource headers (`Contents/Developer/Toolchains/.../usr/lib/clang/N/include`)
        // are trusted alongside `Platforms/MacOSX.platform/Developer/SDKs/...`.
        if let Some(dev) = sdk_path
            .ancestors()
            .filter(|anc| {
                anc.file_name()
                    .is_some_and(|n| n == "Developer" || n == "CommandLineTools")
            })
            .last()
        {
            push(dev.to_path_buf());
        }
    }
    for d in clang::loaded_resource_dirs() {
        push(d);
    }
    if let Some(p) = std::env::var_os("LIBCLANG_PATH") {
        for d in clang::resource_dirs_for(Path::new(&p)) {
            push(d);
        }
    }
    for d in clang_system_search_dirs() {
        if d.exists() {
            push(d);
        }
    }
    for var in ["C_INCLUDE_PATH", "CPATH"] {
        if let Some(val) = std::env::var_os(var) {
            for p in std::env::split_paths(&val) {
                if !p.as_os_str().is_empty() && p != Path::new(".") && p.exists() {
                    push(p);
                }
            }
        }
    }
    if let Some(brew) = homebrew_prefix() {
        for sub in ["include", "Cellar", "opt"] {
            let d = brew.join(sub);
            if d.exists() {
                push(d);
            }
        }
    }
    for flag in link_cflags(&req.links) {
        for prefix in ["-isystem", "-I", "-F"] {
            if let Some(rest) = flag.strip_prefix(prefix) {
                let rest = rest.trim();
                if !rest.is_empty() {
                    push(PathBuf::from(rest));
                }
                break;
            }
        }
    }
    roots
}

/// Find the `clang` executable matching `LIBCLANG_PATH` if one sits next to it,
/// else `"clang"` on `PATH`.
fn clang_exe() -> PathBuf {
    if let Some(p) = std::env::var_os("LIBCLANG_PATH") {
        let p = PathBuf::from(p);
        let lib_dir = if p.is_dir() {
            Some(p.as_path())
        } else {
            p.parent()
        };
        if let Some(bin) = lib_dir.and_then(Path::parent).map(|u| u.join("bin/clang"))
            && bin.is_file()
        {
            return bin;
        }
    }
    PathBuf::from("clang")
}

/// Parse the `#include "..."` and `#include <...>` search directories printed
/// by `clang -E -v`.
fn parse_clang_search_dirs(stderr: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut in_list = false;
    for line in stderr.lines() {
        let t = line.trim();
        if t == "#include \"...\" search starts here:" || t == "#include <...> search starts here:"
        {
            in_list = true;
            continue;
        }
        if t == "End of search list." {
            in_list = false;
            continue;
        }
        if in_list && !t.is_empty() {
            let dir = t.strip_suffix(" (framework directory)").unwrap_or(t).trim();
            if !dir.is_empty() && dir != "." {
                out.push(PathBuf::from(dir));
            }
        }
    }
    out
}

/// Query clang's actual system include search directories (`clang -E -v`) and
/// resource directory (`clang -print-resource-dir`), cached by the environment
/// variables that affect them so repeated builds avoid spawning subprocesses
/// while environment changes (`SDKROOT`, `C_INCLUDE_PATH`, `CPATH`, etc.) are
/// observed immediately. A `clang` that could not be run is not cached: it is
/// tried again next time.
fn clang_system_search_dirs() -> Vec<PathBuf> {
    type Key = (
        PathBuf,
        Option<String>,
        Option<OsString>,
        Option<OsString>,
        Option<OsString>,
    );
    static CACHE: OnceLock<Mutex<HashMap<Key, Vec<PathBuf>>>> = OnceLock::new();
    let exe = clang_exe();
    let sdk = macos_sdk();
    let key: Key = (
        exe.clone(),
        sdk.clone(),
        std::env::var_os("C_INCLUDE_PATH"),
        std::env::var_os("CPATH"),
        std::env::var_os("NIX_CFLAGS_COMPILE"),
    );
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = map.lock()
        && let Some(dirs) = guard.get(&key)
    {
        return dirs.clone();
    }
    let mut dirs = Vec::new();
    let mut cmd = Command::new(&exe);
    if let Some(ref s) = sdk {
        cmd.arg(format!("-isysroot{s}"));
    }
    let Ok(o) = cmd
        .args(["-E", "-v", "-x", "c", "/dev/null", "-o", "/dev/null"])
        .stdin(Stdio::null())
        .output()
    else {
        return dirs;
    };
    dirs.extend(parse_clang_search_dirs(&String::from_utf8_lossy(&o.stderr)));
    if let Ok(o) = Command::new(&exe)
        .arg("-print-resource-dir")
        .stdin(Stdio::null())
        .output()
        && o.status.success()
    {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !s.is_empty() {
            dirs.push(PathBuf::from(s));
        }
    }
    if let Ok(mut guard) = map.lock() {
        guard.insert(key, dirs.clone());
    }
    dirs
}

pub(super) fn is_file_allowed(file: &str, root: &Path, trusted: &[PathBuf]) -> bool {
    std::fs::canonicalize(file)
        .is_ok_and(|c| c.starts_with(root) || trusted.iter().any(|t| c.starts_with(t)))
}

pub(super) fn check_files_allowed(
    header: &str,
    root: &Path,
    trusted: &[PathBuf],
    files: &[String],
) -> Result<(), Failure> {
    for f in files {
        if !is_file_allowed(f, root, trusted) {
            return Err(Failure::Archive(format!(
                "`@cimport` header `{header}` opened `{f}`, which leads outside its archive; a package from an archive may read only headers inside that archive or system headers"
            )));
        }
    }
    Ok(())
}

/// Verify that every file libclang opened for an archived package is either
/// inside `root` or inside a trusted system/library include root.
fn check_inclusions(req: &Request, root: &Path, files: &[String]) -> Result<(), Failure> {
    let trusted = trusted_include_roots(req);
    check_files_allowed(&req.header, root, &trusted, files)
}

/// The header's declarations as Aye source: from the cache when it is
/// fresh, else generated and cached.
pub fn import(req: &Request) -> Result<Imported, Failure> {
    validate_request(req)?;
    let dir = cache_dir();
    let stem: String = Path::new(&req.header)
        .file_stem()
        .map(|s| {
            s.to_string_lossy()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect()
        })
        .unwrap_or_default();
    let mut h = DefaultHasher::new();
    (
        GENERATOR_VERSION,
        env!("CARGO_PKG_VERSION"),
        req,
        std::fs::canonicalize(&req.dir).unwrap_or_else(|_| req.dir.clone()),
    )
        .hash(&mut h);
    let path = dir.join(format!("{stem}-{:016x}.aye", h.finish()));
    let deps_path = path.with_extension("deps");
    if let (Ok(source), Ok(deps)) = (
        std::fs::read_to_string(&path),
        std::fs::read_to_string(&deps_path),
    ) && deps.lines().all(|l| {
        l.split_once(' ')
            .is_some_and(|(stamp, file)| stamp_of(Path::new(file)).as_deref() == Some(stamp))
    }) {
        // If an archived entry's recorded `.deps` fail the current environment's
        // inclusion check (e.g. `SDKROOT` or toolchain changed since caching),
        // treat the cache entry as stale and regenerate + re-verify it instead
        // of permanently failing until the user deletes the cache.
        let cache_ok = match req.archive {
            Some(ref root) => {
                let files: Vec<String> = deps
                    .lines()
                    .filter_map(|l| l.split_once(' ').map(|(_, f)| f.to_string()))
                    .collect();
                // The roots lack libclang's resource directory until libclang
                // is loaded: load it and check again before regenerating.
                check_inclusions(req, root, &files).is_ok()
                    || (clang::lib().is_ok() && check_inclusions(req, root, &files).is_ok())
            }
            None => true,
        };
        if cache_ok {
            return Ok(Imported { source, path });
        }
    }
    let (source, files) = generate(req)?;
    let deps: String = files
        .iter()
        .filter_map(|f| Some(format!("{} {f}\n", stamp_of(Path::new(f))?)))
        .collect();
    // Written to a temporary file and renamed, so that concurrent builds
    // never read half a file. A cache that cannot be written is no error.
    if std::fs::create_dir_all(&dir).is_ok() {
        prune(&dir);
        let tmp = |p: &Path| PathBuf::from(format!("{}.{}.tmp", p.display(), std::process::id()));
        if std::fs::write(tmp(&path), &source).is_ok()
            && std::fs::write(tmp(&deps_path), &deps).is_ok()
        {
            let _ = std::fs::rename(tmp(&path), &path);
            let _ = std::fs::rename(tmp(&deps_path), &deps_path);
        }
    }
    Ok(Imported { source, path })
}

/// Remove cache entries not written for 30 days (a header that is still
/// imported is written again when it changes, so old entries are stale),
/// and `aye-dep-*` directories left as old by a parse that was killed.
fn prune(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let month = std::time::Duration::from_secs(30 * 24 * 3600);
    for e in entries.flatten() {
        let old = e
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > month);
        if !old {
            continue;
        }
        let dep_dir = e.file_type().is_ok_and(|t| t.is_dir())
            && e.file_name().to_string_lossy().starts_with("aye-dep-");
        if dep_dir {
            let _ = std::fs::remove_dir_all(e.path());
        } else {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The cache directory: `$AYE_CACHE_DIR/cimport`, else `$AYE_CACHE/cimport`,
/// else under `$XDG_CACHE_HOME/aye` or `~/.cache/aye`, else the temporary directory.
fn cache_dir_from(
    aye_dir: Option<&OsStr>,
    aye: Option<&OsStr>,
    xdg: Option<&OsStr>,
    home: Option<&OsStr>,
    tmp: &Path,
) -> PathBuf {
    let set = |v: Option<&OsStr>| v.filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = set(aye_dir)
        .or_else(|| set(aye))
        .or_else(|| set(xdg).map(|d| d.join("aye")))
        .or_else(|| set(home).map(|d| d.join(".cache").join("aye")))
        .unwrap_or_else(|| tmp.join("aye-cache"));
    base.join("cimport")
}

fn cache_dir() -> PathBuf {
    let env = |k: &str| std::env::var_os(k);
    cache_dir_from(
        env("AYE_CACHE_DIR").as_deref(),
        env("AYE_CACHE").as_deref(),
        env("XDG_CACHE_HOME").as_deref(),
        env("HOME").as_deref(),
        &std::env::temp_dir(),
    )
}

/// A file's modification time and size, which a cache entry must match.
fn stamp_of(p: &Path) -> Option<String> {
    let m = std::fs::metadata(p).ok()?;
    let t = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(format!(
        "{}.{:09}:{}",
        t.as_secs(),
        t.subsec_nanos(),
        m.len()
    ))
}

/// Generate the Aye source of a header, without the cache: the source and
/// every file the header included.
pub fn generate(req: &Request) -> Result<(String, Vec<String>), Failure> {
    validate_request(req)?;
    let lib = clang::lib().map_err(|e| {
        Failure::NoLibclang(format!(
            "cannot load libclang, which `@cimport` needs to read C headers ({e}); install the Xcode command line tools or LLVM (libclang), or set LIBCLANG_PATH to the library or its directory"
        ))
    })?;
    let args = clang_args(req);
    let local = req.dir.join(&req.header);
    let include = if local.is_file() {
        let abs = std::fs::canonicalize(&local).unwrap_or_else(|_| local.clone());
        format!("#include \"{}\"\n", abs.display())
    } else {
        format!("#include <{}>\n", req.header)
    };
    let trusted = req.archive.as_ref().map(|_| trusted_include_roots(req));
    let allowed = req.archive.as_deref().zip(trusted.as_deref());
    let (source, files) = generate::run(lib, &req.header, &include, &args, allowed)?;
    Ok((source, files))
}

/// The `pkg-config --cflags` of `links` that `@cimport` passes to clang
/// (include directories and definitions; frameworks have none).
pub fn link_cflags(links: &[String]) -> Vec<String> {
    let mut args = Vec::new();
    for l in links {
        if l.starts_with("framework:") || !is_valid_pkg_name(l) {
            continue;
        }
        if let Ok(o) = Command::new("pkg-config").args(["--cflags", l]).output()
            && o.status.success()
        {
            let out = String::from_utf8_lossy(&o.stdout).into_owned();
            args.extend(
                out.split_whitespace()
                    .filter(|f| {
                        ["-I", "-D", "-U", "-F", "-isystem"]
                            .iter()
                            .any(|p| f.starts_with(p))
                    })
                    .map(String::from),
            );
        }
    }
    args
}

#[cfg(test)]
static XCRUN_SPAWNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

type SdkKey = (Option<OsString>, Option<OsString>);

/// The SDK paths [`macos_sdk`] had from `xcrun`, by `DEVELOPER_DIR` and `PATH`.
static SDKS: OnceLock<Mutex<HashMap<SdkKey, String>>> = OnceLock::new();

/// `$SDKROOT`, else `xcrun --show-sdk-path`, asked once per process for each
/// `DEVELOPER_DIR` and `PATH` (a failure, or an answer whose directory is
/// gone, as when that Xcode was moved or removed, is asked again next time).
fn macos_sdk() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    if let Some(s) = std::env::var("SDKROOT").ok().filter(|s| !s.is_empty()) {
        return Some(s);
    }
    let key: SdkKey = (std::env::var_os("DEVELOPER_DIR"), std::env::var_os("PATH"));
    let map = SDKS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = map.lock()
        && let Some(sdk) = guard.get(&key)
        && Path::new(sdk).is_dir()
    {
        return Some(sdk.clone());
    }
    #[cfg(test)]
    XCRUN_SPAWNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let o = Command::new("xcrun")
        .args(["--show-sdk-path"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let sdk = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if let Ok(mut guard) = map.lock() {
        guard.insert(key, sdk.clone());
    }
    Some(sdk)
}

fn homebrew_prefix() -> Option<PathBuf> {
    std::env::var("HOMEBREW_PREFIX")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            ["/opt/homebrew", "/usr/local"]
                .iter()
                .map(PathBuf::from)
                .find(|p| p.join("include").is_dir() && p.join("bin/brew").exists())
        })
}

/// The clang flags for a request: the request's own (relative `-I` and
/// `-F` paths from its directory), the `pkg-config --cflags` of its
/// libraries, then the platform's: the macOS SDK (`xcrun --show-sdk-path`)
/// and Homebrew's include directory.
fn clang_args(req: &Request) -> Vec<String> {
    let mut args = Vec::new();
    for f in &req.flags {
        match f.get(..2) {
            Some(p @ ("-I" | "-F")) => {
                let path = Path::new(f[2..].trim());
                let path = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    req.dir.join(path)
                };
                args.push(format!("{p}{}", path.display()));
            }
            _ => args.push(f.trim().to_string()),
        }
    }
    args.extend(link_cflags(&req.links));
    if !args.iter().any(|a| a.starts_with("-isysroot"))
        && let Some(sdk) = macos_sdk()
    {
        args.push(format!("-isysroot{sdk}"));
    }
    if let Some(brew) = homebrew_prefix() {
        args.push(format!("-I{}", brew.join("include").display()));
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_dir_order() {
        let tmp = Path::new("/tmp");
        let r = |ad: Option<&str>, a: Option<&str>, x: Option<&str>, h: Option<&str>| {
            cache_dir_from(
                ad.map(OsStr::new),
                a.map(OsStr::new),
                x.map(OsStr::new),
                h.map(OsStr::new),
                tmp,
            )
        };
        assert_eq!(
            r(Some("/ad"), Some("/a"), Some("/x"), Some("/h")),
            PathBuf::from("/ad/cimport")
        );
        assert_eq!(
            r(None, Some("/a"), Some("/x"), Some("/h")),
            PathBuf::from("/a/cimport")
        );
        assert_eq!(
            r(Some(""), Some("/a"), Some("/x"), Some("/h")),
            PathBuf::from("/a/cimport")
        );
        assert_eq!(
            r(Some(""), None, Some("/x"), Some("/h")),
            PathBuf::from("/x/aye/cimport")
        );
        assert_eq!(
            r(None, None, None, Some("/h")),
            PathBuf::from("/h/.cache/aye/cimport")
        );
        assert_eq!(
            r(None, None, None, None),
            PathBuf::from("/tmp/aye-cache/cimport")
        );
    }

    #[cfg(unix)]
    #[test]
    fn cache_dir_preserves_non_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let raw = OsStr::from_bytes(b"/tmp/latin\xffhome");
        let got = cache_dir_from(None, None, None, Some(raw), Path::new("/tmp"));
        assert_eq!(got, PathBuf::from(raw).join(".cache/aye/cimport"));
    }

    #[test]
    fn rejects_invalid_pkg_names_and_header_injection() {
        assert!(is_valid_pkg_name("zlib"));
        assert!(is_valid_pkg_name("glib-2.0"));
        assert!(is_valid_pkg_name("gtk+-3.0"));
        assert!(!is_valid_pkg_name(""));
        assert!(!is_valid_pkg_name("-evil"));
        assert!(!is_valid_pkg_name("/tmp/evil.pc"));
        assert!(!is_valid_pkg_name("evil.pc"));
        assert!(!is_valid_pkg_name("../evil"));

        for bad in [
            "",
            "a.h>\n#include \"/etc/passwd\"\n//",
            "a.h\"",
            "a<b.h",
            "a.h\r\n",
        ] {
            let req = Request {
                header: bad.to_string(),
                flags: Vec::new(),
                dir: PathBuf::from("."),
                links: Vec::new(),
                archive: None,
            };
            assert!(
                matches!(validate_request(&req), Err(Failure::Header(_))),
                "expected Header failure for {bad:?}"
            );
        }

        for bad_flag in [
            "-MD",
            "-MF/tmp/written.d",
            "-include/etc/passwd",
            "-o/tmp/out",
            "-Ifoo\0bar",
        ] {
            let req = Request {
                header: "ok.h".to_string(),
                flags: vec![bad_flag.to_string()],
                dir: PathBuf::from("."),
                links: Vec::new(),
                archive: None,
            };
            assert!(
                matches!(validate_request(&req), Err(Failure::Header(_))),
                "expected Header failure for flag {bad_flag:?}"
            );
        }
    }

    #[test]
    fn parses_clang_depfile_escapes() {
        let dep = "aye_cimport.o: \\\n  /sdk/SDKSettings.json \\\n  aye_cimport.c \\\n  /tmp/a\\ b\\#c$$d.bin \\\n  /tmp/x\\\\\\ y.h\n";
        assert_eq!(
            generate::parse_depfile(dep),
            vec!["/sdk/SDKSettings.json", "/tmp/a b#c$d.bin", "/tmp/x\\ y.h",]
        );
    }

    #[test]
    fn parses_clang_search_dirs() {
        let stderr = "\
ignoring nonexistent directory \"/nope\"
#include \"...\" search starts here:
 .
#include <...> search starts here:
 /opt/local/include
 /Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/clang/21/include
 /Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/System/Library/Frameworks (framework directory)
End of search list.
";
        assert_eq!(
            parse_clang_search_dirs(stderr),
            vec![
                PathBuf::from("/opt/local/include"),
                PathBuf::from(
                    "/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/clang/21/include"
                ),
                PathBuf::from(
                    "/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/System/Library/Frameworks"
                ),
            ]
        );
    }

    #[test]
    fn prune_removes_old_dep_dirs_and_keeps_fresh_ones() {
        let dir = std::env::temp_dir().join(format!("aye-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (old, fresh) = (dir.join("aye-dep-0000"), dir.join("aye-dep-1111"));
        for d in [&old, &fresh] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("deps.d"), "x: y\n").unwrap();
        }
        let past = std::time::SystemTime::now() - std::time::Duration::from_secs(31 * 24 * 3600);
        std::fs::File::open(&old)
            .unwrap()
            .set_modified(past)
            .unwrap();
        prune(&dir);
        let (old_left, fresh_left) = (old.exists(), fresh.exists());
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!old_left, "an old aye-dep directory was kept");
        assert!(fresh_left, "a fresh aye-dep directory was removed");
    }

    #[test]
    fn macos_sdk_asks_xcrun_once_per_environment() {
        use std::sync::atomic::Ordering;
        let first = macos_sdk();
        let spawns = XCRUN_SPAWNS.load(Ordering::Relaxed);
        assert_eq!(macos_sdk(), first);
        if first.is_some() {
            assert_eq!(XCRUN_SPAWNS.load(Ordering::Relaxed), spawns);
            // An answer whose directory is gone is asked again.
            // With `SDKROOT` set, `xcrun` is never asked and there is no map.
            if let Some(map) = SDKS.get() {
                let key = (std::env::var_os("DEVELOPER_DIR"), std::env::var_os("PATH"));
                let gone = "/nonexistent/aye-sdk".to_string();
                map.lock().unwrap().insert(key, gone);
                assert_eq!(macos_sdk(), first);
            }
        }
    }
}
