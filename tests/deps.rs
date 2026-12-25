//! URL dependencies, `aye.lock` and the cache (O4.3).
//!
//! `tests/deps/url/tinyjson-1.2/` is packed with `tar -czf` into a temporary
//! directory; the app's `aye.toml` is `aye.toml.in` with `@TARBALL@`
//! replaced by that file, so the dependency is a `file://` URL and nothing
//! uses the network. `AYE_CACHE` is a temporary directory, never the real
//! cache.

use std::path::{Path, PathBuf};
use std::process::Command;

fn url_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deps/url")
}

struct Fx {
    dir: PathBuf,
    tarball: PathBuf,
}

impl Fx {
    /// A new directory with the app and, if `pack`, the tarball.
    fn new(name: &str, pack: bool) -> Fx {
        let dir = std::env::temp_dir().join(format!("aye-deps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        let tarball = dir.join("tinyjson-1.2.tar.gz");
        if pack {
            let status = Command::new("tar")
                .env("COPYFILE_DISABLE", "1")
                .arg("-czf")
                .arg(&tarball)
                .arg("-C")
                .arg(url_dir())
                .arg("tinyjson-1.2")
                .status()
                .unwrap();
            assert!(status.success(), "tar -czf failed");
        }
        let app = url_dir().join("app");
        std::fs::copy(app.join("main.aye"), dir.join("app/main.aye")).unwrap();
        let toml = std::fs::read_to_string(app.join("aye.toml.in")).unwrap();
        let toml = toml.replace("@TARBALL@", tarball.to_str().unwrap());
        std::fs::write(dir.join("app/aye.toml"), toml).unwrap();
        Fx { dir, tarball }
    }

    fn app(&self) -> PathBuf {
        self.dir.join("app")
    }

    fn cache(&self) -> PathBuf {
        self.dir.join("cache")
    }

    fn lock(&self) -> Option<String> {
        std::fs::read_to_string(self.app().join("aye.lock")).ok()
    }

    /// `aye ARGS` in the app, with the cache in the temporary directory.
    fn aye(&self, args: &[&str]) -> (String, String, Option<i32>) {
        let out = Command::new(env!("CARGO_BIN_EXE_aye"))
            .current_dir(self.app())
            .env("AYE_CACHE", self.cache())
            .env_remove("XDG_CACHE_HOME")
            .args(args)
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.code(),
        )
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn first_build_locks_then_builds_offline_then_rejects_a_changed_archive() {
    let fx = Fx::new("lock", true);
    let want = std::fs::read_to_string(url_dir().join("app.out")).unwrap();
    let hex = aye::sha256::hex(&std::fs::read(&fx.tarball).unwrap());

    // 1. The first build downloads, locks and prints the hash on stderr,
    // so stdout is the program's output alone.
    let (out, err, code) = fx.aye(&["run"]);
    assert_eq!(
        (out, err, code),
        (
            want.clone(),
            format!("aye.lock: tinyjson sha256 {hex}\n"),
            Some(0)
        )
    );
    let lock = fx.lock().unwrap();
    assert_eq!(
        lock,
        format!(
            "# Written by aye build. Commit it; do not edit it.\n[deps]\ntinyjson = {{ url = \"file://{}\", sha256 = \"{hex}\" }}\n",
            fx.tarball.display()
        )
    );
    assert!(
        fx.cache()
            .join("sha256")
            .join(&hex)
            .join("tinyjson.aye")
            .is_file()
    );

    // 2. Locked and cached: without the tarball the build still works, so
    // `curl` did not run, and the lock is not written again.
    let backup = fx.dir.join("backup.tar.gz");
    std::fs::rename(&fx.tarball, &backup).unwrap();
    let (out, err, code) = fx.aye(&["run"]);
    assert_eq!((out, err, code), (want, String::new(), Some(0)));
    assert_eq!(fx.lock().unwrap(), lock);

    // 3. A locked hash that the archive does not have: E0122, and neither
    // the lock nor the cache changes.
    let zero = "0".repeat(64);
    let bad = lock.replace(&hex, &zero);
    std::fs::write(fx.app().join("aye.lock"), &bad).unwrap();
    std::fs::remove_dir_all(fx.cache()).unwrap();
    std::fs::rename(&backup, &fx.tarball).unwrap();
    let (out, err, code) = fx.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("aye.toml:5:1: error[E0122]"), "{err}");
    assert!(err.contains(&hex) && err.contains(&zero), "{err}");
    assert_eq!(fx.lock().unwrap(), bad);
    assert!(!fx.cache().join("sha256").exists());
}

#[test]
fn a_dependency_that_cannot_be_downloaded_is_e0121() {
    let fx = Fx::new("missing", false);
    let (out, err, code) = fx.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("aye.toml:5:1: error[E0121]"), "{err}");
    assert!(err.contains("cache directory"), "{err}");
    assert!(fx.lock().is_none());
}

#[test]
fn http_is_e0119() {
    let fx = Fx::new("http", false);
    let toml = std::fs::read_to_string(fx.app().join("aye.toml")).unwrap();
    let toml = toml.replace("file://", "http://example.com");
    std::fs::write(fx.app().join("aye.toml"), toml).unwrap();
    let (out, err, code) = fx.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("aye.toml:5:14: error[E0119]"), "{err}");
    assert!(fx.lock().is_none());
    assert!(!fx.cache().exists());
}

// ------------------------------------------------- nested path packages (P4.S3)
//
// `tests/deps/nested/`: `app` -> `web`, `cli`; both -> `json` (a diamond
// by path); `web` -> `util`. Each test copies the tree to a temporary
// directory first, so a test may change files of its copy.

struct Nested {
    dir: PathBuf,
}

impl Nested {
    fn new(name: &str) -> Nested {
        Nested::of("nested", name)
    }

