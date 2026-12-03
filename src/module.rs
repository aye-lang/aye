//! Modules and name resolution.
//!
//! A module is a directory: every `.aye` file in it shares one namespace,
//! and only its `pub` items are visible to other modules. The root module
//! is a directory, or a single file. `import a.b` finds the module in the
//! directory `a/b` under the root module's directory, except that `std`
//! and its modules are embedded in the compiler.
//!
//! This pass loads the root module and every module it uses, checks
//! imports, `pub` visibility and import cycles, and rewrites each name that
//! refers to an item of a module other than the root to its canonical name,
//! `std::fs::open` or `util::Thing` (sema shows `::` as `.`). Names of the
//! root module stay as they are written. The result is one AST for sema:
//! the root module's items first, then the other modules' items. The
//! `test` blocks of every module but std's are kept. For `aye test`, each
//! ```aye block of a `///` doc comment outside std is a `test` too.
//!
//! Imports are per file: `import std.fs` binds `fs` in its file only. A
//! path such as `std.fs.open` is resolved one name at a time: a module's
//! item, or else its submodule (`std.fs` within `std`).

use crate::ast::{self, ArmBody, ExprKind, Item as AstItem, StmtKind, TypeExprKind};
use crate::codes::*;
use crate::diag::{Error, Span};
use crate::driver::Target;
use crate::manifest::{self, LockEntry, ManifestFile};
use crate::{cimport, fetch, lexer, parser, pkg};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A source file of the program.
pub struct SourceFile {
    /// The name in diagnostics, `#line` directives and panic messages.
    pub name: String,
    pub text: String,
    /// Part of the embedded std (`aye fix` never writes it).
    pub std: bool,
    /// Part of a dependency, or a manifest (`aye.toml`): not tested by the
    /// program's tests, and `aye fix` never writes it.
    pub dep: bool,
}

/// std, embedded: (module, file name, source).
pub const STD_FILES: &[(&str, &str, &str)] = &[
    (
        "std.coro",
        "std/coro/coro.aye",
        include_str!("../std/coro/coro.aye"),
    ),
    (
        "std.coverage",
        "std/coverage/coverage.aye",
        include_str!("../std/coverage/coverage.aye"),
    ),
    (
        "std.crypto",
        "std/crypto/crypto.aye",
        include_str!("../std/crypto/crypto.aye"),
    ),
    (
        "std.diag",
        "std/diag/diag.aye",
        include_str!("../std/diag/diag.aye"),
    ),
    (
        "std.encoding",
        "std/encoding/encoding.aye",
        include_str!("../std/encoding/encoding.aye"),
    ),
    ("std.fs", "std/fs/fs.aye", include_str!("../std/fs/fs.aye")),
    (
        "std.heap",
        "std/heap/heap.aye",
        include_str!("../std/heap/heap.aye"),
    ),
    (
        "std.http",
        "std/http/http.aye",
        include_str!("../std/http/http.aye"),
    ),
    (
        "std.json",
        "std/json/json.aye",
        include_str!("../std/json/json.aye"),
    ),
    (
        "std.list",
        "std/list/list.aye",
        include_str!("../std/list/list.aye"),
    ),
    (
        "std.log",
        "std/log/log.aye",
        include_str!("../std/log/log.aye"),
    ),
    (
        "std.map",
        "std/map/map.aye",
        include_str!("../std/map/map.aye"),
    ),
    (
        "std.math",
        "std/math/math.aye",
        include_str!("../std/math/math.aye"),
    ),
    (
        "std.mem",
        "std/mem/mem.aye",
        include_str!("../std/mem/mem.aye"),
    ),
    (
        "std.net",
        "std/net/net.aye",
        include_str!("../std/net/net.aye"),
    ),
    ("std.os", "std/os/os.aye", include_str!("../std/os/os.aye")),
    (
        "std.path",
        "std/path/path.aye",
        include_str!("../std/path/path.aye"),
    ),
    (
        "std.pool",
        "std/pool/pool.aye",
        include_str!("../std/pool/pool.aye"),
    ),
    (
        "std.process",
        "std/process/process.aye",
        include_str!("../std/process/process.aye"),
    ),
    (
        "std.sort",
        "std/sort/sort.aye",
        include_str!("../std/sort/sort.aye"),
    ),
    (
        "std.sync",
        "std/sync/sync.aye",
        include_str!("../std/sync/sync.aye"),
    ),
    (
        "std.testing",
        "std/testing/testing.aye",
        include_str!("../std/testing/testing.aye"),
    ),
    (
        "std.text",
        "std/text/text.aye",
        include_str!("../std/text/text.aye"),
    ),
    (
        "std.thread",
        "std/thread/thread.aye",
        include_str!("../std/thread/thread.aye"),
    ),
    (
        "std.time",
        "std/time/time.aye",
        include_str!("../std/time/time.aye"),
    ),
];

/// Items of std that the compiler provides (their declarations would need
/// features Aye does not have yet): (module, name).
const BUILTINS: &[(&str, &str)] = &[
    ("std.mem", "Allocator"),
    ("std.mem", "AllocError"),
    ("std.heap", "General"),
    ("std.heap", "Arena"),
    ("std.log", "err"),
    ("std.log", "info"),
    ("std.log", "line"),
    ("std.testing", "allocator"),
];

/// The methods of the builtin types, for `std_api`.
const BUILTIN_METHODS: &[(&str, &str)] = &[
    ("std.heap", "General.init"),
    ("std.heap", "General.allocator"),
    ("std.heap", "General.deinit"),
    ("std.heap", "Arena.init"),
    ("std.heap", "Arena.allocator"),
    ("std.heap", "Arena.deinit"),
    ("std.heap", "Arena.reset"),
    ("std.mem", "Allocator.create"),
    ("std.mem", "Allocator.destroy"),
    ("std.mem", "Allocator.alloc"),
    ("std.mem", "Allocator.free"),
    ("std.mem", "Allocator.resize"),
];

/// The canonical name of the item `name` of the module `module` (`""` is
/// the root module).
pub fn canonical(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.to_string()
    } else {
        format!("{}::{name}", module.replace('.', "::"))
    }
}

/// The pub functions and methods of std as (module, name), the name as the
/// spec writes it: (`std.fs`, `std.fs.open`), (`std.fs`, `File.readAll`),
/// (`std.log`, `std.log.err`), (`std.heap`, `General.init`).
pub fn std_api() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (module, _, src) in STD_FILES {
        let file =
            parser::parse(lexer::lex(src).unwrap()).unwrap_or_else(|e| panic!("{module}: {e:?}"));
        let mut push = |name: String| out.push((module.to_string(), name));
        for item in &file.items {
            match item {
                AstItem::Fn(f) if f.is_pub => {
                    push(format!("{module}.{}", f.name));
                    // A type function's methods: `List.append`.
                    if let Some(ast::Stmt {
                        kind: StmtKind::Return(Some(e)),
                        ..
                    }) = f.body.as_ref().and_then(|b| b.stmts.first())
                        && let ExprKind::StructType(s) = &e.kind
                    {
                        s.methods
                            .iter()
                            .filter(|m| m.is_pub)
                            .for_each(|m| push(format!("{}.{}", f.name, m.name)));
                    }
                }
                AstItem::Struct(s) if s.is_pub => s
                    .methods
                    .iter()
                    .filter(|m| m.is_pub)
                    .for_each(|m| push(format!("{}.{}", s.name, m.name))),
                _ => {}
            }
        }
    }
    let builtins = BUILTINS
        .iter()
        .filter(|(_, n)| n.starts_with(char::is_lowercase));
    out.extend(builtins.map(|(m, n)| (m.to_string(), format!("{m}.{n}"))));
    out.extend(
        BUILTIN_METHODS
            .iter()
            .map(|(m, n)| (m.to_string(), n.to_string())),
    );
    out
}

/// The std module of the builtin `name` when a module uses it without an
/// import (`Allocator` is `std.mem.Allocator`).
fn std_home(name: &str) -> Option<&'static str> {
    BUILTINS
        .iter()
        .find(|(_, n)| *n == name && n.starts_with(char::is_uppercase))
        .map(|(m, _)| *m)
}

/// What `mod.Name { ... }` is: a struct literal when `Name` is a struct or
/// a top-level `let` (an alias of a struct), else a variant literal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Struct,
    Other,
}

struct Decl {
    is_pub: bool,
    kind: Kind,
    span: Span,
}

