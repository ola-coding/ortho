# What stays the same

ortho uses [semantic versioning](https://semver.org/). The items below change only
in version 2.0. A minor release (1.1) adds functions. A patch release (1.0.1)
corrects mistakes. The release notes tell about all changes.

## Stable

- **Commands, options and exit codes,** as in [Commands](README.md#commands). A 1.x
  release can add to them, but does not remove or rename them.
- **The names of the files** that `render` writes.
- **The links of a website** from `site`: `index.html#logical-view.svg` to a view, and
  `<url>/<file>#L<line>` to a line.
- **The SysML v2 in [LANGUAGE.md](LANGUAGE.md).** If ortho 1.0 reads a model without
  errors, all 1.x releases do, and draw the same views. There is one exception: a
  release can start to report something that SysML v2 does not permit.
- **Problem codes.** A [code](LANGUAGE.md#problem-codes) keeps its meaning and its
  level. A minor release can add warnings, so a model can fail `check` after an
  upgrade. A patch release does not add warnings.
- **The format of a problem:** `<file> line <n>: <message>`. `check` puts the level
  before it and the code after it.
- **The JSON of `check`.** It keeps `"format": 1` and its fields. A release can add
  fields.
- **`ortho lsp`** uses the Language Server Protocol on stdin and stdout.

## Not stable

These can change in all releases:

- how a diagram, a table or the website looks. Thus, [use one
  version](README.md#in-ci) in CI.
- the text of a message. Use the code instead.
- all other output of `render`, `site` and `import`
- the model that `import` writes
- the instructions and examples that `init` writes. `ortho init --force` updates
  them.
- the editor extensions and the live preview
- the Rust library, which is only for `cargo install ortho`
- the systems that ortho is built for, and the necessary Rust version

## Support

Only the latest release gets corrections. If a model has no errors in 1.0, but has
errors in the latest 1.x, [tell us](https://github.com/ola-coding/ortho/issues).