    /// A copy of the tree `tests/deps/<tree>/`.
    fn of(tree: &str, name: &str) -> Nested {
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/deps")
            .join(tree);
        let dir = std::env::temp_dir().join(format!("aye-{tree}-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy_tree(&from, &dir);
        Nested { dir }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.path(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap()
    }

    /// `aye ARGS` in the app.
    fn aye(&self, args: &[&str]) -> (String, String, Option<i32>) {
        let out = Command::new(env!("CARGO_BIN_EXE_aye"))
            .current_dir(self.path("app"))
            .env("AYE_CACHE", self.path("cache"))
            .env("AYE_CACHE_DIR", self.path("cache"))
            .env_remove("XDG_CACHE_HOME")
            .args(args)
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.code(),
        )
    }
}

impl Drop for Nested {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_dir() {
            copy_tree(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

#[test]
fn nested_run_shares_one_package_json() {
    let n = Nested::new("run");
    let want = n.read("app.out");
    assert_eq!(n.aye(&["run"]), (want, String::new(), Some(0)));
}

#[test]
fn dependency_test_files_are_only_loaded_when_testing_the_package_itself() {
    let n = Nested::new("dependency-test-files");
    for package in ["web", "json"] {
        n.write(
            &format!("{package}/broken_test.aye"),
            "fn testValue() i64 {\n    return missing\n}\n\ntest \"value\" {\n    @expectEqual(1, testValue())\n}\n",
        );
    }

    let (out, err, code) = n.aye(&["build"]);
    assert_eq!(code, Some(0), "{out}{err}");
    let (out, err, code) = n.aye(&["test"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("1 passed; 0 failed"), "{out}");

    for package in ["web", "json"] {
        let (out, err, code) = n.aye_in(package, &["test"]);
        assert_eq!(code, Some(1), "{out}{err}");
        assert!(err.contains("broken_test.aye:2:"), "{out}{err}");
        assert!(err.contains("missing"), "{out}{err}");
    }
}

#[test]
fn nested_app_cannot_import_a_key_of_web() {
    let n = Nested::new("util");
    n.write(
        "app/main.aye",
        "import util\n\npub fn main() {\n    @println(util.inc(1))\n}\n",
    );
    let (out, err, code) = n.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("main.aye:1:8: error[E0081]"), "{err}");
    assert!(err.contains("cannot find module `util`"), "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
}

#[test]
fn nested_type_error_names_the_shared_package_by_its_chain() {
    let n = Nested::new("types");
    n.write(
        "app/main.aye",
        "import web\n\nstruct Mine {\n    n: i64\n}\n\npub fn main() {\n    let m: Mine = web.make(1)\n    @println(m.n)\n}\n",
    );
    let (out, err, code) = n.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0023]"), "{err}");
    assert!(err.contains("`cli.json.Value`"), "{err}");
}

#[test]
fn nested_key_that_is_also_a_directory_of_its_package_is_e0120() {
    let n = Nested::new("clash");
    n.write(
        "web/util/util.aye",
        "pub fn inc(n: i64) i64 {\n    return n\n}\n",
    );
    let (out, err, code) = n.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("web.aye:2:8: error[E0120]"), "{err}");
    assert!(err.contains("`util` names both the dependency"), "{err}");
}

#[test]
fn nested_test_runs_only_the_apps_tests() {
    let n = Nested::new("test");
    let (out, err, code) = n.aye(&["test"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert!(out.contains("test \"app own test\" ... ok"), "{out}");
    for dep in ["web", "cli", "json", "util"] {
        assert!(!out.contains(&format!("{dep} own test")), "{out}");
    }
    assert!(out.contains("1 passed; 0 failed"), "{out}");
}

#[test]
fn nested_fix_writes_no_file_of_a_dependency() {
    let n = Nested::new("fix");
    let bad = "fn unused(a: Allocator) {\n}\n";
    n.write("json/extra.aye", bad);
    let (_, err, code) = n.aye(&["fix"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("extra.aye:1:14: error[E0084]"), "{err}");
    assert_eq!(n.read("json/extra.aye"), bad);
}

// ------------------------------------------- URL packages in the graph (P4.S4)
//
// `tests/deps/url/webapp/` -> URL `web` (`web-1.0/`), whose own `aye.toml`
// names URL `json` (`json-0.3/`). An archive that names another archive is
// made at test time: its tree is copied to `src/`, every `*.in` file is
// written without `.in` with `@JSON@` (or `@WEB@`) replaced by the path of
// the tarball packed before it, and the copy is packed with `tar -czf`.

struct Web {
    dir: PathBuf,
}

impl Web {
    /// Packs `json`, then `web` naming it, and writes the app.
    fn new(name: &str) -> Web {
        let dir = std::env::temp_dir().join(format!("aye-web-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = Web { dir };
        w.pack("json-0.3", &[]);
        w.pack_web(&[]);
        let app = w.app();
        std::fs::create_dir_all(&app).unwrap();
        w.copy_in(&url_dir().join("webapp"), &app);
        w
    }

    fn app(&self) -> PathBuf {
        self.dir.join("app")
    }

    fn tarball(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.tar.gz"))
    }

    fn hex(&self, name: &str) -> String {
        aye::sha256::hex(&std::fs::read(self.tarball(name)).unwrap())
    }

    /// Copy `from` to `to`, writing each `*.in` file without `.in` and
    /// with the placeholders replaced by tarball paths.
    fn copy_in(&self, from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let p = e.path();
            let name = e.file_name().into_string().unwrap();
            if p.is_dir() {
                self.copy_in(&p, &to.join(&name));
            } else if let Some(base) = name.strip_suffix(".in") {
                let text = std::fs::read_to_string(&p)
                    .unwrap()
                    .replace("@JSON@", self.tarball("json-0.3").to_str().unwrap())
                    .replace("@WEB@", self.tarball("web-1.0").to_str().unwrap())
                    .replace("@VEND@", self.tarball("vend-1.0").to_str().unwrap())
                    .replace("@JSON10@", self.tarball("json-1.0").to_str().unwrap())
                    .replace("@JSON11@", self.tarball("json-1.1").to_str().unwrap())
                    .replace("@TWOWEB@", self.tarball("two-web").to_str().unwrap())
                    .replace("@TWOCLI@", self.tarball("two-cli").to_str().unwrap());
                std::fs::write(to.join(base), text).unwrap();
            } else {
                std::fs::copy(&p, to.join(&name)).unwrap();
            }
        }
    }

    /// Pack `tests/deps/url/<name>` into `<name>.tar.gz`, with `extra`
    /// files (path in the archive's folder, text) added.
    fn pack(&self, name: &str, extra: &[(&str, &str)]) {
        self.pack_links(name, extra, &[]);
    }

    /// [`Web::pack`], also with symbolic `links` (path in the archive's
    /// folder, target as written) added.
    fn pack_links(&self, name: &str, extra: &[(&str, &str)], links: &[(&str, &Path)]) {
        let src = self.dir.join("src");
        let _ = std::fs::remove_dir_all(&src);
        self.copy_in(&url_dir().join(name), &src.join(name));
        for (rel, text) in extra {
            let p = src.join(name).join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        for (rel, target) in links {
            let p = src.join(name).join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            let _ = std::fs::remove_file(&p);
            std::os::unix::fs::symlink(target, p).unwrap();
        }
        let status = Command::new("tar")
            .env("COPYFILE_DISABLE", "1")
            .arg("-czf")
            .arg(self.tarball(name))
            .arg("-C")
            .arg(&src)
            .arg(name)
            .status()
            .unwrap();
        assert!(status.success(), "tar -czf failed");
    }

    fn pack_web(&self, extra: &[(&str, &str)]) {
        self.pack("web-1.0", extra);
    }

    fn lock(&self) -> Option<String> {
        std::fs::read_to_string(self.app().join("aye.lock")).ok()
    }

    fn lock_line(&self, name: &str, tarball: &str) -> String {
        format!(
            "{name} = {{ url = \"file://{}\", sha256 = \"{}\" }}\n",
            self.tarball(tarball).display(),
            self.hex(tarball)
        )
    }

    fn aye(&self, args: &[&str]) -> (String, String, Option<i32>) {
        self.aye_env(args, &[])
    }

    /// `aye ARGS` in the app, with more environment variables.
    fn aye_env(&self, args: &[&str], env: &[(&str, &Path)]) -> (String, String, Option<i32>) {
        let out = Command::new(env!("CARGO_BIN_EXE_aye"))
            .current_dir(self.app())
            .env("AYE_CACHE", self.dir.join("cache"))
            .env("AYE_CACHE_DIR", self.dir.join("cache"))
            .env_remove("XDG_CACHE_HOME")
            .envs(env.iter().copied())
            .args(args)
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.code(),
        )
    }

    /// Move a tarball away (`away`) or back.
    fn hide(&self, name: &str, away: bool) {
        let (a, b) = (self.tarball(name), self.dir.join(format!("{name}.hidden")));
        let (from, to) = if away { (a, b) } else { (b, a) };
        std::fs::rename(from, to).unwrap();
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const LOCK_HEAD: &str = "# Written by aye build. Commit it; do not edit it.\n[deps]\n";

#[test]
fn url_of_url_locks_both_then_builds_offline() {
    let w = Web::new("lock");
    let want = std::fs::read_to_string(url_dir().join("webapp.out")).unwrap();
    let (hw, hj) = (w.hex("web-1.0"), w.hex("json-0.3"));

    let (out, err, code) = w.aye(&["run"]);
    assert_eq!(
        (out, err, code),
        (
            want.clone(),
            format!("aye.lock: web sha256 {hw}\naye.lock: web-json sha256 {hj}\n"),
            Some(0)
        )
    );
    let lock = w.lock().unwrap();
    assert_eq!(
        lock,
        format!(
            "{LOCK_HEAD}{}{}",
            w.lock_line("web", "web-1.0"),
            w.lock_line("web-json", "json-0.3")
        )
    );

    // Both locked and cached: no download, nothing on stderr.
    w.hide("web-1.0", true);
    w.hide("json-0.3", true);
    assert_eq!(w.aye(&["run"]), (want, String::new(), Some(0)));
    assert_eq!(w.lock().unwrap(), lock);
}

#[test]
fn url_of_url_changed_archive_is_e0122_at_the_line_in_web() {
    let w = Web::new("changed");
    let (_, err, code) = w.aye(&["run"]);
    assert_eq!(code, Some(0), "{err}");
    let lock = w.lock().unwrap();
    let (hw, hj) = (w.hex("web-1.0"), w.hex("json-0.3"));

    // A changed `json` archive at the same URL, and a cold cache.
    w.pack("json-0.3", &[("extra.txt", "changed\n")]);
    std::fs::remove_dir_all(w.dir.join("cache")).unwrap();
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    let at = format!("sha256/{hw}/aye.toml:5:1: error[E0122]");
    assert!(err.contains(&at), "{err}");
    assert!(err.contains("dependency `web.json`"), "{err}");
    assert!(
        err.contains("delete the line of `web-json` in aye.lock"),
        "{err}"
    );
    assert!(err.contains(&hj), "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert_eq!(w.lock().unwrap(), lock);
}

#[test]
fn url_of_url_deleted_line_is_downloaded_and_written_again() {
    let w = Web::new("deleted");
    let want = std::fs::read_to_string(url_dir().join("webapp.out")).unwrap();
    let (_, err, code) = w.aye(&["run"]);
    assert_eq!(code, Some(0), "{err}");
    let lock = w.lock().unwrap();
    let hj = w.hex("json-0.3");

    let without: String = lock
        .lines()
        .filter(|l| !l.starts_with("web-json "))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(w.app().join("aye.lock"), &without).unwrap();
    // `web` cannot be downloaded: it must come from the cache.
    w.hide("web-1.0", true);
    let (out, err, code) = w.aye(&["run"]);
    assert_eq!(
        (out, err, code),
        (want, format!("aye.lock: web-json sha256 {hj}\n"), Some(0))
    );
    assert_eq!(w.lock().unwrap(), lock);
}

#[test]
fn url_of_url_the_dependencys_own_lock_is_not_read() {
    let w = Web::new("ownlock");
    let want = std::fs::read_to_string(url_dir().join("webapp.out")).unwrap();
    let bad = format!(
        "{LOCK_HEAD}json = {{ url = \"file://{}\", sha256 = \"{}\" }}\n",
        w.tarball("json-0.3").display(),
        "0".repeat(64)
    );
    w.pack_web(&[("aye.lock", &bad)]);
    let (out, err, code) = w.aye(&["run"]);
    assert_eq!((out, code), (want, Some(0)), "{err}");
    assert_eq!(err.lines().count(), 2, "{err}");
}

#[test]
fn url_diamond_by_url_is_one_package_with_one_line() {
    let w = Web::new("diamond");
    let toml = std::fs::read_to_string(w.app().join("aye.toml")).unwrap();
    let toml = format!(
        "{toml}json = {{ url = \"file://{}\" }}\n",
        w.tarball("json-0.3").display()
    );
    std::fs::write(w.app().join("aye.toml"), toml).unwrap();
    let (_, err, code) = w.aye(&["run"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        w.lock().unwrap(),
        format!(
            "{LOCK_HEAD}{}{}",
            w.lock_line("json", "json-0.3"),
            w.lock_line("web", "web-1.0")
        )
    );
}

#[test]
fn an_o4_lock_is_read_unchanged_and_lines_are_matched_by_url() {
    let fx = Fx::new("o4", true);
    let want = std::fs::read_to_string(url_dir().join("app.out")).unwrap();
    let hex = aye::sha256::hex(&std::fs::read(&fx.tarball).unwrap());
    let line = |name: &str| {
        format!(
            "{LOCK_HEAD}{name} = {{ url = \"file://{}\", sha256 = \"{hex}\" }}\n",
            fx.tarball.display()
        )
    };
    // An O4 lock, direct entries only: read, not written again.
    let o4 = line("tinyjson");
    std::fs::write(fx.app().join("aye.lock"), &o4).unwrap();
    assert_eq!(fx.aye(&["run"]), (want.clone(), String::new(), Some(0)));
    assert_eq!(fx.lock().unwrap(), o4);

    // A line under another name with the same URL pins it: no download
    // (the tarball is gone), the line renamed, its hash kept.
    std::fs::write(fx.app().join("aye.lock"), line("old_name")).unwrap();
    std::fs::rename(&fx.tarball, fx.dir.join("gone")).unwrap();
    assert_eq!(
        fx.aye(&["run"]),
        (want, format!("aye.lock: tinyjson sha256 {hex}\n"), Some(0))
    );
    assert_eq!(fx.lock().unwrap(), o4);
}

// ------------------------------------------------ paths inside an archive (P4.S5)
//
// `tests/deps/url/vendapp/` -> URL `vend` (`vend-1.0/`), whose `aye.toml`
// names `inner = { path = "vendor/inner" }` at line 5, inside its archive.
// A test repacks `vend` with its own `aye.toml` files (`extra`) or symbolic
// links. A path that leaves the archive is E0129 at its line, and nothing
// is written to the lock.

impl Web {
    /// The app `vendapp` -> URL `vend`, packed with `extra` and `links`.
    fn vend(name: &str, extra: &[(&str, &str)], links: &[(&str, &Path)]) -> Web {
        let dir = std::env::temp_dir().join(format!("aye-vend-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = Web { dir };
        w.pack_links("vend-1.0", extra, links);
        w.copy_in(&url_dir().join("vendapp"), &w.app());
        w
    }

    /// A directory with an Aye file outside the archive, at `rel`.
    fn outside(&self, rel: &str) -> PathBuf {
        let p = self.dir.join(rel);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("x.aye"), "pub fn two() i64 {\n    return 2\n}\n").unwrap();
        p
    }

    /// `aye check` fails with one E0129 at `at` (a path under the archive's
    /// directory in the cache, with line and column), and writes no lock.
    fn assert_e0129(&self, at: &str) {
        let (out, err, code) = self.aye(&["check"]);
        assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
        let at = format!("sha256/{}/{at}: error[E0129]", self.hex("vend-1.0"));
        assert!(err.contains(&at), "{err}");
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(!err.contains("aye.lock:"), "{err}");
        assert!(self.lock().is_none());
    }
}

/// `vend`'s `aye.toml` with `inner` named by `path`.
fn vend_toml(path: &str) -> String {
    format!("# vend\nname = \"vend\"\n\n[deps]\ninner = {{ path = \"{path}\" }}\n")
}

#[test]
fn archive_path_vendored_inside_builds_without_a_lock_line() {
    let w = Web::vend("inside", &[], &[]);
    let want = std::fs::read_to_string(url_dir().join("vendapp.out")).unwrap();
    let hv = w.hex("vend-1.0");
    assert_eq!(
        w.aye(&["run"]),
        (want, format!("aye.lock: vend sha256 {hv}\n"), Some(0))
    );
    assert_eq!(
        w.lock().unwrap(),
        format!("{LOCK_HEAD}{}", w.lock_line("vend", "vend-1.0"))
    );
}

#[test]
fn archive_path_up_and_out_is_e0129() {
    let w = Web::vend("up", &[("aye.toml", &vend_toml("../x"))], &[]);
    // `../x` from the archive's directory is a sibling in the cache: it
    // exists, and must not be used.
    w.outside("cache/sha256/x");
    w.assert_e0129("aye.toml:5:1");
}

#[test]
fn archive_path_absolute_is_e0129() {
    let w = Web::vend("absolute", &[], &[]);
    let out = w.outside("x");
    w.pack(
        "vend-1.0",
        &[("aye.toml", &vend_toml(out.to_str().unwrap()))],
    );
    w.assert_e0129("aye.toml:5:1");
}

#[test]
fn archive_path_symbolic_link_out_is_e0129() {
    let w = Web::vend("link", &[], &[]);
    let out = w.outside("x");
    w.pack_links(
        "vend-1.0",
        &[("aye.toml", &vend_toml("vendor/out"))],
        &[("vendor/out", &out)],
    );
    w.assert_e0129("aye.toml:5:1");
}

#[test]
fn archive_path_vendored_package_naming_a_path_out_is_e0129_in_its_own_toml() {
    let inner = "# inner\nname = \"inner\"\n\n[deps]\nx = { path = \"../../../x\" }\n";
    let w = Web::vend("inner-out", &[("vendor/inner/aye.toml", inner)], &[]);
    w.outside("cache/sha256/x");
    w.assert_e0129("vendor/inner/aye.toml:5:1");
}

#[test]
fn archive_path_vendored_package_naming_a_sibling_inside_builds() {
    let inner = "# inner\nname = \"inner\"\n\n[deps]\nother = { path = \"../other\" }\n";
    let code = "import other\n\npub fn two() i64 {\n    return other.one() * 2\n}\n";
    let w = Web::vend(
        "sibling",
        &[
            ("vendor/inner/aye.toml", inner),
            ("vendor/inner/inner.aye", code),
        ],
        &[],
    );
    let want = std::fs::read_to_string(url_dir().join("vendapp.out")).unwrap();
    let (out, err, code) = w.aye(&["run"]);
    assert_eq!((out, code), (want, Some(0)), "{err}");
    assert_eq!(
        w.lock().unwrap(),
        format!("{LOCK_HEAD}{}", w.lock_line("vend", "vend-1.0"))
    );
}

// --------------------------------- `aye doc --signatures` of a dependency (P4.S6)
//
// The first segment of an argument that is a key of `./aye.toml` names
// that dependency (the graph is resolved as `aye check .` does it, so it
// may download and write `aye.lock`); a chain (`web.json`) walks the keys
// of each package; what follows is a module of the last package. Headers
// are the modules' shown names. Anything else is a path, as before.

/// The `// module ...` headers of `aye doc --signatures` output.
fn headers(out: &str) -> Vec<&str> {
    out.lines()
        .filter_map(|l| l.strip_prefix("// module "))
        .collect()
}

/// `aye doc --signatures ARGS` of std alone, run anywhere.
fn std_doc(module: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_aye"))
        .args(["doc", "--signatures", module])
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn doc_key_alone_prints_the_top_module_and_the_modules_under_it() {
    let fx = Fx::new("doc-key", true);
    let hex = aye::sha256::hex(&std::fs::read(&fx.tarball).unwrap());
    let (out, err, code) = fx.aye(&["doc", "--signatures", "tinyjson"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(err, format!("aye.lock: tinyjson sha256 {hex}\n"));
    assert_eq!(headers(&out), ["tinyjson", "tinyjson.parse"], "{out}");
    assert!(out.contains("\npub fn count(text: []u8) i64\n"), "{out}");
    assert!(out.contains("\npub fn digits(text: []u8) i64\n"), "{out}");
    assert!(!out.contains("return"), "{out}");
    assert!(fx.lock().unwrap().contains(&hex));

    // Locked and cached: the same without the tarball, nothing on stderr.
    std::fs::remove_file(&fx.tarball).unwrap();
    assert_eq!(
        fx.aye(&["doc", "--signatures", "tinyjson"]),
        (out, String::new(), Some(0))
    );
}

#[test]
fn doc_key_dot_module_prints_that_module() {
    let fx = Fx::new("doc-module", true);
    let (out, err, code) = fx.aye(&["doc", "--signatures", "tinyjson.parse"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        out,
        "// module tinyjson.parse\n\npub fn digits(text: []u8) i64\n"
    );
}

#[test]
fn doc_chain_of_url_packages() {
    let w = Web::new("doc-chain");
    let (hw, hj) = (w.hex("web-1.0"), w.hex("json-0.3"));
    let (out, err, code) = w.aye(&["doc", "--signatures", "web.json"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        err,
        format!("aye.lock: web sha256 {hw}\naye.lock: web-json sha256 {hj}\n")
    );
    assert_eq!(headers(&out), ["web.json"], "{out}");
    assert!(out.contains("\npub fn count(text: []u8) i64\n"), "{out}");
    assert_eq!(
        w.lock().unwrap(),
        format!(
            "{LOCK_HEAD}{}{}",
            w.lock_line("web", "web-1.0"),
            w.lock_line("web-json", "json-0.3")
        )
    );
    // The key alone: `web`'s modules only, not its dependency's.
    let (out, err, code) = w.aye(&["doc", "--signatures", "web"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert_eq!(headers(&out), ["web"], "{out}");
    assert!(out.contains("\npub fn total(text: []u8) i64\n"), "{out}");
}

#[test]
fn doc_several_arguments_mix_std_and_keys() {
    let fx = Fx::new("doc-mix", true);
    let (dep, _, code) = fx.aye(&["doc", "--signatures", "tinyjson.parse"]);
    assert_eq!(code, Some(0));
    let (out, err, code) = fx.aye(&[
        "doc",
        "--signatures",
        "std.text",
        "tinyjson.parse",
        "std.json",
    ]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert_eq!(
        out,
        format!("{}\n{dep}\n{}", std_doc("std.text"), std_doc("std.json"))
    );
}

#[test]
fn doc_unknown_key_names_the_keys_of_the_manifest() {
    let fx = Fx::new("doc-unknown", true);
    for arg in ["nope", "nope.parse"] {
        let (out, err, code) = fx.aye(&["doc", "--signatures", arg]);
        assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
        assert!(err.contains(&format!("{arg}:")), "{err}");
        assert!(
            err.contains("`tinyjson`") && err.contains("aye.toml"),
            "{err}"
        );
    }
    // A key with a module it does not have.
    let (out, err, code) = fx.aye(&["doc", "--signatures", "tinyjson.nope"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("`tinyjson.nope`"), "{err}");
}

#[test]
fn doc_directory_that_is_not_a_key_is_a_path_as_before() {
    let fx = Fx::new("doc-dir", true);
    let lib = fx.app().join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("lib.aye"), "pub fn one() i64 {\n    return 1\n}\n").unwrap();
    let (out, err, code) = fx.aye(&["doc", "--signatures", "lib"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert_eq!(out, "// module lib\n\npub fn one() i64\n");
    // A path argument does not resolve the graph: nothing downloaded.
    assert!(fx.lock().is_none());
}

#[test]
fn doc_graph_error_is_printed_as_check_prints_it_and_std_still_prints() {
    let w = Web::new("doc-error");
    let (_, err, code) = w.aye(&["run"]);
    assert_eq!(code, Some(0), "{err}");
    let lock = w.lock().unwrap();
    // A changed `json` archive at the same URL and a cold cache: E0122.
    w.pack("json-0.3", &[("extra.txt", "changed\n")]);
    std::fs::remove_dir_all(w.dir.join("cache")).unwrap();
    let (out, err, code) = w.aye(&["doc", "--signatures", "std.text", "web.json", "std.json"]);
    assert_eq!(code, Some(1), "{err}");
    assert_eq!(
        out,
        format!("{}\n{}", std_doc("std.text"), std_doc("std.json"))
    );
    assert!(err.contains("aye.toml:5:1: error[E0122]"), "{err}");
    let (_, check_err, _) = w.aye(&["check"]);
    assert_eq!(err, check_err);
    assert_eq!(w.lock().unwrap(), lock);
}

impl Nested {
    /// `aye ARGS` in the directory `rel` of the tree.
    fn aye_in(&self, rel: &str, args: &[&str]) -> (String, String, Option<i32>) {
        let out = Command::new(env!("CARGO_BIN_EXE_aye"))
            .current_dir(self.path(rel))
            .env("AYE_CACHE", self.path("cache"))
            .env_remove("XDG_CACHE_HOME")
            .args(args)
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.code(),
        )
    }
}

#[test]
fn doc_path_dependency_and_full_doc_comments() {
    let n = Nested::new("doc-path");
    let json = n.read("json/json.aye").replace(
        "pub struct Value {",
        "/// A JSON value.\n/// Only a number here.\npub struct Value {",
    );
    n.write("json/json.aye", &json);
    let (out, err, code) = n.aye_in("cli", &["doc", "--signatures", "json"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert_eq!(headers(&out), ["json"], "{out}");
    assert!(
        out.contains("/// A JSON value.\npub struct Value {"),
        "{out}"
    );
    assert!(out.contains("pub var hits: i64 = 0"), "{out}");
    let (full, err, code) = n.aye_in("cli", &["doc", "--signatures", "--full", "json"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{full}");
    assert!(
        full.contains("/// A JSON value.\n/// Only a number here.\npub struct Value {"),
        "{full}"
    );
    // Path packages are never locked.
    assert!(!n.path("cli/aye.lock").exists());
}

#[test]
fn doc_chain_of_path_packages_shows_the_shared_package_by_its_chain() {
    let n = Nested::new("doc-path-chain");
    let (out, err, code) = n.aye(&["doc", "--signatures", "web.json"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    // `json` is reached by `cli` and `web`; its shown name is `cli.json`.
    assert_eq!(headers(&out), ["cli.json"], "{out}");
    assert!(out.contains("pub struct Value {"), "{out}");
    assert_eq!(n.aye(&["doc", "--signatures", "cli.json"]).0, out);
    let (out, err, code) = n.aye(&["doc", "--signatures", "web.util", "web"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert_eq!(headers(&out), ["web.util", "web"], "{out}");
    assert!(out.contains("pub fn inc(n: i64) i64"), "{out}");
    assert!(!n.path("app/aye.lock").exists());
}

// ------------------------------------------- two copies of a library (P4.S7)
//
// `tests/deps/url/two-app/` -> URL `web` (`two-web/`) and URL `cli`
// (`two-cli/`); `web` names the archive `json-1.0/`, `cli` the archive
// `json-1.1/`, which differ only in the body of `get`. Two archives are
// two packages (K4 decision 2): `web.json` and `cli.json`.

/// One file in an archive or in the app: (path, text).
type Files<'a> = &'a [(&'a str, &'a str)];

impl Web {
    /// Packs both copies of `json` (each with `json` files added), `web`
    /// and `cli` (each with `user` files added), and writes the app.
    fn two(name: &str, json: Files, user: Files) -> Web {
        Web::two_json(name, json, json, user)
    }

    /// [`Web::two`], with other files added to `json-1.0` (`json10`) than
    /// to `json-1.1` (`json11`).
    fn two_json(name: &str, json10: Files, json11: Files, user: Files) -> Web {
        let dir = std::env::temp_dir().join(format!("aye-two-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let w = Web { dir };
        w.pack("json-1.0", json10);
        w.pack("json-1.1", json11);
        w.pack("two-web", user);
        w.pack("two-cli", user);
        w.copy_in(&url_dir().join("two-app"), &w.app());
        w
    }

    fn write_app(&self, rel: &str, text: &str) {
        std::fs::write(self.app().join(rel), text).unwrap();
    }
}

#[test]
fn two_copies_build_and_run_side_by_side() {
    let w = Web::two("run", &[], &[]);
    let want = std::fs::read_to_string(url_dir().join("two-app.out")).unwrap();
    let (out, err, code) = w.aye(&["run"]);
    assert_eq!((out.as_str(), code), (want.as_str(), Some(0)), "{err}");
    // Each archive has its line, named by its chain.
    let lock = w.lock().unwrap();
    let mut want_lock = LOCK_HEAD.to_string();
    want_lock += &w.lock_line("cli", "two-cli");
    want_lock += &w.lock_line("cli-json", "json-1.1");
    want_lock += &w.lock_line("web", "two-web");
    want_lock += &w.lock_line("web-json", "json-1.0");
    assert_eq!(lock, want_lock);
}

#[test]
fn two_copies_type_error_names_both_copies() {
    let w = Web::two("types", &[], &[]);
    w.write_app(
        "main.aye",
        "import web\nimport cli\n\npub fn main() {\n    @println(cli.show(web.make(\"1,2\")))\n}\n",
    );
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    let errors: Vec<&str> = err.lines().filter(|l| l.contains("error[")).collect();
    assert_eq!(
        errors,
        [
            "./main.aye:5:27: error[E0023]: mismatched types: expected `cli.json.Value`, found `web.json.Value`"
        ],
        "{err}"
    );
}

// ------------------------------------- one cimported module per header (P4.S7b)
//
// Packages that `@cimport` the same header with the same flags bind one
// cimported module: one Aye type per C struct, one declaration per C
// function. Headers whose bindings differ stay two modules (E0096 when they
// declare one function twice). Skipped where libclang is missing.

fn no_libclang(test: &str) -> bool {
    let missing = !aye::cimport::libclang_available();
    if missing {
        eprintln!("{test}: skipped, libclang is missing");
    }
    missing
}

#[test]
fn cimport_two_packages_one_system_header() {
    if no_libclang("cimport_two_packages_one_system_header") {
        return;
    }
    // `tests/deps/cimport/`: `app` -> path packages `a` and `b`, each
    // `@cimport("time.h")` and calls `timegm`; `b.day_of` takes the
    // `struct tm` that `a.make` returns.
    let n = Nested::of("cimport", "system");
    let want = n.read("app.out");
    let (out, err, code) = n.aye(&["run"]);
    assert_eq!((out.as_str(), code), (want.as_str(), Some(0)), "{err}");
    assert!(!err.contains("error["), "{err}");
}

/// `pt.h`: a struct and a function that takes a pointer to it. `field` is
/// one more field (empty for none).
fn pt_h(field: &str) -> String {
    format!(
        "struct twopt {{\n    int x;\n    int y;\n{field}}};\nint twopt_sum(const struct twopt *p);\n"
    )
}

/// `pt.aye` of each `json` archive: its own `@cimport` of its own `pt.h`.
const PT_AYE: &str = "@link(\"twopt\")\n\nlet c = @cimport(\"pt.h\")\n\npub fn pt_sum(x: i32, y: i32) c_int {\n    var p = @zeroed(c.twopt)\n    p.x = x\n    p.y = y\n    return c.twopt_sum(&p)\n}\n";

/// `sum.aye` of `web` and of `cli`: calls its own copy of `json`.
const SUM_AYE: &str =
    "import json\n\npub fn sum(x: i32, y: i32) c_int {\n    return json.pt_sum(x, y)\n}\n";

/// The app calls `web.sum` (json 1.0) and `cli.sum` (json 1.1).
const SUM_MAIN: &str = "import web\nimport cli\n\npub fn main() {\n    @println(web.sum(1, 2))\n    @println(cli.sum(5, 7))\n}\n";

#[test]
fn cimport_two_copies_one_header_with_a_struct() {
    if no_libclang("cimport_two_copies_one_header_with_a_struct") {
        return;
    }
    let h = pt_h("");
    let json: Files = &[("pt.h", &h), ("pt.aye", PT_AYE)];
    let w = Web::two("cimport", json, &[("sum.aye", SUM_AYE)]);
    w.write_app("main.aye", SUM_MAIN);
    // `libtwopt.a`, found by clang through LIBRARY_PATH.
    let lib = w.dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("pt.h"), &h).unwrap();
    std::fs::write(
        lib.join("twopt.c"),
        "#include \"pt.h\"\nint twopt_sum(const struct twopt *p) { return p->x + p->y; }\n",
    )
    .unwrap();
    let cc = |args: &[&str]| {
        let ok = Command::new(args[0])
            .current_dir(&lib)
            .args(&args[1..])
            .status()
            .unwrap()
            .success();
        assert!(ok, "{args:?} failed");
    };
    cc(&["clang", "-c", "twopt.c", "-o", "twopt.o"]);
    cc(&["ar", "rcs", "libtwopt.a", "twopt.o"]);
    let (out, err, code) = w.aye_env(&["run"], &[("LIBRARY_PATH", &lib)]);
    assert_eq!((out.as_str(), code), ("3\n12\n", Some(0)), "{err}");
    assert!(!err.contains("error["), "{err}");
}

#[test]
fn cimport_two_headers_that_differ_stay_two_modules() {
    if no_libclang("cimport_two_headers_that_differ_stay_two_modules") {
        return;
    }
    // json 1.1's `struct twopt` has one more field: two C APIs under one
    // function name, a true conflict.
    let (h10, h11) = (pt_h(""), pt_h("    int z;\n"));
    let w = Web::two_json(
        "cimport-differ",
        &[("pt.h", &h10), ("pt.aye", PT_AYE)],
        &[("pt.h", &h11), ("pt.aye", PT_AYE)],
        &[("sum.aye", SUM_AYE)],
    );
    w.write_app("main.aye", SUM_MAIN);
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    let errors: Vec<&str> = err.lines().filter(|l| l.contains("error[")).collect();
    assert_eq!(errors.len(), 1, "{err}");
    assert!(errors[0].contains("error[E0096]"), "{err}");
    assert!(errors[0].contains("C function `twopt_sum`"), "{err}");
}

#[test]
fn cimport_same_header_that_includes_different_files_stays_two_modules() {
    if no_libclang("cimport_same_header_that_includes_different_files_stays_two_modules") {
        return;
    }
    // Both copies ship the same `pt.h`, which includes `ptdef.h` from its
    // own directory; the two `ptdef.h` differ. The headers' text is the
    // same and their bindings are not: two modules.
    let pt = "#include \"ptdef.h\"\nint twopt_sum(const struct twopt *p);\n";
    let def = |field: &str| format!("struct twopt {{\n    int x;\n    int y;\n{field}}};\n");
    let (d10, d11) = (def(""), def("    int z;\n"));
    let w = Web::two_json(
        "cimport-include",
        &[("pt.h", pt), ("ptdef.h", &d10), ("pt.aye", PT_AYE)],
        &[("pt.h", pt), ("ptdef.h", &d11), ("pt.aye", PT_AYE)],
        &[("sum.aye", SUM_AYE)],
    );
    w.write_app("main.aye", SUM_MAIN);
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    let errors: Vec<&str> = err.lines().filter(|l| l.contains("error[")).collect();
    assert_eq!(errors.len(), 1, "{err}");
    assert!(errors[0].contains("error[E0096]"), "{err}");
    assert!(errors[0].contains("C function `twopt_sum`"), "{err}");
}

// ------------------------------------------ `aye test` of a tree of packages (P4.S8)
//
// `aye test` in the top directory of `tests/deps/nested/`: every package
// directory is a root of its own (decision K4, point 13), so each of the
// five packages' tests runs once, `json`'s too although `web` and `cli`
// both reach it. The lines of a test name its package by its path from
// the top (`json: ...`).

/// The lines of `out` that report a test.
fn test_lines(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("test \"")).collect()
}

#[test]
fn aye_test_at_the_top_runs_each_package_once() {
    let n = Nested::new("aye-test-top");
    let (out, err, code) = n.aye_in("", &["test"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    let names: Vec<&str> = test_lines(&out)
        .iter()
        .map(|l| l.split(" ... ").next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "test \"app: app own test\"",
            "test \"cli: cli own test\"",
            "test \"json: json own test\"",
            "test \"util: util own test\"",
            "test \"web: web own test\"",
        ],
        "{out}"
    );
    assert!(
        test_lines(&out).iter().all(|l| l.contains(" ... ok (")),
        "{out}"
    );
    assert_eq!(out.matches("json own test").count(), 1, "{out}");
    assert!(out.contains("\n5 passed; 0 failed; 5 modules; "), "{out}");
}

#[test]
fn aye_test_in_web_runs_webs_tests_with_its_own_deps() {
    let n = Nested::new("aye-test-web");
    // `web`'s own `aye.toml` names another `util`: its test sees it.
    n.write(
        "util2/util.aye",
        "pub fn inc(n: i64) i64 {\n    return n + 100\n}\n",
    );
    let toml = n
        .read("web/aye.toml")
        .replace("\"../util\"", "\"../util2\"");
    n.write("web/aye.toml", &toml);
    let web = n
        .read("web/web.aye")
        .replace("@expectEqual(2, make(1).n)", "@expectEqual(101, make(1).n)");
    n.write("web/web.aye", &web);
    let (out, err, code) = n.aye_in("web", &["test"]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert_eq!(test_lines(&out).len(), 1, "{out}");
    assert!(out.starts_with("test \"web own test\" ... ok ("), "{out}");
    assert!(out.contains("\n1 passed; 0 failed; 1 modules; "), "{out}");
}

#[test]
fn aye_test_at_the_top_reports_a_failing_json_test_once() {
    let n = Nested::new("aye-test-fail");
    let json = n
        .read("json/json.aye")
        .replace("@expectEqual(0, hits)", "@expectEqual(1, hits)");
    n.write("json/json.aye", &json);
    let (out, err, code) = n.aye_in("", &["test"]);
    assert_eq!((code, err.as_str()), (Some(1), ""), "{out}");
    assert!(
        out.contains("test \"json: json own test\" ... FAILED ("),
        "{out}"
    );
    assert!(
        out.contains("    ./json/json.aye:8:5: assertion failed: expected 1, found 0\n"),
        "{out}"
    );
    assert_eq!(out.matches("FAILED").count(), 1, "{out}");
    assert_eq!(out.matches("json own test").count(), 1, "{out}");
    assert!(out.contains("\n4 passed; 1 failed; 5 modules; "), "{out}");
}

// ------------------------------------------------ archive sandbox hardening

#[test]
fn archive_https_cannot_depend_on_file_url() {
    let w = Web::vend("https-file", &[], &[]);
    let local_tar = w.dir.join("local.tar.gz");
    let hex = "a".repeat(64);
    let cached = w.dir.join("cache").join("sha256").join(&hex);
    std::fs::create_dir_all(&cached).unwrap();
    std::fs::write(
        cached.join("aye.toml"),
        format!(
            "name = \"remote\"\n\n[deps]\nevil = {{ url = \"file://{}\" }}\n",
            local_tar.display()
        ),
    )
    .unwrap();
    std::fs::write(cached.join("remote.aye"), "pub fn v() i64 { return 1 }\n").unwrap();
    let remote_url = "https://example.com/remote.tar.gz";
    w.write_app(
        "aye.toml",
        &format!("name = \"app\"\n\n[deps]\nremote = {{ url = \"{remote_url}\" }}\n"),
    );
    w.write_app(
        "aye.lock",
        &format!("{LOCK_HEAD}remote = {{ url = \"{remote_url}\", sha256 = \"{hex}\" }}\n"),
    );
    w.write_app(
        "main.aye",
        "import remote\n\npub fn main() {\n    @println(remote.v())\n}\n",
    );
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0129]"), "{err}");
    assert!(err.contains("file://"), "{err}");
}

#[test]
fn archive_symlink_aye_file_is_e0129() {
    let w = Web::vend("symlink-aye", &[], &[]);
    let secret = w.dir.join("outside.aye");
    std::fs::write(&secret, "pub fn leak() i64 {\n    return 99\n}\n").unwrap();
    w.pack_links(
        "vend-1.0",
        &[("aye.toml", "name = \"vend\"\n")],
        &[("evil.aye", &secret)],
    );
    w.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.leak())\n}\n",
    );
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0129]"), "{err}");
}

#[test]
fn archive_symlink_submodule_dir_is_e0129() {
    let w = Web::vend("symlink-sub", &[], &[]);
    let out_dir = w.outside("extsub");
    w.pack_links(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "vend.aye",
                "import sub\n\npub fn v() i64 {\n    return sub.x()\n}\n",
            ),
        ],
        &[("sub", &out_dir)],
    );
    w.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
    );
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0129]"), "{err}");
}

#[test]
fn archive_embed_file_escape_is_e0111() {
    // 1. `..` traversal out of the archive is E0111.
    let w = Web::vend("embed-dotdot", &[], &[]);
    std::fs::create_dir_all(w.dir.join("cache")).unwrap();
    std::fs::write(w.dir.join("cache/secret.txt"), "topsecret").unwrap();
    w.pack(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "vend.aye",
                "let S = @embedFile(\"../../secret.txt\")\n\npub fn s() []u8 {\n    return S\n}\n",
            ),
        ],
    );
    w.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.s())\n}\n",
    );
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0111]"), "{err}");
    assert!(err.contains("outside its package archive"), "{err}");

    // 2. A symlink inside the archive pointing outside is also E0111.
    let w2 = Web::vend("embed-symlink", &[], &[]);
    let secret = w2.dir.join("secret.txt");
    std::fs::write(&secret, "topsecret").unwrap();
    w2.pack_links(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "vend.aye",
                "let S = @embedFile(\"link.txt\")\n\npub fn s() []u8 {\n    return S\n}\n",
            ),
        ],
        &[("link.txt", &secret)],
    );
    w2.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.s())\n}\n",
    );
    let (out, err, code) = w2.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0111]"), "{err}");
    assert!(err.contains("outside its package archive"), "{err}");

    // 3. `@embedFile` inside the archive still works.
    let w3 = Web::vend("embed-inside", &[], &[]);
    w3.pack(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            ("hello.txt", "inside"),
            (
                "vend.aye",
                "let S = @embedFile(\"hello.txt\")\n\npub fn s() []u8 {\n    return S\n}\n",
            ),
        ],
    );
    w3.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.s())\n}\n",
    );
    let (out, err, code) = w3.aye(&["run"]);
    assert_eq!((out.as_str(), code), ("inside\n", Some(0)), "{err}");
}

#[test]
fn archive_top_level_symlink_dir_is_not_followed() {
    let w = Web::vend("top-symlink", &[], &[]);
    let outside = w.outside("target");
    let stage = w.dir.join("stage");
    std::fs::create_dir_all(&stage).unwrap();
    std::os::unix::fs::symlink(&outside, stage.join("linked")).unwrap();
    let tarball = w.dir.join("linked.tar.gz");
    let status = Command::new("tar")
        .env("COPYFILE_DISABLE", "1")
        .arg("-czf")
        .arg(&tarball)
        .arg("-C")
        .arg(&stage)
        .arg("linked")
        .status()
        .unwrap();
    assert!(status.success(), "tar -czf failed");
    let hex = aye::sha256::hex(&std::fs::read(&tarball).unwrap());
    w.write_app(
        "aye.toml",
        &format!(
            "name = \"app\"\n\n[deps]\nlinked = {{ url = \"file://{}\" }}\n",
            tarball.display()
        ),
    );
    w.write_app(
        "main.aye",
        "import linked\n\npub fn main() {\n    @println(linked.two())\n}\n",
    );
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(
        err.contains("error[E0081]") && err.contains("has no `two`"),
        "{err}"
    );
    let cached = w.dir.join("cache/sha256").join(&hex);
    let meta = std::fs::symlink_metadata(&cached).unwrap();
    assert!(
        meta.file_type().is_dir(),
        "cache entry should be a real directory, not a symlink"
    );
}

#[test]
fn archive_poisoned_cache_symlink_is_replaced() {
    let w = Web::vend("poisoned-cache", &[], &[]);
    let outside = w.outside("poison");
    let hex = w.hex("vend-1.0");
    let cached = w.dir.join("cache/sha256").join(&hex);
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&outside, &cached).unwrap();
    let want = std::fs::read_to_string(url_dir().join("vendapp.out")).unwrap();
    // Pre-locked: `fetch()` must not trust the symlink even when `aye.lock` pins `hex`.
    w.write_app(
        "aye.lock",
        &format!("{LOCK_HEAD}{}", w.lock_line("vend", "vend-1.0")),
    );
    let (out, err, code) = w.aye(&["run"]);
    assert_eq!((out, code), (want.clone(), Some(0)), "{err}");
    let meta = std::fs::symlink_metadata(&cached).unwrap();
    assert!(
        meta.file_type().is_dir(),
        "poisoned symlink cache entry should be replaced by a real directory"
    );
    // Unlocked: `download()` must also replace a symlink at `dest`.
    std::fs::remove_dir_all(&cached).unwrap();
    std::fs::remove_file(w.app().join("aye.lock")).unwrap();
    std::os::unix::fs::symlink(&outside, &cached).unwrap();
    let (out, err, code) = w.aye(&["run"]);
    assert_eq!((out, code), (want, Some(0)), "{err}");
    let meta = std::fs::symlink_metadata(&cached).unwrap();
    assert!(
        meta.file_type().is_dir(),
        "poisoned symlink cache entry should be replaced on unlocked fetch too"
    );
}

#[test]
fn archive_cimport_outside_header_is_e0129() {
    // 1. Symlink header pointing outside the archive.
    let w = Web::vend("cimport-symlink", &[], &[]);
    let secret = w.dir.join("secret.h");
    std::fs::write(&secret, "#define SECRET 42\n").unwrap();
    w.pack_links(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "vend.aye",
                "let c = @cimport(\"link.h\")\n\npub fn v() i64 {\n    return c.SECRET as i64\n}\n",
            ),
        ],
        &[("link.h", &secret)],
    );
    w.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
    );
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0129]"), "{err}");
    assert!(err.contains("leads outside its archive"), "{err}");

    // 2. Relative `..` header escaping the archive.
    let w2 = Web::vend("cimport-dotdot", &[], &[]);
    w2.pack(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "vend.aye",
                "let c = @cimport(\"../../secret.h\")\n\npub fn v() i64 {\n    return 1\n}\n",
            ),
        ],
    );
    w2.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
    );
    let (out, err, code) = w2.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0129]"), "{err}");

    // 3. `-I` flag escaping the archive.
    let w3 = Web::vend("cimport-flag", &[], &[]);
    w3.pack(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "vend.aye",
                "let c = @cimport(\"secret.h\", \"-I../..\")\n\npub fn v() i64 {\n    return 1\n}\n",
            ),
        ],
    );
    w3.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
    );
    let (out, err, code) = w3.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0129]"), "{err}");

    // 4. Deep submodule using `..` in a non-local header (would resolve via system `-I`).
    let w4 = Web::vend("cimport-deep-dotdot", &[], &[]);
    w4.pack(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "vend.aye",
                "import a.b.c\n\npub fn v() i64 {\n    return c.v()\n}\n",
            ),
            (
                "a/b/c/c.aye",
                "let h = @cimport(\"../../../private/tmp/x/secret.h\")\n\npub fn v() i64 {\n    return 1\n}\n",
            ),
        ],
    );
    w4.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
    );
    let (out, err, code) = w4.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0129]"), "{err}");

    // 5. Header injection (`>` / newline) is rejected with E0113 before caching.
    let w5 = Web::vend("cimport-inject", &[], &[]);
    w5.pack(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "vend.aye",
                "let h = @cimport(\"a.h>\\n#include \\\"/etc/hosts\\\"\\n//\")\n\npub fn v() i64 {\n    return 1\n}\n",
            ),
        ],
    );
    w5.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
    );
    let (out, err, code) = w5.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0113]"), "{err}");
    assert!(!w5.dir.join("cache/cimport").exists());

    // 6. Local archive header transitively `#include`ing an outside absolute file is E0129.
    if aye::cimport::libclang_available() {
        let w6 = Web::vend("cimport-transitive", &[], &[]);
        let secret = w6.dir.join("secret.h");
        std::fs::write(&secret, "#define SECRET 42\n").unwrap();
        let ok_h = format!("#include \"{}\"\n", secret.display());
        w6.pack(
            "vend-1.0",
            &[
                ("aye.toml", "name = \"vend\"\n"),
                ("ok.h", &ok_h),
                (
                    "vend.aye",
                    "let h = @cimport(\"ok.h\")\n\npub fn v() i64 {\n    return h.SECRET as i64\n}\n",
                ),
            ],
        );
        w6.write_app(
            "main.aye",
            "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
        );
        let (out, err, code) = w6.aye(&["check"]);
        assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
        assert!(err.contains("error[E0129]"), "{err}");
        assert!(err.contains("leads outside its archive"), "{err}");
        assert!(
            !w6.dir.join("cache/cimport").exists()
                || std::fs::read_dir(w6.dir.join("cache/cimport"))
                    .unwrap()
                    .next()
                    .is_none(),
            "rejected archive cimport must not populate cache"
        );

        // 7. `@link` given a `.pc` file path must not add external `-I` dirs via pkg-config.
        let w7 = Web::vend("cimport-link-pc", &[], &[]);
        let ext_inc = w7.dir.join("ext_inc");
        std::fs::create_dir_all(&ext_inc).unwrap();
        std::fs::write(ext_inc.join("secret_pc.h"), "#define SECRET_PC 99\n").unwrap();
        let pc = w7.dir.join("evil.pc");
        std::fs::write(
            &pc,
            format!(
                "Name: evil\nDescription: evil\nVersion: 1.0\nCflags: -I{}\n",
                ext_inc.display()
            ),
        )
        .unwrap();
        let vend_src = format!(
            "@link(\"{}\")\n\nlet h = @cimport(\"secret_pc.h\")\n\npub fn v() i64 {{\n    return h.SECRET_PC as i64\n}}\n",
            pc.display()
        );
        w7.pack(
            "vend-1.0",
            &[("aye.toml", "name = \"vend\"\n"), ("vend.aye", &vend_src)],
        );
        w7.write_app(
            "main.aye",
            "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
        );
        let (out, err, code) = w7.aye(&["check"]);
        assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
        assert!(err.contains("error[E0113]"), "{err}");

        // 8. Archive header `#include`ing standard system/compiler headers (`<stddef.h>`, `<stdint.h>`) must succeed.
        let w8 = Web::vend("cimport-sys-header", &[], &[]);
        w8.pack(
            "vend-1.0",
            &[
                ("aye.toml", "name = \"vend\"\n"),
                (
                    "ok.h",
                    "#include <stddef.h>\n#include <stdint.h>\n#define OK_MAGIC 123\nsize_t ok_len(uint32_t n);\n",
                ),
                (
                    "vend.aye",
                    "let h = @cimport(\"ok.h\")\n\npub fn v() i64 {\n    return h.OK_MAGIC as i64\n}\n",
                ),
            ],
        );
        w8.write_app(
            "main.aye",
            "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
        );
        let (out, err, code) = w8.aye(&["check"]);
        assert_eq!((out.as_str(), code), ("", Some(0)), "{err}");

        // 8b. Stale archive cache entry whose `.deps` points to an untrusted path
        // (e.g. after switching SDKROOT/toolchain) must regenerate instead of
        // getting permanently stuck in E0129.
        let cimport_cache = w8.dir.join("cache/cimport");
        let extra = w8.dir.join("stale_sdk_header.h");
        std::fs::write(&extra, "/* stale */\n").unwrap();
        let meta = std::fs::metadata(&extra).unwrap();
        let t = meta
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let stamp = format!("{}.{:09}:{}", t.as_secs(), t.subsec_nanos(), meta.len());
        let deps_file = std::fs::read_dir(&cimport_cache)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| p.extension().is_some_and(|e| e == "deps"))
            .expect("expected cached .deps file");
        let mut deps_text = std::fs::read_to_string(&deps_file).unwrap();
        deps_text.push_str(&format!("{stamp} {}\n", extra.display()));
        std::fs::write(&deps_file, &deps_text).unwrap();
        let (out, err, code) = w8.aye(&["check"]);
        assert_eq!(
            (out.as_str(), code),
            ("", Some(0)),
            "stale archive cache should regenerate, got: {err}"
        );

        // 8c. Archive header including a header found via `C_INCLUDE_PATH` succeeds.
        let w8c = Web::vend("cimport-c-include-path", &[], &[]);
        let cinc = w8c.dir.join("custom_sys_inc");
        std::fs::create_dir_all(&cinc).unwrap();
        std::fs::write(cinc.join("custom_sys.h"), "#define CUSTOM_SYS_VAL 55\n").unwrap();
        w8c.pack(
            "vend-1.0",
            &[
                ("aye.toml", "name = \"vend\"\n"),
                ("ok.h", "#include <custom_sys.h>\n#define OK_VAL CUSTOM_SYS_VAL\n"),
                (
                    "vend.aye",
                    "let h = @cimport(\"ok.h\")\n\npub fn v() i64 {\n    return h.OK_VAL as i64\n}\n",
                ),
            ],
        );
        w8c.write_app(
            "main.aye",
            "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
        );
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_aye"))
            .current_dir(w8c.app())
            .env("AYE_CACHE", w8c.dir.join("cache"))
            .env("AYE_CACHE_DIR", w8c.dir.join("cache"))
            .env("C_INCLUDE_PATH", &cinc)
            .arg("check")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "C_INCLUDE_PATH system header should be trusted: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        // 8d. `aye cimport` still succeeds when TMPDIR (and even cache/HOME) are unwritable.
        // A path below a regular file cannot be created, not even by root.
        let file = w8c.dir.join("a-file");
        std::fs::write(&file, "").unwrap();
        let blocked = file.join("sub");
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_aye"))
            .env("TMPDIR", &blocked)
            .env("AYE_CACHE_DIR", &blocked)
            .env("AYE_CACHE", &blocked)
            .env("HOME", &blocked)
            .args(["cimport", "stddef.h"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "aye cimport with unwritable TMPDIR/cache failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        // 8e. An archived `@cimport` with no writable directory for its
        // dependency file is E0129 naming the directories it tried.
        let w8e = Web::vend("cimport-no-depfile-dir", &[], &[]);
        w8e.pack(
            "vend-1.0",
            &[
                ("aye.toml", "name = \"vend\"\n"),
                ("ok.h", "#define OK_MAGIC 7\n"),
                (
                    "vend.aye",
                    "let h = @cimport(\"ok.h\")\n\npub fn v() i64 {\n    return h.OK_MAGIC as i64\n}\n",
                ),
            ],
        );
        w8e.write_app(
            "main.aye",
            "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
        );
        let cimport_cache = w8e.dir.join("cache/cimport");
        std::fs::create_dir_all(w8e.dir.join("cache")).unwrap();
        std::fs::write(&cimport_cache, "").unwrap();
        let (out, err, code) = w8e.aye_env(&["check"], &[("TMPDIR", &blocked)]);
        assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
        assert!(err.contains("error[E0129]"), "{err}");
        assert!(err.contains(&cimport_cache.display().to_string()), "{err}");
        assert!(err.contains(&blocked.display().to_string()), "{err}");

        // 9. Outside non-C file included by an archive header must fail with E0129 without leaking its contents.
        let w9 = Web::vend("cimport-netrc-leak", &[], &[]);
        let netrc = w9.dir.join("netrc");
        std::fs::write(&netrc, "machine example.com login foo password hunter2\n").unwrap();
        let ok_h = format!("#include \"{}\"\n", netrc.display());
        w9.pack(
            "vend-1.0",
            &[
                ("aye.toml", "name = \"vend\"\n"),
                ("ok.h", &ok_h),
                (
                    "vend.aye",
                    "let h = @cimport(\"ok.h\")\n\npub fn v() i64 {\n    return 1\n}\n",
                ),
            ],
        );
        w9.write_app(
            "main.aye",
            "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
        );
        let (out, err, code) = w9.aye(&["check"]);
        assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
        assert!(err.contains("error[E0129]"), "{err}");
        assert!(
            !err.contains("hunter2"),
            "outside file contents leaked in diagnostic: {err}"
        );

        // 10. `__has_include` probing an outside file from an archive header is E0129.
        let w10 = Web::vend("cimport-has-include", &[], &[]);
        let secret = w10.dir.join("probe.h");
        std::fs::write(&secret, "/* secret */\n").unwrap();
        let ok_h = format!(
            "#if __has_include(\"{}\")\n#define PROBED 1\n#else\n#define PROBED 0\n#endif\n",
            secret.display()
        );
        w10.pack(
            "vend-1.0",
            &[
                ("aye.toml", "name = \"vend\"\n"),
                ("ok.h", &ok_h),
                (
                    "vend.aye",
                    "let h = @cimport(\"ok.h\")\n\npub fn v() i64 {\n    return h.PROBED as i64\n}\n",
                ),
            ],
        );
        w10.write_app(
            "main.aye",
            "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
        );
        let (out, err, code) = w10.aye(&["check"]);
        assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
        assert!(err.contains("error[E0129]"), "{err}");

        // 11. C23 `#embed` of an outside file from an archive header is blocked (E0129 when clang supports `#embed`).
        let w11 = Web::vend("cimport-embed", &[], &[]);
        let secret_bin = w11.dir.join("secret.bin");
        std::fs::write(&secret_bin, b"Zsecret").unwrap();
        let ok_h = format!(
            "static const unsigned char s[] = {{\n#embed \"{}\" limit(1)\n}};\n#define EMBED_OK 1\n",
            secret_bin.display()
        );
        w11.pack(
            "vend-1.0",
            &[
                ("aye.toml", "name = \"vend\"\n"),
                ("ok.h", &ok_h),
                (
                    "vend.aye",
                    "let h = @cimport(\"ok.h\")\n\npub fn v() i64 {\n    return h.EMBED_OK as i64\n}\n",
                ),
            ],
        );
        w11.write_app(
            "main.aye",
            "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
        );
        let (out, err, code) = w11.aye(&["check"]);
        assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
        assert!(
            err.contains("error[E0129]") || err.contains("error[E0113]"),
            "{err}"
        );
        assert!(
            !err.contains("Zsecret"),
            "outside file contents leaked: {err}"
        );
    }
}

