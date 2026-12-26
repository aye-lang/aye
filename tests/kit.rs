//! Tests of the kit (`kit/`, packages written in Aye).
//!
//! - `image_units`: `aye test kit/image` from the repository root runs the
//!   `test` blocks of the image package (dweller's decoders and their
//!   fixtures in `kit/image/testdata/`); it must pass with `; 0 failed;`,
//!   as `dev_units` in `tests/framework.rs` runs `framework/dev`.
//! - `image_path_dependency`: a temporary app with
//!   `image = { path = "<repository>/kit/image" }` decodes one PNG fixture
//!   and prints its width and height, and `aye doc --signatures image` from
//!   the app's directory names `decode`.
//! - `image_without_turbojpeg`: `aye test --no-link libturbojpeg kit/image`
//!   builds the package as where libturbojpeg is not installed: every test
//!   passes, the TurboJPEG tests print that they are skipped, and the
//!   `Unsupported` test of `encodeJpeg` runs.
//! - `image_turbojpeg_no_leak` (Linux): the `encodeJpeg` tests built with
//!   AddressSanitizer, whose LeakSanitizer sees TurboJPEG's own `malloc`s
//!   (the test allocator does not): a handle left undestroyed on any path
//!   fails it.
//! - `image_bad_inputs_asan` (Linux): the tests of `kit/image/testdata/bad/`
//!   (`bad_test.aye`) built with AddressSanitizer: every bad file gives its
//!   error with no out-of-bounds access or leak that the sanitizer sees.
//! - `packages_check_for_wasm`: a program that imports the image or the
//!   tensor package passes `aye check --target wasm32-freestanding`, as the
//!   programs of `site/demos` need.
//! - `image_doc_signatures`: in such an app, `aye doc --signatures image`
//!   prints the API of decision 5 (`docs/decisions.md`, "The image package
//!   (P5)") and nothing else public, each declaration under a `///` line.
//! - `tensor_units`: `aye test kit/tensor` from the repository root runs
//!   the `test` blocks of the tensor package (decision 4 of
//!   `docs/decisions.md`, "The tensor package (P6)"); it must pass with
//!   `; 0 failed;`.
//! - `tensor_doc_signatures`: in an app with
//!   `tensor = { path = "<repository>/kit/tensor" }`, `aye doc --signatures
//!   tensor` prints `TensorError`, `Rng`, `Param` and `Tape`, each under a `///`
//!   line.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn image_units() {
    let out = Command::new(env!("CARGO_BIN_EXE_aye"))
        .current_dir(root())
        .arg("test")
        .arg(root().join("kit").join("image"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("; 0 failed;"),
        "aye test failed:\n{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn image_without_turbojpeg() {
    let out = Command::new(env!("CARGO_BIN_EXE_aye"))
        .current_dir(root())
        .args(["test", "--no-link", "libturbojpeg", "--json"])
        .arg(root().join("kit").join("image"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let all = format!("{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(
        out.status.success() && stdout.contains("\"failed\":0}"),
        "aye test --no-link libturbojpeg failed:\n{all}"
    );
    assert!(
        stdout.contains("\"stdout\":\"Unsupported without libturbojpeg\\n\""),
        "the Unsupported test of encodeJpeg did not run:\n{all}"
    );
    assert!(
        stdout.matches("skipped: no libturbojpeg").count() >= 3,
        "the TurboJPEG tests were not skipped:\n{all}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn image_turbojpeg_no_leak() {
    let out = Command::new(env!("CARGO_BIN_EXE_aye"))
        .current_dir(root())
        .args([
            "test",
            "--filter",
            "encodeJpeg",
            "--cflags",
            "-fsanitize=address",
        ])
        .arg(root().join("kit").join("image"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("; 0 failed;") && !stdout.contains("LeakSanitizer"),
        "aye test with AddressSanitizer failed:\n{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn image_bad_inputs_asan() {
    let out = Command::new(env!("CARGO_BIN_EXE_aye"))
        .current_dir(root())
        .args([
            "test",
            "--filter",
            "bad inputs",
            "--cflags",
            "-fsanitize=address",
        ])
        .arg(root().join("kit").join("image"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success()
            && stdout.contains("3 passed; 0 failed;")
            && !stdout.contains("Sanitizer")
            && !stderr.contains("Sanitizer"),
        "the bad-input tests with AddressSanitizer failed:\n{stdout}{stderr}"
    );
}

/// A temporary directory, removed when dropped.
struct TempApp {
    dir: PathBuf,
}

impl TempApp {
    fn new(name: &str) -> TempApp {
        let dir = std::env::temp_dir().join(format!("aye-kit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempApp { dir }
    }

    fn aye(&self, args: &[&str]) -> (String, String, bool) {
        let out = Command::new(env!("CARGO_BIN_EXE_aye"))
            .current_dir(&self.dir)
            .args(args)
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.success(),
        )
    }
}

impl Drop for TempApp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn image_path_dependency() {
    let app = TempApp::new("image-app");
    let image = root().join("kit/image");
    let fixture = image.join("testdata/png_pil_rgba.png");
    std::fs::write(
        app.dir.join("aye.toml"),
        format!(
            "name = \"thumbs\"\n\n[deps]\nimage = {{ path = \"{}\" }}\n",
            image.display()
        ),
    )
    .unwrap();
    std::fs::write(
        app.dir.join("main.aye"),
        format!(
            "import std\nimport image\n\n\
             pub fn main() !void {{\n\
             \x20   var gpa = std.heap.General.init()\n\
             \x20   defer gpa.deinit()\n\
             \x20   let alloc = gpa.allocator()\n\
             \x20   let data = try std.fs.readFile(alloc, \"{}\")\n\
             \x20   defer alloc.free(data)\n\
             \x20   var img = try image.decode(alloc, data)\n\
             \x20   defer img.deinit(alloc)\n\
             \x20   @print(img.width)\n\
             \x20   @print(\" \")\n\
             \x20   @println(img.height)\n\
             }}\n",
            fixture.display()
        ),
    )
    .unwrap();
    let (out, err, ok) = app.aye(&["run", "."]);
    assert!(ok, "aye run failed:\n{out}{err}");
    assert_eq!(out, "40 30\n", "stderr:\n{err}");
    let (out, err, ok) = app.aye(&["doc", "--signatures", "image"]);
    assert!(ok, "aye doc failed:\n{out}{err}");
    assert!(out.contains("fn decode("), "no `decode` in:\n{out}");
}

/// Programs for the browser can use the packages. wasm32-freestanding has no
/// files: a test file that is not named `*_test.aye` is compiled into the
/// program, and its `std.fs` is an error there.
#[test]
fn packages_check_for_wasm() {
    let programs = [
        (
            "image",
            "import image\n\npub fn main() {\n    @println(image.fit(image.Size { width: 40, height: 30 }, 20).width)\n}\n",
        ),
        (
            "tensor",
            "import tensor\n\npub fn main() {\n    var rng = tensor.Rng.init(1)\n    @println(rng.uniform(0.0, 1.0))\n}\n",
        ),
    ];
    for (name, main) in programs {
        let app = TempApp::new(&format!("{name}-wasm"));
        std::fs::write(
            app.dir.join("aye.toml"),
            format!(
                "name = \"app\"\n\n[deps]\n{name} = {{ path = \"{}\" }}\n",
                root().join("kit").join(name).display()
            ),
        )
        .unwrap();
        std::fs::write(app.dir.join("main.aye"), main).unwrap();
        let (out, err, ok) = app.aye(&["check", "--target", "wasm32-freestanding", "."]);
        assert!(ok, "{name}: aye check failed:\n{out}{err}");
    }
}

/// The public names of the image package (decision 5's draft, as far as
/// P5.S6 builds it, with `dimensions` and `thumbnail` of P5.S11b): the
/// start of each declaration as `aye doc --signatures` prints it.
const IMAGE_API: &[&str] = &[
    "pub enum Layout {",
    "pub fn channels(layout: Layout) usize",
    "pub struct Size {",
    "pub struct Image {",
    "pub fn deinit(self: *Self, alloc: Allocator)",
    "pub error ImageError {",
    "pub enum Format {",
    "pub fn sniff(data: []u8) Format",
    "pub fn decode(alloc: Allocator, data: []u8) ImageError!Image",
    "pub fn decodeScaled(alloc: Allocator, data: []u8, max_side: usize) ImageError!Image",
    "pub fn dimensions(data: []u8) ImageError!Size",
    "pub fn thumbnail(alloc: Allocator, data: []u8, max_side: usize) ImageError!Image",
    "pub fn fit(size: Size, max_side: usize) Size",
    "pub fn resize(alloc: Allocator, src: *Image, size: Size) ImageError!Image",
    "pub fn convert(alloc: Allocator, src: *Image, layout: Layout) ImageError!Image",
    "pub fn encodePng(alloc: Allocator, img: *Image) ImageError![]mut u8",
    "pub fn encodeJpeg(alloc: Allocator, img: *Image, quality: u8) ImageError![]mut u8",
];

#[test]
fn image_doc_signatures() {
    let app = TempApp::new("image-doc");
    std::fs::write(
        app.dir.join("aye.toml"),
        format!(
            "name = \"thumbs\"\n\n[deps]\nimage = {{ path = \"{}\" }}\n",
            root().join("kit/image").display()
        ),
    )
    .unwrap();
    std::fs::write(
        app.dir.join("main.aye"),
        "import image\n\npub fn main() {}\n",
    )
    .unwrap();
    let (out, err, ok) = app.aye(&["doc", "--signatures", "image"]);
    assert!(ok, "aye doc failed:\n{out}{err}");
    let lines: Vec<&str> = out.lines().map(str::trim_start).collect();
    for name in IMAGE_API {
        assert!(
            lines.iter().any(|l| l.starts_with(name)),
            "no `{name}` in:\n{out}"
        );
    }
    for (i, line) in lines.iter().enumerate() {
        if !line.starts_with("pub ") {
            continue;
        }
        assert!(
            IMAGE_API.iter().any(|name| line.starts_with(name)),
            "`{line}` is public but not in the API:\n{out}"
        );
        assert!(
            i > 0 && lines[i - 1].starts_with("///"),
            "`{line}` has no doc comment:\n{out}"
        );
    }
}

#[test]
fn tensor_units() {
    let out = Command::new(env!("CARGO_BIN_EXE_aye"))
        .current_dir(root())
        .arg("test")
        .arg(root().join("kit").join("tensor"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("; 0 failed;"),
        "aye test failed:\n{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The declarations of the tensor package so far (decision 4's draft, as
/// far as P6.S3 builds it), as `aye doc --signatures` prints them.
const TENSOR_API: &[&str] = &[
    "pub error TensorError { OutOfMemory, Shape, Invalid }",
    "pub struct Rng {",
    "pub fn init(seed: u64) Rng",
    "pub fn uniform(self: *mut Self, lo: f32, hi: f32) f32",
    "pub fn shuffle(self: *mut Self, items: []mut u32)",
    "pub struct Param {",
    "pub fn init(alloc: Allocator, rows: usize, cols: usize, rng: *mut Rng) TensorError!Param",
    "pub fn deinit(self: *mut Self, alloc: Allocator)",
    "pub struct Adam {",
    "pub fn init(alloc: Allocator, params: []*mut Param, lr: f32) TensorError!Adam",
    "pub fn step(self: *mut Self)",
    "pub struct Tape {",
    "pub fn init(alloc: Allocator) Tape",
    "pub fn reset(self: *mut Self)",
    "pub fn deinit(self: *mut Self)",
    // P6.S4: `Var` and the forward operations.
    "pub fn input(self: *mut Self, data: []f32, rows: usize, cols: usize) TensorError!Var",
    "pub fn param(self: *mut Self, p: *mut Param) TensorError!Var",
    // P6.S5: `backward`.
    "pub fn backward(self: *mut Self, loss: Var) TensorError!void",
    "pub struct Var {",
    "pub fn matmul(self: Self, other: Var) TensorError!Var",
    "pub fn addRow(self: Self, row: Var) TensorError!Var",
    "pub fn relu(self: Self) TensorError!Var",
    "pub fn crossEntropy(self: Self, labels: []u32) TensorError!Var",
    "pub fn value(self: Self) []f32",
    "pub fn rows(self: Self) usize",
    "pub fn cols(self: Self) usize",
    "pub fn argmaxRows(logits: []f32, rows: usize, cols: usize, out: []mut u32) TensorError!void",
];

#[test]
fn tensor_doc_signatures() {
    let app = TempApp::new("tensor-doc");
    std::fs::write(
        app.dir.join("aye.toml"),
        format!(
            "name = \"train\"\n\n[deps]\ntensor = {{ path = \"{}\" }}\n",
            root().join("kit/tensor").display()
        ),
    )
    .unwrap();
    std::fs::write(
        app.dir.join("main.aye"),
        "import tensor\n\npub fn main() {\n    var rng = tensor.Rng.init(1)\n    @println(rng.uniform(0.0, 1.0))\n}\n",
    )
    .unwrap();
    let (out, err, ok) = app.aye(&["run", "."]);
    assert!(ok, "aye run failed:\n{out}{err}");
    // `@println` of an f32 prints six significant digits.
    assert_eq!(out, "0.328936\n", "stderr:\n{err}");
    let (out, err, ok) = app.aye(&["doc", "--signatures", "tensor"]);
    assert!(ok, "aye doc failed:\n{out}{err}");
    let lines: Vec<&str> = out.lines().map(str::trim_start).collect();
    for name in TENSOR_API {
        assert!(
            lines.iter().any(|l| l.starts_with(name)),
            "no `{name}` in:\n{out}"
        );
    }
    for (i, line) in lines.iter().enumerate() {
        if !line.starts_with("pub ") {
            continue;
        }
        assert!(
            TENSOR_API.iter().any(|name| line.starts_with(name)),
            "`{line}` is public but not in the API:\n{out}"
        );
        assert!(
            i > 0 && lines[i - 1].starts_with("///"),
            "`{line}` has no doc comment:\n{out}"
        );
    }
}
