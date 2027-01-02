# Develop ortho

This page is for people and agents that change ortho. It gives the map of the code,
the decisions, and how to work, release and plan. The comment at the top of each
source file tells how that file works.

## The code

ortho is one Rust program. It does not need other programs.

```text
.sysml text
  → parse      parser and name resolution             src/parser/
  → extract    one extractor for each type of view    src/diagrams/
  → layout     ELK, or the layout of ortho            src/layout/
  → render     SVG or Markdown, written as text       src/render/
```

| Path | What it does |
|---|---|
| `src/main.rs` | the commands |
| `src/parser/grammar.rs`, `lexer.rs` | the grammar. A file stops at its first syntax error. |
| `src/parser/scope.rs`, `names.rs` | name resolution, and names that name nothing |
| `src/parser/validator.rs` | the rules that the grammar cannot check, and the warnings |
| `src/model/views.rs` | the type, file name and level of each view |
| `src/model/library.rs`, `units.rs` | the names and units of the standard library, generated |
| `src/model/evaluate.rs`, `verdict.rs` | values with units, and if a requirement is met |
| `src/pipeline.rs` | runs the steps for each view |
| `src/check.rs` | `ortho check`, and the problem codes (`CODES`) |
| `src/site/` | `ortho site`: one page with nothing to download |
| `src/lsp/` | `ortho lsp`, and its live preview on `127.0.0.1` |
| `src/init/` | `ortho init`: the AI instructions and examples |
| `src/import/` | `ortho import`: ReqIF, Excel and CSV |
| `editors/vscode/`, `editors/zed/` | the extensions |
| `xtask/` | the tasks of the repository |

## Decisions

### The standard comes first

The SysML v2 standard comes before the six views and before our conventions. Before
you call something an error, look in the text of the standard, its grammar, and OMG's
pilot implementation. The examples from OMG come before those of other tools.

- **An error** is something that the standard does not permit. ortho then draws
  nothing.
- **A warning** is a rule of our method: two views do not agree, or something is not
  complete. ortho draws the model. An agent then does not delete a line to remove an
  error.
- **Do not refuse a correct model.** This is worse than a typing error that ortho does
  not find. Thus, ortho does not report a name that can come from a part of the library
  that it does not know.
- **Do not show *met* if it is not certain.** If ortho does not know a value, the table
  gives the reason.
- **A wrong unit** is a warning, because OMG's pilot implementation does not check it.
- **The parser is our own,** from the specification. The pilot implementation has the
  EPL license, and other parsers do not give the data that the views need.

ortho reads `variation` and `variant` (§7.6), but does not use them.

### Layout

- **The page is landscape A4.** Names of 12 px must print at 6 pt or more. This gives
  a maximum of 1570 × 1077 px (`src/render/page.rs`).
- **ELK** makes the implementation, physical and deployment views, and the state
  machines. ortho makes the other views, because their shape is fixed.
- **ortho changes what ELK does badly.** Long rows become a grid, and layers become bands
  of equal width. ortho makes the physical view in two directions, and uses the better one.
- **ortho measures text without a browser,** with the widths of Arial and DejaVu Sans.
  Do not use the number of characters.
- **A function and its part are not joined by a line,** because the two would have to be
  in one view. The part has a list instead.
- **Each box, line and port has the file and line** of its declaration. The previews
  use this for a click.
- **A theme changes only colors.**

### Levels

SysML v2 has views in views (§7.26.5), but no navigation between diagrams. Thus, the
views in the model tell where the levels are, and only the mark is from ortho.

- **The mark is `Drone ›`:** below the name of a box, or in the corner of a package. It
  names the view, for a reader on paper. We did not use the symbols of UML, because
  they look like ports.
- **One click opens a level.** If a box has no level, a click opens its line. Other
  tools open a box in place. An SVG file would then depend on what a person clicked.
- **A level has the same type of view.** The deployment view has no levels, because it
  exposes allocations, not devices.
