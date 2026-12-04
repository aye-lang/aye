Work in the current directory and write the program as a Go module named
`thumb`: `go.mod` and `main.go` (more files if you like). You may use
third-party modules. In Bash you can run only `go` commands, for example
`go mod init thumb`, `go get <module>`, `go build`, `go vet .` and
`go mod tidy`. Each Bash call must be one `go` command: `&&`, `;`, pipes
and other commands are refused. The program is built with `go build` in
this directory. Stop when `go build` succeeds and you believe the program
meets every requirement.

The network is available: `go get` and `go mod tidy` download modules
from the Go module proxy. The setup installs no module outside the
standard library.
