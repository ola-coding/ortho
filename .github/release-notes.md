<!-- Notes for ortho 1.0.0: the Release workflow puts them above the list of pull requests, but only while this first line names the version it releases. -->
ortho 1.0.0 is the first release with a promise: what [STABILITY.md](https://github.com/ola-coding/ortho/blob/main/STABILITY.md) lists stays as it is through every 1.x. Models that 1.0 reads without errors keep working, and so do the commands, exit codes, file names and problem codes your scripts and CI rely on.

## What's new

- **`ortho check`** gives a model a pass or a fail, for CI and for agents. It writes nothing and lists every problem with its file, line and a stable code such as `[unrefined-use-case]`. It exits 1 on an error (what SysML v2 forbids) or a warning (a valid model that is not consistent or finished), 2 when the files can't be read, and 0 otherwise. `--format json` is for agents, `--format github` puts the problems on the lines of a pull request. The codes are listed in the [README](https://github.com/ola-coding/ortho#problem-codes).
- **Zoom in the VS Code preview** (#71): a diagram opens fitted to the panel. A picker sets 50% to 400%, and Ctrl+wheel or a pinch zooms around the pointer. The header stays in view, on one row.
- **AI instructions use `ortho check`:** the files `ortho init` and the extension write tell agents to run it after each change. Run `ortho init --force` to update yours.
- **Shorter docs,** each with one purpose, and a pitch deck that shows all three example models.

## Get it

- **VS Code:** update the Ortho extension from the Marketplace or Open VSX; it carries ortho 1.0.0.
- **Command line:** `cargo install ortho`, or download an archive below for Linux, Windows or macOS (SHA-256 sums in `SHA256SUMS`).
- **In CI,** pin the version: views may be redrawn in any release.
