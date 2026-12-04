Work in the current directory and write the program as a Cargo package
named `thumb` with one binary: `Cargo.toml` and `src/main.rs` (more files
if you like). You may use crates. In Bash you can run only `cargo`
commands, for example `cargo init --name thumb`, `cargo add <crate>`,
`cargo check` and `cargo build --release`. Each Bash call must be one
`cargo` command: `&&`, `;`, pipes and other commands are refused. The
program is built with `cargo build --release` in this directory. Stop
when it builds and you believe the program meets every requirement.

The network is available: `cargo add` and `cargo build` download crates
from crates.io. The setup installs no crate.