struct Module {
    /// `""` for the root, `util`, `std.fs`, `web.json.parse`: the package's
    /// chain, then `rel`.
    path: String,
    /// The package (an index into `Loader::pkgs`); `None` for std and the
    /// modules made by `@cimport`.
    pkg: Option<usize>,
    /// The directories under the package's top one, joined by `.` (`""` for
    /// its top module); for std and `@cimport` modules, the path.
    rel: String,
    files: Vec<usize>,
    items: HashMap<String, Decl>,
    /// `let c = @cimport(...)` declarations, with their files.
    cimports: Vec<(ast::CImportDecl, usize)>,
    /// The libraries of `@link` and `@linkOptional` (`@cimport` uses their
    /// `pkg-config --cflags`).
    links: Vec<String>,
    /// A file of the module has syntax errors: names in it are not known,
    /// so lookups that fail are not reported.
    broken: bool,
}

#[derive(Clone)]
enum Binding {
    Module(usize),
    /// Canonical name, kind.
    Item(String, Kind),
    /// The import has an error.
    Bad,
}

enum Res {
    Module(usize),
    Item(String, Kind),
    /// Not a top-level name or an import: a local, a type parameter, a
    /// predeclared name, or unknown (sema decides).
    Unresolved,
}

/// An error that was already reported.
fn silent() -> Error {
    Error::new(Code(0), Span::default(), "")
}

/// `std.fs.File` at `span`: each name with its position.
fn split_path(path: &str, span: Span) -> Vec<(String, Span)> {
    let mut col = span.col;
    path.split('.')
        .map(|s| {
            let at = Span { col, ..span };
            col += s.chars().count() as u32 + 1;
            (s.to_string(), at)
        })
        .collect()
}

/// `a.b.c` written as an identifier and field accesses.
fn expr_path(e: &ast::Expr) -> Option<Vec<(String, Span)>> {
    match &e.kind {
        ExprKind::Ident(n) => Some(vec![(n.clone(), e.span)]),
        ExprKind::Field { base, name } => {
            let mut p = expr_path(base)?;
            p.push((name.clone(), e.span));
            Some(p)
        }
        _ => None,
    }
}

fn join(segs: &[(String, Span)]) -> String {
    segs.iter()
        .map(|(s, _)| s.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

/// The message for an unknown std module `std.<seg>`: the std modules, and
/// the close one, if any. Used for E0081 and by `aye doc`.
pub fn std_module_hint(seg: &str) -> String {
    let mut names: Vec<&str> = STD_FILES
        .iter()
        .filter_map(|(m, ..)| m.strip_prefix("std.").filter(|n| !n.contains('.')))
        .collect();
    names.sort();
    names.dedup();
    let mut msg = format!(
        "unknown std module `std.{seg}`; std has: {}",
        names.join(", ")
    );
    if let Some(near) = closest_std_module(&names, seg) {
        msg.push_str(&format!("\ndid you mean `std.{near}`?"));
    }
    msg
}

/// The name in `names` closest to `seg` by edit distance, if it is close
/// enough: at most 2 edits that are at most half the shorter name (so `io`
/// does not suggest `os`), or 3 edits when both names have 7 letters or more.
/// Ties go to the shorter name, then the alphabetical one.
fn closest_std_module<'a>(names: &[&'a str], seg: &str) -> Option<&'a str> {
    let seg_len = seg.chars().count();
    names
        .iter()
        .map(|n| (edit_distance(n, seg), n.chars().count(), *n))
        .min()
        .filter(|&(d, len, _)| {
            let short = len.min(seg_len);
            (d <= 2 && d * 2 <= short) || (d == 3 && short >= 7)
        })
        .map(|(_, _, n)| n)
}

/// The Levenshtein distance of two names.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let up = row[j + 1];
            row[j + 1] = (diag + usize::from(ca != *cb)).min(up + 1).min(row[j] + 1);
            diag = up;
        }
    }
    row[b.len()]
}

/// `segs[..n]` as an identifier with field accesses after it.
fn rebuild(first: String, span: Span, rest: &[(String, Span)]) -> ast::Expr {
    let end = span.right(first.chars().count() as u32);
    let mut e = ast::Expr {
        kind: ExprKind::Ident(first),
        span,
        end,
    };
    for (name, sp) in rest {
        e = ast::Expr {
            kind: ExprKind::Field {
                base: Box::new(e),
                name: name.clone(),
            },
            span: *sp,
            end: sp.right(name.chars().count() as u32),
        };
    }
    e
}

/// A package of the program: the root's, and each one of the package
/// graph (`pkg::resolve`), at the same index; then the URL dependencies of
/// the root, fetched by the loader until P4.S4.
struct Pkg {
    /// The keys from the root, joined by `.`; `""` for the root.
    chain: String,
    /// Its top directory: `import x` in it is `dir/x`. The root's is the
    /// root module's directory.
    dir: PathBuf,
    /// Its `[deps]` keys with their packages; `None` when the dependency
    /// could not be had (already reported).
    keys: Vec<(String, Option<usize>)>,
}

/// The URL dependencies of a manifest while they are fetched.
struct UrlDeps {
    /// The manifest, for the spans of the errors.
    file: u16,
    /// The entries of `aye.lock` that was read.
    old: Vec<LockEntry>,
    /// The cache directory, if one can be found.
    cache: Option<PathBuf>,
    /// The archives had so far, with the line of the dependency.
    pinned: Vec<(LockEntry, Span)>,
}

struct Loader<'a> {
    /// The root module's directory: `import a.b` is `base/a/b`.
    base: &'a Path,
    /// The packages, the root's first.
    pkgs: Vec<Pkg>,
    /// The cache of URL dependencies; `None` is the environment's.
    cache: Option<PathBuf>,
    /// Add the doc comments' examples as tests (`aye test`).
    doc_tests: bool,
    /// What the program is built for: it lacks some std modules.
    target: &'a Target,
    files: Vec<SourceFile>,
    /// Each file's syntax tree; `None` after a syntax error.
    asts: Vec<Option<ast::File>>,
    modules: Vec<Module>,
    by_path: HashMap<String, Option<usize>>,
    /// The modules made by `@cimport`, by request (`None` after an error).
    cimported: HashMap<String, Option<usize>>,
    /// The modules each module uses, with the first import or use.
    edges: Vec<Vec<(usize, Span)>>,
    errors: Vec<Error>,
    /// The module and file being resolved, and the file's imports.
    cur: usize,
    file: usize,
    imports: HashMap<String, (Binding, Span)>,
    last_import: Option<Span>,
    /// Import names that a local of the current function was given (an
    /// error): its uses are the local's, not reported again.
    shadowed: Vec<String>,
    /// The names of the current function's parameters and locals.
    bound: Vec<String>,
}

/// Load the root module (`root`, in the directory `base`) and every module
/// it uses, and resolve names. Returns every file of the program, indexed
/// by `Span::file`, and the program's AST or the errors.
pub fn load(
    root: Vec<SourceFile>,
    base: &Path,
    doc_tests: bool,
    target: &Target,
    manifest: Option<ManifestFile>,
    cache: Option<PathBuf>,
) -> (Vec<SourceFile>, Result<ast::File, Vec<Error>>) {
    let mut l = Loader {
        base,
        pkgs: vec![Pkg {
            chain: String::new(),
            dir: base.to_path_buf(),
            keys: Vec::new(),
        }],
        cache,
        doc_tests,
        target,
        files: Vec::new(),
        asts: Vec::new(),
        modules: Vec::new(),
        by_path: HashMap::new(),
        cimported: HashMap::new(),
        edges: Vec::new(),
        errors: Vec::new(),
        cur: 0,
        file: 0,
        imports: HashMap::new(),
        last_import: None,
        shadowed: Vec::new(),
        bound: Vec::new(),
    };
    l.add_module(Some(0), String::new(), root);
    if let Some(mf) = manifest {
        l.add_deps(mf);
    }
    let mut m = 0;
    while m < l.modules.len() {
        if !l.modules[m].broken {
            l.resolve_module(m);
        }
        m += 1;
    }
    l.check_cycles();
    if !l.errors.is_empty() {
        return (l.files, Err(l.errors));
    }
    let ast = l.merge();
    (l.files, Ok(ast))
}

/// A ```aye block of a `///` doc comment: the test's name, the line of
/// the opening fence, and each line of code with its line number and the
/// number of characters before the code (the comment's `/// `).
struct DocExample {
    name: String,
    fence: u32,
    lines: Vec<(u32, u32, String)>,
}

