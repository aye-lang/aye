Write a Rust binary crate in the current directory with `Cargo.toml`,
`Cargo.lock` and `src/main.rs`. Crates from crates.io are available,
including ndarray, candle-core and burn with CPU backends. Keep the
binary independent of libtorch. PyTorch is measured separately. Each
Bash call must be one `cargo` command. The checker builds with
`cargo build --release`.