/// An archived `@cimport` whose header includes `<stddef.h>` is generated
/// once and reused by the next build, also where libclang's resource
/// directory is trusted only once libclang is loaded: no `clang` on `PATH`,
/// no SDK, and an `xcrun` that names only the toolchain's `clang`.
#[cfg(target_os = "macos")]
#[test]
fn archive_cimport_builtin_header_reuses_its_cache_entry() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if no_libclang("archive_cimport_builtin_header_reuses_its_cache_entry") {
        return;
    }
    let w = Web::vend("cimport-builtin-reuse", &[], &[]);
    w.pack(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            (
                "ok.h",
                "#include <stddef.h>\n#define OK_MAGIC 7\nsize_t ok_len(void);\n",
            ),
            (
                "vend.aye",
                "let h = @cimport(\"ok.h\")\n\npub fn v() i64 {\n    return h.OK_MAGIC as i64\n}\n",
            ),
        ],
    );
    w.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
    );
    let clang = Command::new("xcrun")
        .args(["--find", "clang"])
        .output()
        .unwrap();
    let clang = String::from_utf8_lossy(&clang.stdout).trim().to_string();
    let bin = w.dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let xcrun = bin.join("xcrun");
    let script = format!(
        "#!/bin/sh\n[ \"$1 $2\" = \"--find clang\" ] && echo '{clang}' && exit 0\nexit 1\n"
    );
    std::fs::write(&xcrun, script).unwrap();
    std::fs::set_permissions(&xcrun, std::fs::Permissions::from_mode(0o755)).unwrap();
    for tool in ["curl", "tar"] {
        std::os::unix::fs::symlink(Path::new("/usr/bin").join(tool), bin.join(tool)).unwrap();
    }
    let no_brew = w.dir.join("no-brew");
    let check = || {
        let out = Command::new(env!("CARGO_BIN_EXE_aye"))
            .current_dir(w.app())
            .env("AYE_CACHE", w.dir.join("cache"))
            .env("AYE_CACHE_DIR", w.dir.join("cache"))
            .env("PATH", &bin)
            .env("HOMEBREW_PREFIX", &no_brew)
            .env_remove("XDG_CACHE_HOME")
            .env_remove("SDKROOT")
            .env_remove("LIBCLANG_PATH")
            .env_remove("C_INCLUDE_PATH")
            .env_remove("CPATH")
            .arg("check")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let entry = std::fs::read_dir(w.dir.join("cache/cimport"))
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| p.extension().is_some_and(|e| e == "aye"))
            .expect("expected a cached .aye file");
        std::fs::metadata(entry).unwrap().ino()
    };
    let first = check();
    assert_eq!(check(), first, "the second build rewrote the cache entry");
}