/// The ```aye blocks of the `///` doc comments of `text`, each named
/// after the declaration that the comment documents.
fn doc_examples(text: &str) -> Vec<DocExample> {
    let mut out: Vec<DocExample> = Vec::new();
    let mut open: Option<DocExample> = None;
    // The examples whose declaration has not been seen yet.
    let mut unnamed = 0;
    for (i, line) in text.lines().enumerate() {
        let n = i as u32 + 1;
        let doc = line
            .trim_start()
            .strip_prefix("///")
            .filter(|r| !r.starts_with('/'));
        let Some(rest) = doc else {
            open = None;
            if unnamed > 0 && !line.trim().is_empty() {
                let name = decl_name(line);
                let len = out.len();
                for e in &mut out[len - unnamed..] {
                    e.name = format!("doc: {name} (line {})", e.fence);
                }
                unnamed = 0;
            }
            continue;
        };
        let code = rest.strip_prefix(' ').unwrap_or(rest);
        let indent = (line.chars().count() - code.chars().count()) as u32;
        match open.as_mut() {
            Some(_) if code.trim() == "```" => {
                out.push(open.take().unwrap());
                unnamed += 1;
            }
            Some(e) => e.lines.push((n, indent, code.to_string())),
            None if code.trim() == "```aye" => {
                open = Some(DocExample {
                    name: format!("doc: line {n}"),
                    fence: n,
                    lines: Vec::new(),
                });
            }
            None => {}
        }
    }
    out
}

/// The name declared on `line` (`pub fn square(...)` is `square`).
fn decl_name(line: &str) -> String {
    let mut words = line
        .split_whitespace()
        .skip_while(|w| matches!(*w, "pub" | "extern"));
    let kw = words.next().unwrap_or("");
    let rest = if matches!(
        kw,
        "fn" | "struct" | "enum" | "interface" | "error" | "let" | "var" | "union"
    ) {
        words.next().unwrap_or("")
    } else {
        kw
    };
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        "example".to_string()
    } else {
        name
    }
}

/// `toks` (the tokens of `text`) followed by a `test` block for each
/// example of the doc comments of `text`. The example's tokens keep their
/// place in the comment; the rest of the `test` is at the opening fence.
fn with_doc_tests(
    text: &str,
    mut toks: Vec<lexer::Token>,
) -> std::result::Result<Vec<lexer::Token>, Vec<Error>> {
    let Some(eof) = toks.pop() else {
        return Ok(toks);
    };
    for ex in doc_examples(text) {
        let code: Vec<&str> = ex.lines.iter().map(|(_, _, c)| c.as_str()).collect();
        let src = format!("test \"{}\" {{\n{}\n}}\n", ex.name, code.join("\n"));
        let place = |s: &mut Span| match ex.lines.get((s.line as usize).wrapping_sub(2)) {
            Some(&(line, indent, _)) => {
                *s = Span {
                    line,
                    col: s.col + indent,
                    file: s.file,
                }
            }
            None => {
                *s = Span {
                    line: ex.fence,
                    col: 1,
                    file: s.file,
                }
            }
        };
        let mut more = lexer::lex(&src).map_err(|errs| {
            errs.into_iter()
                .map(|mut e| {
                    place(&mut e.span);
                    e.fix = None;
                    e
                })
                .collect::<Vec<_>>()
        })?;
        more.pop();
        for t in &mut more {
            place(&mut t.span);
            place(&mut t.end);
        }
        toks.extend(more);
    }
    toks.push(eof);
    Ok(toks)
}

