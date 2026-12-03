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
//! - `image_doc_signatures`: in such an app, `aye doc --signatures image`
//!   prints the API of decision 5 (`docs/decisions.md`, "The image package
//!   (P5)") and nothing else public, each declaration under a `///` line.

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

/// The public names of the image package (decision 5's draft, as far as
/// P5.S4 builds it): the start of each declaration as `aye doc
/// --signatures` prints it.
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
    "pub fn fit(size: Size, max_side: usize) Size",
    "pub fn resize(alloc: Allocator, src: *Image, size: Size) ImageError!Image",
    "pub fn convert(alloc: Allocator, src: *Image, layout: Layout) ImageError!Image",
    "pub fn encodePng(alloc: Allocator, img: *Image) ImageError![]mut u8",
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
