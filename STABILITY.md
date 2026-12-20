# What stays stable

From 1.0, ortho follows [semantic versioning](https://semver.org/): what this
page lists as stable changes only in a new major version, 2.0. A minor
release, 1.1, adds; a patch release, 1.0.1, fixes. Every change a user
could notice is in the release notes.

## Stable

**The commands and their options.** `render`, `check`, `init` and `lsp`,
each option the README's [Commands](README.md#commands) lists, and what it
means. A 1.x release may add a command or an option, and a value to one, such
as a theme; it renames or removes none.

**Exit codes.** `ortho check` exits 0 when the model passes, 1 on any error
or warning, and 2 when the files cannot be read. `render`, `init` and `lsp`
exit 0 when they succeed and 1 when they do not.

**The names of the files `render` writes.** A view is written to a file
named after it, by the rule in [Commands](README.md#commands): `view
<logical> 'Logical view'` to `logical.svg`, else `view 'Logical view'` to
`logical-view.svg`, and a `GridView` of requirements to `.md`. Upgrading
writes the same files, so a folder of diagrams committed beside the model
keeps its names and links.

**The SysML v2 that [LANGUAGE.md](LANGUAGE.md) describes.** A model written
as that page says, which ortho 1.0 reads with no errors, is read with no
errors by every 1.x, and draws the same views. ortho adds what it reads and
draws. The one exception is the standard: where ortho failed to report what
SysML v2 forbids, a release may start reporting it as an error, since the
model was never valid SysML v2.

**Problems and their codes.** `render` and `check` say a problem in a line
of its own as `<file> line <n>: <message>`, which editors and scripts read.
`check` puts its level before it, `Error:`, `Warning:` or `Note:`, and its
code after it, such as `[unrefined-use-case]`, as the README's
[Problem codes](README.md#problem-codes) table lists them. A code keeps
its meaning and its level, error, warning or note, and is never reused for
another problem. A minor release may add codes, warnings among them, so a
model that passed `check` may fail it after an upgrade: each new code is named
in the release notes, and a pipeline that pins its version (see [Not
stable](#not-stable)) upgrades when it chooses. A patch release adds no
warning. New errors, for what SysML v2 forbids, may come in any release, as
above. `--format github` gives the
annotations GitHub Actions reads. The JSON of `--format json` keeps
`"format": 1`, and the fields that version has, through 1.x; a new field may
appear beside them.

**`ortho lsp` speaks the Language Server Protocol** over stdin and stdout, so
an editor set up to start it keeps working.

## Not stable

These may change in any release, and the release notes say when they do.

- **How a view looks.** Layout, sizes, colours and the words inside an SVG or
  a requirements table may change as ortho draws better. Since the README's
  CI recipe fails when a diagram changes, pin the version there
  (`releases/download/v1.0.0/` in place of `releases/latest/download/`) and
  upgrade on purpose, committing the diagrams it redraws.
- **The wording of a message.** Act on a problem's code, not on its text.
- **Everything `render` prints but the problems,** such as its `Wrote …`
  lines.
- **The AI instructions `ortho init` writes,** and the example models it
  copies. They follow what ortho reads; `--force` brings them up to date.
- **The editor extensions** and the live preview. The VS Code extension
  bundles its own ortho, and the Zed extension downloads the latest, so each
  release of an extension is made with the ortho it runs.
- **The Rust library** the `ortho` crate builds the binary from. It is
  published so `cargo install ortho` works, not to be used as a library; its
  modules may change in any release.
- **The systems ortho is built for,** and the Rust version it needs to build
  (`rust-version` in Cargo.toml).

## Support

Fixes, security fixes too, go into the latest release only
([SECURITY.md](SECURITY.md)). A model that 1.0 reads with no errors should be
read with no errors by the latest 1.x; if it is not, and this page says it
should be, that is a bug,
and an [issue](https://github.com/ola-coding/ortho/issues) is welcome.