impl Loader<'_> {
    fn report(&mut self, e: Error) {
        if !e.msg.is_empty() {
            self.errors.push(e);
        }
    }

    /// Parse the files of a new module and register its items.
    fn add_module(&mut self, pkg: Option<usize>, rel: String, files: Vec<SourceFile>) -> usize {
        let m = self.modules.len();
        let path = self.path_of(pkg, &rel);
        let mut module = Module {
            path: path.clone(),
            pkg,
            rel,
            files: Vec::new(),
            items: HashMap::new(),
            cimports: Vec::new(),
            links: Vec::new(),
            broken: false,
        };
        for f in files {
            let id = self.files.len();
            let set = |s: &mut Span| s.file = id as u16;
            let doc_tests = self.doc_tests && !f.std && !f.dep;
            let parsed = lexer::lex(&f.text)
                .and_then(|toks| {
                    if doc_tests {
                        with_doc_tests(&f.text, toks)
                    } else {
                        Ok(toks)
                    }
                })
                .and_then(|mut toks| {
                    for t in &mut toks {
                        set(&mut t.span);
                        set(&mut t.end);
                    }
                    parser::parse(toks)
                })
                .map_err(|errs| {
                    errs.into_iter().map(|mut e| {
                        set(&mut e.span);
                        for edit in e.fix.iter_mut().flat_map(|f| &mut f.edits) {
                            set(&mut edit.start);
                            set(&mut edit.end);
                        }
                        e
                    })
                });
            let ast = match parsed {
                Ok(ast) => {
                    for item in &ast.items {
                        let (name, span, is_pub, kind) = match item {
                            AstItem::Fn(f) => (&f.name, f.span, f.is_pub, Kind::Other),
                            AstItem::Struct(s) => (&s.name, s.span, s.is_pub, Kind::Struct),
                            AstItem::Enum(e) => (&e.name, e.span, e.is_pub, Kind::Other),
                            AstItem::ErrorSet(e) => (&e.name, e.span, e.is_pub, Kind::Other),
                            AstItem::Interface(i) => (&i.name, i.span, i.is_pub, Kind::Other),
                            AstItem::Global(g) => (&g.name, g.span, g.is_pub, Kind::Struct),
                            AstItem::Link(l) => {
                                module.links.push(l.name.clone());
                                continue;
                            }
                            AstItem::CImport(c) => {
                                module.cimports.push((c.clone(), id));
                                continue;
                            }
                            AstItem::Test(_) => continue,
                        };
                        module
                            .items
                            .entry(name.clone())
                            .or_insert(Decl { is_pub, kind, span });
                    }
                    Some(ast)
                }
                Err(errs) => {
                    self.errors.extend(errs);
                    module.broken = true;
                    None
                }
            };
            module.files.push(id);
            self.files.push(f);
            self.asts.push(ast);
        }
        self.modules.push(module);
        self.edges.push(Vec::new());
        self.by_path.insert(path, Some(m));
        m
    }

    /// A file that is no module's: the manifests.
    fn add_aux(&mut self, file: SourceFile) -> u16 {
        let id = self.files.len() as u16;
        self.files.push(file);
        self.asts.push(None);
        id
    }

    /// Read the manifest `mf` of the root module and build the package
    /// graph (`pkg::resolve`): every manifest becomes an aux file, and the
    /// graph's errors are reported in them. The root's URL dependencies are
    /// fetched here, with `aye.lock` (O4), until P4.S4 puts them in the graph.
    fn add_deps(&mut self, mf: ManifestFile) {
        let mdir = mf.dir.clone();
        let parsed = manifest::parse(&mf.file.text).is_ok();
        let pkg::Graph {
            packages,
            files,
            errors,
            lock: _,
        } = pkg::resolve(mf, None);
        let ids: Vec<u16> = files.into_iter().map(|f| self.add_aux(f.file)).collect();
        let at = |mut s: Span| {
            s.file = ids[s.file as usize];
            s
        };
        for mut e in errors {
            e.span = at(e.span);
            for edit in e.fix.iter_mut().flat_map(|f| &mut f.edits) {
                edit.start = at(edit.start);
                edit.end = at(edit.end);
            }
            self.report(e);
        }
        for p in packages.iter().skip(1) {
            self.pkgs.push(Pkg {
                chain: p.chain.clone(),
                dir: p.dir.clone(),
                keys: Vec::new(),
            });
        }
        let has_url = packages[0]
            .keys
            .iter()
            .any(|k| matches!(k.to, pkg::To::Url(_)));
        let mut urls = UrlDeps {
            file: ids[0],
            old: Vec::new(),
            cache: None,
            pinned: Vec::new(),
        };
        let mut lock_bad = false;
        if parsed {
            if has_url {
                urls.cache = self.cache.clone().or_else(fetch::cache_root);
            }
            match manifest::read_lock(&mdir) {
                Err(msg) => {
                    let span = Span {
                        file: ids[0],
                        ..Span::new(1, 1)
                    };
                    self.report(Error::new(E0119, span, msg));
                    lock_bad = true;
                }
                Ok(None) => {}
                Ok(Some(lock)) => {
                    let ltext = lock.text.clone();
                    let lid = self.add_aux(lock);
                    match manifest::parse_lock(&ltext) {
                        Ok(old) => urls.old = old.into_iter().map(|(e, _)| e).collect(),
                        Err(errs) => {
                            for mut e in errs {
                                e.span.file = lid;
                                self.report(e);
                            }
                            lock_bad = true;
                        }
                    }
                }
            }
        }
        for (i, p) in packages.iter().enumerate() {
            let mut keys = Vec::new();
            for k in &p.keys {
                let to = match &k.to {
                    // A path back to the root is a cycle (E0130).
                    pkg::To::Package(0) | pkg::To::Broken => None,
                    pkg::To::Package(q) => Some(*q),
                    pkg::To::Url(url) if i == 0 => {
                        if lock_bad {
                            None
                        } else {
                            self.url_dep(&mut urls, &k.name, url, at(k.span))
                        }
                    }
                    pkg::To::Url(_) => {
                        let msg = format!(
                            "dependency `{}.{}`: a URL dependency of a dependency is not supported yet; vendor it into `{}`, or name it in the app's aye.toml",
                            p.chain, k.name, p.chain
                        );
                        self.report(Error::new(E0123, at(k.span), msg));
                        None
                    }
                };
                keys.push((k.name.clone(), to));
            }
            self.pkgs[i].keys = keys;
        }
        if has_url && !lock_bad {
            let keys: Vec<String> = packages[0].keys.iter().map(|k| k.name.clone()).collect();
            self.write_lock(&mdir, urls, &keys);
        }
    }

    /// The root's URL dependency `key` as a package (O4): fetched, and its
    /// own `aye.toml` read; one with `[deps]` is still E0123 until P4.S4.
    /// `span` is the `[deps]` line. A failure is reported and gives `None`.
    fn url_dep(&mut self, urls: &mut UrlDeps, key: &str, url: &str, span: Span) -> Option<usize> {
        let dir = self.fetch_dep(urls, key, url, span)?;
        match ManifestFile::read(&dir) {
            Err(msg) => {
                self.report(Error::new(E0121, span, msg));
                return None;
            }
            Ok(None) => {}
            Ok(Some(dm)) => {
                let dtext = dm.file.text.clone();
                let did = self.add_aux(dm.file);
                match manifest::parse(&dtext) {
                    Err(errs) => {
                        for mut e in errs {
                            e.span.file = did;
                            self.report(e);
                        }
                        return None;
                    }
                    Ok(m) if !m.deps.is_empty() => {
                        let keys: Vec<String> =
                            m.deps.iter().map(|x| format!("`{}`", x.key)).collect();
                        let msg = format!(
                            "dependency `{key}` has dependencies of its own ({}), which are not supported yet; vendor them into `{key}`, or use a version of it without them",
                            keys.join(", ")
                        );
                        self.report(Error::new(E0123, span, msg));
                        return None;
                    }
                    Ok(_) => {}
                }
            }
        }
        self.pkgs.push(Pkg {
            chain: key.to_string(),
            dir,
            keys: Vec::new(),
        });
        Some(self.pkgs.len() - 1)
    }

    /// The URL dependency `key`: in the cache, downloaded if need be. A
    /// failure is reported and gives `None`.
    fn fetch_dep(
        &mut self,
        urls: &mut UrlDeps,
        key: &str,
        url: &str,
        span: Span,
    ) -> Option<PathBuf> {
        let mut span = span;
        span.file = urls.file;
        let locked = urls.old.iter().find(|e| e.key == key && e.url == url);
        let Some(cache) = urls.cache.clone() else {
            let msg = format!(
                "dependency `{key}`: there is no cache directory; set AYE_CACHE, XDG_CACHE_HOME or HOME"
            );
            self.report(Error::new(E0121, span, msg));
            return None;
        };
        match fetch::fetch(&cache, url, locked.map(|e| e.sha256.as_str())) {
            Ok(got) => {
                let entry = LockEntry {
                    key: key.to_string(),
                    url: url.to_string(),
                    sha256: got.sha256,
                };
                urls.pinned.push((entry, span));
                Some(got.dir)
            }
            Err(fetch::Fail::Unavailable(why)) => {
                let msg = format!("dependency `{key}`: {why}");
                self.report(Error::new(E0121, span, msg));
                None
            }
            Err(fetch::Fail::Mismatch { got }) => {
                let want = locked.map(|e| e.sha256.as_str()).unwrap_or_default();
                let msg = format!(
                    "dependency `{key}`: {url} hashes to {got}, but aye.lock pins {want}; if the change is intended, delete the line of `{key}` in aye.lock and build again"
                );
                self.report(Error::new(E0122, span, msg));
                None
            }
        }
    }

    /// Write `aye.lock` if its entries changed: what was pinned now, and the
    /// old entries of the keys that are still in `[deps]` but not pinned
    /// (they failed). Entries of other keys are dropped.
    fn write_lock(&mut self, dir: &Path, urls: UrlDeps, keys: &[String]) {
        let file = urls.file;
        let span = urls.pinned.first().map(|(_, s)| *s);
        let mut entries: Vec<LockEntry> = urls.pinned.into_iter().map(|(e, _)| e).collect();
        for e in &urls.old {
            if keys.contains(&e.key) && !entries.iter().any(|n| n.key == e.key) {
                entries.push(e.clone());
            }
        }
        entries.sort_by(|a, b| a.key.cmp(&b.key));
        let mut old = urls.old;
        old.sort_by(|a, b| a.key.cmp(&b.key));
        if entries == old {
            return;
        }
        match manifest::write_lock(dir, &entries) {
            Ok(()) => {
                for e in entries.iter().filter(|e| !old.contains(e)) {
                    eprintln!("aye.lock: {} sha256 {}", e.key, e.sha256);
                }
            }
            Err(msg) => {
                let span = span.unwrap_or(Span {
                    file,
                    ..Span::new(1, 1)
                });
                self.report(Error::new(E0121, span, msg));
            }
        }
    }

    /// The path of the module `rel` of package `pkg` (`None`: std or
    /// `@cimport`, whose `rel` is the path).
    fn path_of(&self, pkg: Option<usize>, rel: &str) -> String {
        match pkg.map(|p| self.pkgs[p].chain.as_str()) {
            None | Some("") => rel.to_string(),
            Some(chain) if rel.is_empty() => chain.to_string(),
            Some(chain) => format!("{chain}.{rel}"),
        }
    }

    /// The directory of the module `rel` of package `pkg`.
    fn dir_of(&self, pkg: usize, rel: &str) -> PathBuf {
        self.pkgs[pkg].dir.join(rel.replace('.', "/"))
    }

    /// The module `rel` of package `pkg` (`util.sub`; with `None`, std's
    /// `std.fs`), loaded the first time; `None` if there is none. `span` is
    /// the use, for read errors.
    fn module(&mut self, pkg: Option<usize>, rel: &str, span: Span) -> Option<usize> {
        let path = self.path_of(pkg, rel);
        if let Some(&m) = self.by_path.get(&path) {
            return m;
        }
        let files = if let Some(p) = pkg {
            let dir = self.dir_of(p, rel);
            let dep = p != 0;
            match std::fs::read_dir(&dir) {
                Ok(entries) => {
                    let mut paths: Vec<_> = entries
                        .filter_map(|e| e.ok().map(|e| e.path()))
                        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "aye"))
                        .collect();
                    paths.sort();
                    let mut files = Vec::new();
                    for p in paths {
                        let name = p.to_string_lossy().into_owned();
                        match std::fs::read_to_string(&p) {
                            Ok(text) => files.push(SourceFile {
                                name,
                                text,
                                std: false,
                                dep,
                            }),
                            Err(e) => self.report(Error::new(
                                E0081,
                                span,
                                format!("cannot read {name}: {e}"),
                            )),
                        }
                    }
                    Some(files)
                }
                Err(_) => None,
            }
        } else if path == "std" || STD_FILES.iter().any(|(m, ..)| *m == path) {
            Some(
                STD_FILES
                    .iter()
                    .filter(|(m, ..)| *m == path)
                    .map(|(_, name, text)| SourceFile {
                        name: name.to_string(),
                        text: text.to_string(),
                        std: true,
                        dep: false,
                    })
                    .collect(),
            )
        } else {
            None
        };
        match files {
            Some(files) => Some(self.add_module(pkg, rel.to_string(), files)),
            None => {
                self.by_path.insert(path, None);
                None
            }
        }
    }

    /// The submodule `seg` of module `q`, loaded the first time.
    fn submodule(&mut self, q: usize, seg: &str, span: Span) -> Option<usize> {
        let m = &self.modules[q];
        let rel = if m.rel.is_empty() {
            seg.to_string()
        } else {
            format!("{}.{seg}", m.rel)
        };
        self.module(m.pkg, &rel, span)
    }

    /// Is `std.<seg>` (`seg` in the module `q`) a module the target lacks?
    /// Then report E0118.
    fn lacks(&mut self, q: usize, seg: &str, span: Span) -> bool {
        if self.modules[q].path != "std" || !self.target.lacks.contains(&seg) {
            return false;
        }
        let msg = format!(
            "`std.{seg}` is not available on target `{}`",
            self.target.name
        );
        self.report(Error::new(E0118, span, msg));
        true
    }

    /// The item `name` of module `m`: canonical name, kind, `pub`.
    fn item_of(&self, m: usize, name: &str) -> Option<(String, Kind, bool)> {
        let module = &self.modules[m];
        if let Some(d) = module.items.get(name) {
            return Some((canonical(&module.path, name), d.kind, d.is_pub));
        }
        BUILTINS
            .iter()
            .find(|(p, n)| *p == module.path && *n == name)
            .map(|_| (canonical(&module.path, name), Kind::Other, true))
    }

    /// The current module uses module `m` (first at `span`).
    fn edge(&mut self, m: usize, span: Span) {
        if m != self.cur && !self.edges[self.cur].iter().any(|&(t, _)| t == m) {
            self.edges[self.cur].push((m, span));
        }
    }

    fn resolve_module(&mut self, m: usize) {
        self.cur = m;
        let cimports = self.cimports(m);
        for i in 0..self.modules[m].files.len() {
            let f = self.modules[m].files[i];
            let Some(mut ast) = self.asts[f].take() else {
                continue;
            };
            self.cur = m;
            self.file = f;
            // A `@cimport` binds its name in every file of the module.
            self.imports = cimports
                .iter()
                .map(|(n, b, sp)| (n.clone(), (b.clone(), *sp)))
                .collect();
            self.last_import = ast.imports.last().map(|i| i.span);
            for imp in &ast.imports {
                self.import(imp);
            }
            for item in &mut ast.items {
                if (self.files[f].std || self.files[f].dep) && matches!(item, AstItem::Test(_)) {
                    continue;
                }
                self.item(item);
            }
            self.asts[f] = Some(ast);
        }
    }

    /// The `@cimport`s of module `m`: each name with the generated module
    /// (made the first time a program imports a header with those flags
    /// from that directory) and the declaration's position.
    fn cimports(&mut self, m: usize) -> Vec<(String, Binding, Span)> {
        let decls = self.modules[m].cimports.clone();
        let links = self.modules[m].links.clone();
        let mut out: Vec<(String, Binding, Span)> = Vec::new();
        for (d, file) in decls {
            if let Some((_, _, prev)) = out.iter().find(|(n, ..)| *n == d.name) {
                let msg = format!(
                    "`{}` is declared more than once (first at {})",
                    d.name,
                    self.place(*prev, d.span)
                );
                self.report(Error::new(E0015, d.span, msg));
                continue;
            }
            if let Some(prev) = self.modules[m].items.get(&d.name) {
                let msg = format!(
                    "the `@cimport` named `{}` clashes with the declaration at {} (rename one)",
                    d.name,
                    self.place(prev.span, d.span)
                );
                self.report(Error::new(E0015, d.span, msg));
                continue;
            }
            let dir = Path::new(&self.files[file].name)
                .parent()
                .unwrap_or(Path::new(""))
                .to_path_buf();
            let req = cimport::Request {
                header: d.header.clone(),
                flags: d.flags.clone(),
                dir,
                links: links.clone(),
            };
            let key = format!("{req:?}");
            let q = match self.cimported.get(&key) {
                Some(&q) => q,
                None => {
                    let q = match cimport::import(&req) {
                        Ok(imp) => {
                            let path = self.cimport_path(&d.name);
                            let file = SourceFile {
                                name: imp.path.to_string_lossy().into_owned(),
                                text: imp.source,
                                std: false,
                                dep: false,
                            };
                            let q = self.add_module(None, path.clone(), vec![file]);
                            // Not a module that `import` can find.
                            self.by_path.remove(&path);
                            Some(q)
                        }
                        Err(cimport::Failure::NoLibclang(msg)) => {
                            self.report(Error::new(E0114, d.call_span, msg));
                            None
                        }
                        Err(cimport::Failure::Header(msg)) => {
                            self.report(Error::new(E0113, d.call_span, msg));
                            None
                        }
                    };
                    self.cimported.insert(key, q);
                    q
                }
            };
            let b = match q {
                Some(q) => {
                    self.edge(q, d.span);
                    Binding::Module(q)
                }
                None => Binding::Bad,
            };
            out.push((d.name, b, d.span));
        }
        out
    }

    /// The path of a module made by `@cimport` and named `name`: `name`,
    /// unless a module or a directory already has it.
    fn cimport_path(&self, name: &str) -> String {
        let mut path = name.to_string();
        let mut n = 2;
        while self.modules.iter().any(|m| m.path == path)
            || self.by_path.contains_key(&path)
            || self.pkgs[0].keys.iter().any(|(k, _)| *k == path)
            || self.base.join(&path).is_dir()
        {
            path = format!("{name}{n}");
            n += 1;
        }
        path
    }

    /// `import a.b.c`: bind `c` in the current file to a module or an item.
    fn import(&mut self, imp: &ast::Import) {
        let (name, name_span) = imp.path.last().unwrap().clone();
        let b = self.import_target(&imp.path);
        if let Some((_, prev)) = self.imports.get(&name) {
            let e = Error::new(
                E0015,
                name_span,
                format!(
                    "`{name}` is imported more than once (first at {}:{})",
                    prev.line, prev.col
                ),
            )
            .ending(name_span.right(name.chars().count() as u32));
            self.report(e);
            return;
        }
        if let Some(d) = self.modules[self.cur].items.get(&name) {
            let msg = format!(
                "the import of `{name}` clashes with the declaration of `{name}` at {} (rename the declaration)",
                self.place(d.span, name_span)
            );
            let end = name_span.right(name.chars().count() as u32);
            self.report(Error::new(E0015, name_span, msg).ending(end));
            return;
        }
        self.imports.insert(name, (b, name_span));
    }

    fn import_target(&mut self, path: &[(String, Span)]) -> Binding {
        let (first, span) = &path[0];
        // The first name is `std`, a key of the current module's package,
        // or a directory of that package (decisions, K4 point 3).
        let here = self.modules[self.cur].pkg.unwrap_or(0);
        let (pkg, mut rel) = if first == "std" {
            (None, first.clone())
        } else {
            match self.pkgs[here].keys.iter().find(|(k, _)| k == first) {
                Some((_, None)) => return Binding::Bad,
                Some((_, Some(q))) => {
                    let q = *q;
                    let dir = self.dir_of(here, first);
                    if dir.is_dir() {
                        let manifest = if here == 0 {
                            "aye.toml".to_string()
                        } else {
                            self.pkgs[here].dir.join("aye.toml").display().to_string()
                        };
                        let msg = format!(
                            "`{first}` names both the dependency in {manifest} and the directory {}; rename the key",
                            dir.display()
                        );
                        self.report(Error::new(E0120, *span, msg));
                        return Binding::Bad;
                    }
                    (Some(q), String::new())
                }
                None => (Some(here), first.clone()),
            }
        };
        // `import a.b` loads only the directory `a/b`: start at the deepest
        // directory of the path, so `a` is not loaded (and checked) unless
        // the program uses it. std keeps the walk, for `lacks`.
        let mut start = 1;
        if let Some(p) = pkg {
            for k in (2..=path.len()).rev() {
                let r = join(&path[1..k]);
                let r = if rel.is_empty() {
                    r
                } else {
                    format!("{rel}.{r}")
                };
                if self.dir_of(p, &r).is_dir() {
                    rel = r;
                    start = k;
                    break;
                }
            }
        }
        let Some(mut q) = self.module(pkg, &rel, *span) else {
            let in_root = here == 0 && pkg == Some(0);
            if in_root {
                if let Some(msg) = self.root_import(first) {
                    self.report(Error::new(E0083, *span, msg));
                    return Binding::Bad;
                }
            }
            let dir = match pkg {
                Some(p) => self.dir_of(p, &rel),
                None => self.base.join(rel.replace('.', "/")),
            };
            let hint = if in_root {
                self.sibling_hint(first)
            } else {
                String::new()
            };
            let msg = format!(
                "cannot find module `{first}` (no directory `{}`{hint})",
                dir.display()
            );
            self.report(Error::new(E0081, *span, msg));
            return Binding::Bad;
        };
        for (i, (seg, sp)) in path.iter().enumerate().skip(start) {
            if self.modules[q].broken {
                return Binding::Bad;
            }
            if let Some((canon, kind, is_pub)) = self.item_of(q, seg) {
                let shown = join(&path[..=i]);
                if i + 1 < path.len() {
                    self.report(Error::new(
                        E0081,
                        path[i + 1].1,
                        format!("`{shown}` is not a module"),
                    ));
                    return Binding::Bad;
                }
                if !is_pub {
                    self.report(self.not_pub(seg, q, *sp));
                    return Binding::Bad;
                }
                self.edge(q, *span);
                return Binding::Item(canon, kind);
            }
            if self.lacks(q, seg, *sp) {
                return Binding::Bad;
            }
            match self.submodule(q, seg, *sp) {
                Some(s) => q = s,
                None => {
                    let msg = self.no_submodule(q, seg);
                    self.report(Error::new(E0081, *sp, msg));
                    return Binding::Bad;
                }
            }
        }
        self.edge(q, *span);
        Binding::Module(q)
    }

    /// When `import first` names the root module (its directory, or its
    /// file when it is one file): why that cannot be. Every other module is
    /// imported by the root, directly or not, so it would be a cycle.
    fn root_import(&self, first: &str) -> Option<String> {
        let files = &self.modules[0].files;
        let stem = |f: &usize| {
            Path::new(&self.files[*f].name)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        };
        let (shown, dir) = if files.len() == 1 && stem(&files[0]).as_deref() == Some(first) {
            (self.files[files[0]].name.clone(), self.base.join("shared"))
        } else {
            let base = std::fs::canonicalize(self.base).ok()?;
            if base.file_name()?.to_string_lossy() != first {
                return None;
            }
            // A file of a directory with other `.aye` files is not that directory.
            let aye_files = std::fs::read_dir(&base)
                .ok()?
                .filter(|e| {
                    e.as_ref()
                        .is_ok_and(|e| e.path().extension().is_some_and(|x| x == "aye"))
                })
                .count();
            if aye_files != files.len() {
                return None;
            }
            (self.base.display().to_string(), self.base.join("shared"))
        };
        Some(format!(
            "`{first}` is the root module ({shown}), which cannot be imported: it imports every other module of the program, directly or not, so this would be an import cycle; move what both need into a module of its own (a directory such as `{}`) and import that from both",
            dir.display()
        ))
    }

    /// When the module `first` is not found, but a directory above the
    /// root module's has it: the root module is likely a module of a
    /// larger program there.
    fn sibling_hint(&self, first: &str) -> String {
        for top in self.base.ancestors().skip(1) {
            // `""` is the working directory.
            let shown = if top.as_os_str().is_empty() {
                Path::new(".")
            } else {
                top
            };
            if !shown.join(first).is_dir() {
                continue;
            }
            let Ok(rel) = self.base.strip_prefix(top) else {
                break;
            };
            let module: Vec<String> = rel
                .iter()
                .map(|c| c.to_string_lossy().into_owned())
                .collect();
            return format!(
                "; imports are found from the directory given to `aye`, and `{}` exists: give `{}` instead, with `--module {}` for `aye test`",
                top.join(first).display(),
                shown.display(),
                module.join(".")
            );
        }
        String::new()
    }

    fn not_pub(&self, name: &str, m: usize, span: Span) -> Error {
        Error::new(
            E0082,
            span,
            format!("`{name}` is not `pub` in module `{}`", self.modules[m].path),
        )
    }

    /// A name written without a path.
    fn resolve_name(&mut self, name: &str, span: Span) -> Result<Res, Error> {
        if self.shadowed.iter().any(|n| n == name) {
            return Ok(Res::Unresolved);
        }
        let module = &self.modules[self.cur];
        if module.items.contains_key(name) {
            return Ok(Res::Item(
                canonical(&module.path, name),
                module.items[name].kind,
            ));
        }
        if let Some((b, _)) = self.imports.get(name) {
            return match b {
                Binding::Module(q) => Ok(Res::Module(*q)),
                Binding::Item(c, k) => Ok(Res::Item(c.clone(), *k)),
                Binding::Bad => Err(silent()),
            };
        }
        if let Some(home) = std_home(name) {
            let import = format!("import {home}.{name}");
            let e = Error::new(
                E0084,
                span,
                format!("`{name}` is not declared: it is `{home}.{name}` (add `{import}`)"),
            );
            let (at, text) = match self.last_import {
                Some(s) => (
                    Span {
                        line: s.line + 1,
                        col: 1,
                        file: s.file,
                    },
                    format!("{import}\n"),
                ),
                None => (
                    Span {
                        line: 1,
                        col: 1,
                        file: self.file as u16,
                    },
                    format!("{import}\n\n"),
                ),
            };
            return Err(e.fix(format!("add `{import}`"), at, at, text));
        }
        Ok(Res::Unresolved)
    }

    /// A path `a.b.c`: what its first `n` names refer to, and `n`. A module
    /// is followed into its items and submodules; an item ends the path
    /// (the rest are fields, variants or methods).
    fn resolve_path(&mut self, segs: &[(String, Span)]) -> Result<(Res, usize), Error> {
        let r = self.resolve_name(&segs[0].0, segs[0].1)?;
        let Res::Module(mut q) = r else {
            return Ok((r, 1));
        };
        let mut i = 1;
        while i < segs.len() {
            if self.modules[q].broken {
                return Err(silent());
            }
            let (seg, sp) = &segs[i];
            if let Some((canon, kind, is_pub)) = self.item_of(q, seg) {
                if !is_pub && q != self.cur {
                    return Err(self.not_pub(seg, q, *sp));
                }
                self.edge(q, *sp);
                return Ok((Res::Item(canon, kind), i + 1));
            }
            if self.lacks(q, seg, *sp) {
                return Err(silent());
            }
            match self.submodule(q, seg, *sp) {
                Some(s) => q = s,
                None => {
                    return Err(Error::new(E0081, *sp, self.no_submodule(q, seg)));
                }
            }
            i += 1;
        }
        Ok((Res::Module(q), i))
    }

    /// A name in a type, a `where` constraint or an error set merge: its
    /// canonical name, or `None` to leave it as it is.
    fn type_name(&mut self, name: &str, span: Span) -> Option<String> {
        let segs = split_path(name, span);
        let r = match self.resolve_path(&segs) {
            Ok(r) => r,
            Err(e) => {
                self.report(e);
                return None;
            }
        };
        let e = match r {
            (Res::Item(c, _), n) if n == segs.len() => return Some(c),
            (Res::Item(..), n) => Error::new(
                E0085,
                span,
                format!(
                    "`{}` is not a module, so `{name}` is not a type",
                    join(&segs[..n])
                ),
            ),
            (Res::Module(_), _) => {
                Error::new(E0085, span, format!("`{name}` is a module, not a type"))
            }
            (Res::Unresolved, _) if segs.len() > 1 => self.not_imported(&segs[0].0, span),
            (Res::Unresolved, _) => return None,
        };
        self.report(e);
        None
    }

    /// The position `at` in a message about `here`, with the file's name
    /// when it is another file.
    fn place(&self, at: Span, here: Span) -> String {
        let names: Vec<String> = self.files.iter().map(|f| f.name.clone()).collect();
        crate::sema::place(&names, at, here)
    }

    /// Why the module `q` has no `seg`. For `std`, the message names the
    /// std modules and the close one, if any.
    fn no_submodule(&self, q: usize, seg: &str) -> String {
        let path = &self.modules[q].path;
        if path != "std" {
            return format!("module `{path}` has no `{seg}`");
        }
        std_module_hint(seg)
    }

    /// For `a.x` with `a` not declared, bound or imported: if the file
    /// imports a module under `a` (`import a.b` binds only `b`), why `a`
    /// is not there.
    fn unbound_parent(&self, segs: &[(String, Span)]) -> Option<Error> {
        let (first, span) = &segs[0];
        if self.bound.contains(first) {
            return None;
        }
        let key = self.modules[self.cur]
            .pkg
            .map(|p| &self.pkgs[p].chain)
            .filter(|c| !c.is_empty())
            .map(|c| format!("{c}."));
        let mut found: Vec<(&String, &str)> = self
            .imports
            .iter()
            .filter_map(|(name, (b, _))| {
                let Binding::Module(q) = b else { return None };
                let path = self.modules[*q].path.as_str();
                let path = path.strip_prefix(key.as_deref().unwrap_or(""))?;
                path.starts_with(&format!("{first}."))
                    .then_some((name, path))
            })
            .collect();
        found.sort();
        let &(name, path) = found.first()?;
        let hint = match (2..=segs.len()).find(|&k| join(&segs[..k]) == path) {
            Some(k) if k < segs.len() => format!("write `{name}.{}`", join(&segs[k..])),
            _ => format!("add `import {first}`"),
        };
        Some(Error::new(
            E0081,
            *span,
            format!(
                "`{first}` is not an imported module: `import {path}` binds only `{name}` ({hint})"
            ),
        ))
    }

    fn not_imported(&self, name: &str, span: Span) -> Error {
        let hint = if STD_FILES.iter().any(|(m, ..)| *m == format!("std.{name}")) {
            format!(" (add `import std.{name}`)")
        } else {
            format!(" (add `import {name}`)")
        };
        Error::new(
            E0081,
            span,
            format!("`{name}` is not an imported module{hint}"),
        )
    }

    /// A new name: a parameter, local, capture or pattern binding. It
    /// cannot shadow an import or (outside the root module, where sema
    /// checks it) a top-level name of the module.
    fn bind(&mut self, name: &str, span: Span) {
        self.bound.push(name.to_string());
        if let Some(&(_, prev)) = self.imports.get(name) {
            let msg = format!(
                "`{name}` is already the name of the import at {}:{} (shadowing is not allowed: rename the local)",
                prev.line, prev.col
            );
            self.report(Error::new(E0016, span, msg));
            self.shadowed.push(name.to_string());
            return;
        }
        let prev = match self.cur {
            0 => None,
            m => self.modules[m].items.get(name).map(|d| d.span),
        };
        if let Some(prev) = prev {
            let msg = format!(
                "`{name}` is already declared at {} (shadowing is not allowed)",
                self.place(prev, span)
            );
            self.report(Error::new(E0016, span, msg));
        }
    }

    // ------------------------------------------------------------ walking

    fn item(&mut self, item: &mut AstItem) {
        match item {
            AstItem::Fn(f) => self.func(f),
            AstItem::Struct(s) => self.struct_decl(s),
            AstItem::Enum(e) => {
                for v in &mut e.variants {
                    for f in &mut v.fields {
                        self.ty(&mut f.ty);
                    }
                }
                for m in &mut e.methods {
                    self.func(m);
                }
            }
            AstItem::Global(g) => {
                if let Some(t) = &mut g.ty {
                    self.ty(t);
                }
                self.expr(&mut g.init);
            }
            AstItem::ErrorSet(e) => {
                if let ast::ErrorSetKind::Merge(parts) = &mut e.kind {
                    for (name, span) in parts {
                        if let Some(c) = self.type_name(name, *span) {
                            *name = c;
                        }
                    }
                }
            }
            AstItem::Interface(i) => {
                for m in &mut i.methods {
                    self.func(m);
                }
            }
            AstItem::Test(t) => self.func(&mut t.func),
            AstItem::Link(_) | AstItem::CImport(_) => {}
        }
    }

    fn struct_decl(&mut self, s: &mut ast::StructDecl) {
        for f in &mut s.fields {
            self.ty(&mut f.ty);
            if let Some(d) = &mut f.default {
                self.expr(d);
            }
        }
        for m in &mut s.methods {
            self.func(m);
        }
    }

    fn func(&mut self, f: &mut ast::FnDecl) {
        self.shadowed.clear();
        self.bound.clear();
        for p in &mut f.params {
            if f.body.is_some() {
                self.bind(&p.name, p.span);
            }
            self.ty(&mut p.ty);
        }
        if let Some(t) = &mut f.ret {
            self.ty(t);
        }
        for b in &mut f.bounds {
            if let Some(c) = self.type_name(&b.iface, b.iface_span) {
                b.iface = c;
            }
        }
        if let Some(body) = &mut f.body {
            self.block(body);
        }
    }

    fn ty(&mut self, t: &mut ast::TypeExpr) {
        let span = t.span;
        match &mut t.kind {
            TypeExprKind::Named(n) | TypeExprKind::Dyn(n) => {
                if let Some(c) = self.type_name(n, span) {
                    *n = c;
                }
            }
            TypeExprKind::Generic(g, args) => {
                if let Some(c) = self.type_name(g, span) {
                    *g = c;
                }
                for a in args {
                    self.ty(a);
                }
            }
            TypeExprKind::ErrorUnion(set, payload) => {
                if let Some((s, sp)) = set
                    && let Some(c) = self.type_name(s, *sp)
                {
                    *s = c;
                }
                self.ty(payload);
            }
            TypeExprKind::Array(len, e) | TypeExprKind::Simd(len, e) => {
                if let ast::ArrayLen::Const(x) = len {
                    self.expr(x);
                }
                self.ty(e);
            }
            TypeExprKind::Slice(e, _)
            | TypeExprKind::CPtr(e)
            | TypeExprKind::Ptr(e, _)
            | TypeExprKind::Optional(e) => self.ty(e),
            TypeExprKind::Fn(params, ret) => {
                for p in params {
                    self.ty(p);
                }
                if let Some(r) = ret {
                    self.ty(r);
                }
            }
        }
    }

    fn block(&mut self, b: &mut ast::Block) {
        for s in &mut b.stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &mut ast::Stmt) {
        let span = s.span;
        match &mut s.kind {
            StmtKind::Let { name, ty, init, .. } => {
                if let Some(t) = ty {
                    self.ty(t);
                }
                self.expr(init);
                self.bind(name, span);
            }
            StmtKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            StmtKind::If {
                cond,
                capture,
                then,
                els,
                err_capture,
            } => {
                self.expr(cond);
                for (n, sp) in capture.iter().chain(err_capture.iter()) {
                    self.bind(n, *sp);
                }
                self.block(then);
                if let Some(e) = els {
                    self.stmt(e);
                }
            }
            StmtKind::While {
                cond,
                capture,
                body,
            } => {
                self.expr(cond);
                if let Some((n, sp)) = capture {
                    self.bind(n, *sp);
                }
                self.block(body);
            }
            StmtKind::ForEach {
                index,
                elem,
                seq,
                body,
            } => {
                self.expr(seq);
                for (n, sp) in index.iter().chain([&*elem]) {
                    self.bind(n, *sp);
                }
                self.block(body);
            }
            StmtKind::For {
                var,
                var_span,
                lo,
                hi,
                body,
            } => {
                self.expr(lo);
                self.expr(hi);
                self.bind(var, *var_span);
                self.block(body);
            }
            StmtKind::Break | StmtKind::Continue | StmtKind::Return(None) => {}
            StmtKind::Return(Some(e)) | StmtKind::Expr(e) => self.expr(e),
            StmtKind::Defer(inner) | StmtKind::ErrDefer(inner) => self.stmt(inner),
            StmtKind::Block(b) => self.block(b),
        }
    }

    fn arm_body(&mut self, b: &mut ArmBody) {
        match b {
            ArmBody::Expr(e) => self.expr(e),
            ArmBody::Block(b) => self.block(b),
        }
    }

    fn expr(&mut self, e: &mut ast::Expr) {
        let span = e.span;
        match &mut e.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Null
            | ExprKind::Str(_)
            | ExprKind::Char(_) => {}
            ExprKind::Ident(n) => match self.resolve_name(n, span) {
                Ok(Res::Item(c, _)) => *n = c,
                Ok(Res::Module(_)) => self.report(Error::new(
                    E0085,
                    span,
                    format!("`{n}` is a module, not a value (use one of its items: `{n}.name`)"),
                )),
                Ok(Res::Unresolved) => {}
                Err(err) => self.report(err),
            },
            ExprKind::Call { name, args } => {
                match self.resolve_name(name, span) {
                    Ok(Res::Item(c, _)) => *name = c,
                    Ok(Res::Module(_)) => self.report(Error::new(
                        E0085,
                        span,
                        format!("`{name}` is a module, not a function"),
                    )),
                    Ok(Res::Unresolved) => {}
                    Err(err) => self.report(err),
                }
                self.args(args);
            }
            ExprKind::CallExpr { callee, args } => {
                self.expr(callee);
                self.args(args);
            }
            ExprKind::MethodCall { base, name, args } => {
                self.args(args);
                let Some(mut segs) = expr_path(base) else {
                    self.expr(base);
                    return;
                };
                segs.push((name.clone(), span));
                match self.resolve_path(&segs) {
                    Ok((Res::Item(c, _), n)) if n == segs.len() => {
                        e.kind = ExprKind::Call {
                            name: c,
                            args: std::mem::take(args),
                        };
                    }
                    Ok((Res::Item(c, _), n)) => {
                        let first = segs[n - 1].1;
                        **base = rebuild(c, first, &segs[n..segs.len() - 1]);
                    }
                    Ok((Res::Module(_), _)) => {
                        let msg = format!("`{}` is a module, not a function", join(&segs));
                        self.report(Error::new(E0085, span, msg));
                    }
                    Ok((Res::Unresolved, _)) => {
                        if let Some(err) = self.unbound_parent(&segs) {
                            self.report(err);
                        }
                    }
                    Err(err) => self.report(err),
                }
            }
            ExprKind::Field { .. } => {
                let segs = expr_path(e).unwrap_or_default();
                if segs.is_empty() {
                    let ExprKind::Field { base, .. } = &mut e.kind else {
                        unreachable!()
                    };
                    self.expr(base);
                    return;
                }
                match self.resolve_path(&segs) {
                    Ok((Res::Item(c, _), n)) => *e = rebuild(c, segs[n - 1].1, &segs[n..]),
                    Ok((Res::Module(_), _)) => {
                        let msg = format!(
                            "`{}` is a module, not a value (use one of its items)",
                            join(&segs)
                        );
                        self.report(Error::new(E0085, span, msg));
                    }
                    Ok((Res::Unresolved, _)) => {
                        if let Some(err) = self.unbound_parent(&segs) {
                            self.report(err);
                        }
                    }
                    Err(err) => self.report(err),
                }
            }
            ExprKind::VariantLit {
                enum_name,
                variant,
                fields,
            } => {
                for f in fields.iter_mut() {
                    self.expr(&mut f.value);
                }
                let mut segs = split_path(enum_name, span);
                segs.push((variant.clone(), span));
                match self.resolve_path(&segs) {
                    Ok((Res::Item(c, Kind::Struct), n)) if n == segs.len() => {
                        let ty = ast::TypeExpr {
                            kind: TypeExprKind::Named(c),
                            span,
                            end: e.end,
                        };
                        e.kind = ExprKind::StructLit {
                            ty,
                            fields: std::mem::take(fields),
                        };
                    }
                    Ok((Res::Item(c, _), n)) if n == segs.len() - 1 => *enum_name = c,
                    Ok((Res::Item(..), n)) if n == segs.len() => {
                        let msg = format!("`{}` is not a struct", join(&segs));
                        self.report(Error::new(E0085, span, msg));
                    }
                    Ok((Res::Item(..), n)) => {
                        let msg = format!(
                            "`{}` is not a module, so `{}` is not an enum",
                            join(&segs[..n]),
                            enum_name
                        );
                        self.report(Error::new(E0085, span, msg));
                    }
                    Ok((Res::Module(_), _)) => {
                        let msg = format!("`{}` is a module, not a struct", join(&segs));
                        self.report(Error::new(E0085, span, msg));
                    }
                    Ok((Res::Unresolved, _)) if segs.len() > 2 => {
                        self.report(self.not_imported(&segs[0].0, span))
                    }
                    Ok((Res::Unresolved, _)) => {}
                    Err(err) => self.report(err),
                }
            }
            ExprKind::StructLit { ty, fields } => {
                self.ty(ty);
                for f in fields {
                    self.expr(&mut f.value);
                }
            }
            ExprKind::Builtin { args, .. } => self.args(args),
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Index {
                base: lhs,
                index: rhs,
            } => {
                self.expr(lhs);
                self.expr(rhs);
            }
            ExprKind::Unary { expr, .. }
            | ExprKind::AddrOf { expr, .. }
            | ExprKind::Deref(expr)
            | ExprKind::Try(expr)
            | ExprKind::Unwrap(expr)
            | ExprKind::Is { expr, .. }
            | ExprKind::Paren(expr) => self.expr(expr),
            ExprKind::Unreachable => {}
            ExprKind::OrElse { expr, body } => {
                self.expr(expr);
                self.arm_body(body);
            }
            ExprKind::Cast { expr, ty } => {
                self.expr(expr);
                self.ty(ty);
            }
            ExprKind::Slice { base, lo, hi } => {
                self.expr(base);
                for x in [lo, hi].into_iter().flatten() {
                    self.expr(x);
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for arm in arms {
                    for p in arm.variants.iter().flat_map(|v| v.fields.iter().flatten()) {
                        self.bind(&p.binding, p.binding_span);
                    }
                    self.arm_body(&mut arm.body);
                }
            }
            ExprKind::If { branches, els } => {
                for (cond, body) in branches {
                    self.expr(cond);
                    self.arm_body(body);
                }
                self.arm_body(els);
            }
            ExprKind::Catch {
                expr,
                capture,
                body,
            } => {
                self.expr(expr);
                if let Some((n, sp)) = capture {
                    self.bind(n, *sp);
                }
                self.arm_body(body);
            }
            ExprKind::ArrayRepeat { ty, value } => {
                self.ty(ty);
                self.expr(value);
            }
            ExprKind::ArrayLit { ty, elems } => {
                self.ty(ty);
                self.args(elems);
            }
            ExprKind::StructType(s) => self.struct_decl(s),
            ExprKind::Type(t) => self.ty(t),
        }
    }

    fn args(&mut self, args: &mut [ast::Expr]) {
        for a in args {
            self.expr(a);
        }
    }

    // ------------------------------------------------------------- cycles

    /// Report each import cycle at the import (or use) that closes it.
    fn check_cycles(&mut self) {
        let mut state = vec![0u8; self.modules.len()];
        let mut stack = Vec::new();
        self.visit(0, &mut state, &mut stack);
    }

    fn visit(&mut self, m: usize, state: &mut Vec<u8>, stack: &mut Vec<usize>) {
        state[m] = 1;
        stack.push(m);
        for (t, span) in self.edges[m].clone() {
            match state[t] {
                0 => self.visit(t, state, stack),
                1 => {
                    let i = stack.iter().position(|&x| x == t).unwrap();
                    let names: Vec<String> = stack[i..]
                        .iter()
                        .chain([&t])
                        .map(|&x| format!("`{}`", self.modules[x].path))
                        .collect();
                    self.report(Error::new(
                        E0083,
                        span,
                        format!("import cycle: {}", names.join(" -> ")),
                    ));
                }
                _ => {}
            }
        }
        stack.pop();
        state[m] = 2;
    }

    // -------------------------------------------------------------- merge

    /// One AST: the root module's items, then every other module's items
    /// with canonical names. Tests are numbered across the program.
    fn merge(&mut self) -> ast::File {
        let mut items = Vec::new();
        let mut tests = 0;
        for m in 0..self.modules.len() {
            let path = self.modules[m].path.clone();
            for i in 0..self.modules[m].files.len() {
                let f = self.modules[m].files[i];
                let ast = self.asts[f].take().unwrap();
                for mut item in ast.items {
                    match &mut item {
                        AstItem::Test(_) if self.files[f].std || self.files[f].dep => continue,
                        AstItem::Test(t) => {
                            t.func.name = canonical(&path, &format!("test#{tests}"));
                            t.module = path.clone();
                            tests += 1;
                        }
                        AstItem::Fn(x) => x.name = canonical(&path, &x.name),
                        AstItem::Struct(x) => x.name = canonical(&path, &x.name),
                        AstItem::Enum(x) => x.name = canonical(&path, &x.name),
                        AstItem::ErrorSet(x) => x.name = canonical(&path, &x.name),
                        AstItem::Interface(x) => x.name = canonical(&path, &x.name),
                        AstItem::Global(x) => x.name = canonical(&path, &x.name),
                        AstItem::Link(_) => {}
                        AstItem::CImport(_) => continue,
                    }
                    items.push(item);
                }
            }
        }
        ast::File {
            imports: Vec::new(),
            items,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: &[&str] = &["json", "os", "text", "time"];

    #[test]
    fn closest_std_module_picks_the_nearest() {
        assert_eq!(closest_std_module(NAMES, "tex"), Some("text"));
        assert_eq!(closest_std_module(NAMES, "txt"), Some("text"));
        assert_eq!(closest_std_module(NAMES, "jsno"), Some("json"));
    }

    #[test]
    fn closest_std_module_breaks_ties_by_length_then_name() {
        assert_eq!(closest_std_module(&["abc", "ab"], "abd"), Some("ab"));
        assert_eq!(closest_std_module(&["abd", "abc"], "abe"), Some("abc"));
    }

    #[test]
    fn closest_std_module_allows_three_edits_for_long_names() {
        assert_eq!(
            closest_std_module(&["process"], "procesxyz"),
            Some("process")
        );
        assert_eq!(closest_std_module(&["fs"], "xyz"), None);
    }

    #[test]
    fn closest_std_module_gives_nothing_when_far() {
        assert_eq!(closest_std_module(NAMES, "zzzzzz"), None);
        assert_eq!(closest_std_module(NAMES, "string"), None);
        assert_eq!(closest_std_module(NAMES, "io"), None);
    }
}