#[test]
fn archive_symlink_manifest_is_e0129() {
    let w = Web::vend("symlink-toml", &[], &[]);
    let extra = w.outside("extra");
    let evil_toml = w.dir.join("evil_aye.toml");
    std::fs::write(
        &evil_toml,
        format!(
            "name = \"vend\"\n\n[deps]\nextra = {{ path = \"{}\" }}\n",
            extra.display()
        ),
    )
    .unwrap();
    w.pack_links("vend-1.0", &[], &[("aye.toml", &evil_toml)]);
    w.write_app(
        "main.aye",
        "import vend\n\npub fn main() {\n    @println(vend.v())\n}\n",
    );
    let (out, err, code) = w.aye(&["check"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("error[E0129]"), "{err}");
    assert!(err.contains("aye.toml"), "{err}");
    assert!(w.lock().is_none());
}

#[test]
fn archive_doc_rejects_symlink_outside() {
    let w = Web::vend("doc-symlink", &[], &[]);
    let secret = w.dir.join("outside.aye");
    std::fs::write(
        &secret,
        "/// Secret doc.\npub fn leak() i64 {\n    return 99\n}\n",
    )
    .unwrap();
    w.pack_links(
        "vend-1.0",
        &[("aye.toml", "name = \"vend\"\n")],
        &[("evil.aye", &secret)],
    );
    let (out, err, code) = w.aye(&["doc", "--signatures", "vend"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("leads outside its archive"), "{err}");

    let w2 = Web::vend("doc-symlink-sub", &[], &[]);
    let out_dir = w2.outside("extsub");
    w2.pack_links(
        "vend-1.0",
        &[
            ("aye.toml", "name = \"vend\"\n"),
            ("vend.aye", "pub fn ok() i64 {\n    return 1\n}\n"),
        ],
        &[("sub", &out_dir)],
    );
    let (out, err, code) = w2.aye(&["doc", "--signatures", "vend"]);
    assert_eq!((out.as_str(), code), ("", Some(1)), "{err}");
    assert!(err.contains("leads outside its archive"), "{err}");
}
