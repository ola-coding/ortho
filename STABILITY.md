# What stays stable

From 1.0, ortho follows [semantic versioning](https://semver.org/): what this
page lists as stable changes only in a new major version, 2.0. A minor
release, 1.1, adds; a patch release, 1.0.1, fixes. Every change a user
could notice is in the release notes.

## Stable

- **The commands, their options and exit codes,** as the README's
  [Commands](README.md#commands) lists them. A 1.x release may add a
  command, an option or a value, such as a theme, but renames or removes
  none.
- **The names of the files `render` writes,** by the rule in
  [Commands](README.md#commands), so a folder of diagrams committed beside
  the model keeps its names and links.
- **The page `site` writes:** `index.html`, a link to a view by the name of
  its file, `index.html#logical-view.svg`, and a line opened at
  `<url>/<file>#L<line>`, so a link to the site, and a workflow that
  publishes it, keep working.
- **The SysML v2 that [LANGUAGE.md](LANGUAGE.md) describes.** A model that
  ortho 1.0 reads with no errors is read with no errors by every 1.x, and
  draws the same views. The one exception is the standard: where ortho failed
  to report what SysML v2 forbids, any release may start reporting it as an
  error, since the model was never valid SysML v2.
- **Problems and their codes.** A problem is a line of its own,
  `<file> line <n>: <message>`, which editors and scripts read; `check` puts
  its level before it and its [code](LANGUAGE.md#problem-codes) after it. A
  code keeps its meaning and its level, and is never reused. A minor release
  may add codes, warnings among them, so a model that passed `check` may fail
  it after an upgrade; each new code is named in the release notes, and a
  patch release adds no warning. The JSON of `--format json` keeps
  `"format": 1` and its fields through 1.x; a new field may appear beside
  them.
- **`ortho lsp` speaks the Language Server Protocol** over stdin and stdout,
  so an editor set up to start it keeps working.

## Not stable

These may change in any release, and the release notes say when they do.

- **How a view looks:** layout, sizes, colours and the words inside an SVG or
  a requirements table, and how the page `site` writes looks and is moved
  around in. So [pin the version](README.md#in-ci) in CI.
- **The wording of a message.** Act on a problem's code, not on its text.
- **Everything `render`, `site` and `import` print but the problems,** such
  as their `Wrote …` lines.
- **The model `ortho import` writes** from a ReqIF file or a sheet, which is
  the source from then on.
- **The AI instructions and examples `ortho init` writes.** `--force` brings
  them up to date.
- **The editor extensions** and the live preview, each released with the
  ortho it runs.
- **The Rust library** the binary is built from, published only so that
  `cargo install ortho` works.
- **The systems ortho is built for,** and the Rust version it needs.

## Support

Fixes, security fixes too, go into the latest release only
([SECURITY.md](SECURITY.md)). A model that 1.0 reads with no errors, and the
latest 1.x does not, is a bug: an
[issue](https://github.com/ola-coding/ortho/issues) is welcome.