- **A line into a closed part ends at the path,** `radio.rf`, because two parts can have
  ports with the same name.

### One file for each view

Each example has one file for each view. A file refers only to these:

```text
logical, requirements     →  use case
implementation, physical  →  logical, use case, requirements
deployment                →  implementation, physical, requirements
process                   →  implementation, use case
```

The tests load each view with only these files.

### Importing requirements

The import is done one time, and there is no export. Teams that move to SysML v2 do not
keep the requirements in two places.

- A specification or a sheet becomes a package. A heading becomes a package in it.
- The ID is the ID from the tool. The title is the title from the tool. We do not make a
  title from the text, because too many were the same.
- A draft or new requirement becomes open, and a proposed one TBC. An approved one has no
  status. A rejected, obsolete or deleted one is not imported.
- ortho writes only the links that SysML v2 has. A *satisfies* link between two
  requirements becomes a derivation, because in SysML v2 only the design satisfies a
  requirement. A planned verification method becomes a case, `'Verify KET-12'`.
- The report tells what ortho did not import.
- In a sheet, ortho finds the columns by their English headers. A row without an ID gets
  `'Row 12'`.

### The website and the previews

- The website is one file, so that a company can publish it internally. GitHub shows the
  HTML files of a repository as text, so the website needs Pages or a download.
- The website and the Zed preview use the scripts of the VS Code preview.
- The preview of `ortho lsp` is a page in the browser, because Zed has no panel for
  extensions. It refuses requests from other hosts and pages.
- `ortho lsp` refuses a rename that gives the model more errors.

### Decided against

- **A bot that puts diagrams in pull requests.** GitHub shows the SVG files before and
  after, and the bot needs write access.
- **A full connection that lights up on hover.** One line already goes from port to port.

## Work on the code

You need Rust. `rust-toolchain.toml` gives the version.

```sh
cargo build                         # target/debug/ortho
cargo test                          # all tests, but not the models from OMG
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask                         # list all tasks
cargo xtask render-examples         # draw the examples and tests/views/ again
cargo xtask vscode-grammar          # update the copies in the VS Code extension
cargo xtask zed-grammar             # update the Zed colors, and the copies in src/
cargo xtask omg-models              # get the models from OMG
cargo test -- --ignored             # count how many of them load: 252
cargo xtask pilot-check             # check our models with OMG's pilot (Java 21)
cargo xtask deck                    # make the pitch deck
```

Changes go to `main` only through a pull request, after CI is successful. The comment in
`.github/workflows/ci.yml` tells what CI does. On `main`, CI also publishes the deck and
the websites of the examples. Dependabot makes monthly updates.

- **Copies.** The extensions and `src/init/assets/` contain copies of LANGUAGE.md,
  VIEWS.md, `ai/` and the examples, because their packages contain only their own folder.
  Change the original, and run the two `-grammar` tasks.
- **A new keyword** goes in `KEYWORDS` in `lexer.rs`. Then run the same two tasks.
- **A change to a diagram.** Look at all three examples. `tests/views/` has views for what
  the examples do not show. Draw the examples again before you make the deck.
- **ELK** has a fixed version, because a new one moves all diagrams. After an update, run
  `render-examples` to see what moved.
- **OMG's models and pilot** have the EPL license, so we download them and do not commit
  them. Use the same release of the two. The check accepts one warning, on `satisfy` lines:
  *Duplicate of inherited member name 'this'*. It is a defect in the library
  ([issue 832](https://github.com/Systems-Modeling/SysML-v2-Pilot-Implementation/issues/832)).
- **The units** come from the library, without eight that have a wrong dimension there. The
  tonne and the astronomical unit are corrected.
- **The VS Code extension** is JavaScript without a build step. Run `npm ci`, press F5, and
  set **Ortho: Path** to `target/debug/ortho`. Set `ORTHO_BIN` for `npm test`. Its version
  is the version of ortho. Its README shows a picture from one commit: if you change the
  picture, change the URL.
- **The Zed extension** is a Rust crate for WebAssembly. To try it, run *zed: install dev
  extension* on `editors/zed`, and set `lsp.ortho.binary.path`. On Windows, use a copy
  outside WSL.

## Documentation

Each topic has one home. Link to it, and do not write it again.

| File | Reader | Topic |
|---|---|---|
| README.md | new users | what ortho is, install, commands, CI |
| VIEWS.md | people and agents that make a model | the method: what belongs in each view, names and text |
| LANGUAGE.md | people and agents that write SysML v2 | what to write, what ortho draws, problem codes |
| `ai/WORKFLOW.md` | agents | how to ask, draft, check and review |
| `ai/MISTAKES.md` | agents | tested mistakes that ortho does not report or explain |
| STABILITY.md | users that upgrade | what stays the same |
| SECURITY.md | people that find a vulnerability | how to report it |
| DEVELOPMENT.md | developers | the code, decisions, releases, backlog |
| `editors/*/README.md` | users of an editor | the page in the store |

`ortho init` and the VS Code extension give agents VIEWS.md, LANGUAGE.md and `ai/`. The
options of a command are in `ortho <command> --help`. What changed is in the release notes
and `editors/vscode/CHANGELOG.md`.

Write in Simplified Technical English (ASD-STE100):

- Use a maximum of 20 words in an instruction, and 25 in other sentences.
- Write one instruction or one fact in each sentence. Put the condition first.
- Use the active voice and the present tense.
- Use one word for one thing. Use short, usual words.

## Release

1. In a pull request, set the version in `Cargo.toml` and `editors/vscode/package.json`.
   Write the notes in `.github/release-notes.md`, with the version in the first line, and in
   `editors/vscode/CHANGELOG.md`.
2. Merge it. Then run the Release workflow on `main` with *publish*, or push a tag such as
   `v1.3.0`.

The workflow builds and tests all packages, and publishes only if all are successful. The
sequence is GitHub, crates.io, the VS Code Marketplace and Open VSX. You cannot
replace a version that is published. If a store fails, run its job again.

The repository contains no publishing secrets. crates.io, the Marketplace and Open VSX use trusted
publishing. Only the first version of a new extension on Open VSX needs a token,
`OVSX_PAT`. Delete it after.

**The Zed extension** has its own version, and gets the latest ortho automatically. To
publish it, make a pull request to
[zed-industries/extensions](https://github.com/zed-industries/extensions) that moves the
submodule. The
[AI policy](https://github.com/zed-industries/extensions/blob/main/AI_POLICY.md) of Zed does
not permit contributions from agents. An agent can prepare the branch in
`ola-coding/extensions`. A person must open the pull request and write all its text.

## Backlog

Next:

1. **Rewrite the three examples** by the rules in VIEWS.md. In the coffee machine,
   `controlMachine` is not a purpose. In the survey drone, `flyMission` has eight functions.
2. **Questions from an agent:** `ortho mcp` answers *what satisfies REQ-5?* or *what
   depends on this part?*
3. **Other formats:** `.kpar` and Sysand projects, the SysML v2 API, PNG and PDF, and a
   formatter.

Later, if users ask:

- **Values on part boxes,** such as mass and power.
- **Test results in the table of requirements,** from the JUnit files of CI. Results are
  partly outside SysML v2, so we must think about this first.

We wait for others:

- **The Zed extension:** zed-industries/extensions#8349. Try it on macOS and on a Linux
  desktop. When nomograph/tree-sitter-sysml#4 and #5 are corrected, use the new version and
  remove the exception in CI. After that, write in the SysML Forum. Always write *SysML v2*,
  not *SysML*.
- **Lists of SysML v2 tools:** jgsystemsconsulting/awesome-sysml-v2#5 and
  jgsystemsconsulting/awesome-mbse#37.
