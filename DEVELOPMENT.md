# Developing ortho

How ortho works inside, and why. For using it, see [README.md](README.md).

## Pipeline

```text
.sysml text
  → parse            hand-written parser, then name resolution     (src/parser/)
  → model            the tree, its references linked               (src/parser/ast.rs)
  → extract          one extractor per diagram type               (src/diagrams/)
  → layout           ELK, or ortho's own for a fixed shape        (src/layout/)
  → render           hand-written SVG serialization               (src/render/)
  → .svg file
```

ortho is one Rust binary with no runtime. Users reach it only through the
commands in `src/main.rs`: `ortho render` renders every view the model
declares, `ortho lsp` gives an editor the same checks and diagrams
(`src/lsp/`), and `ortho init` writes what a project starts with
(`src/init/`). The library in `src/lib.rs` serves the tests and `xtask/`; it
is not a public API. `src/model/views.rs` says which of the six diagrams a
view is and names its file, and `src/pipeline.rs` runs that diagram's
extractor, layout and renderer on what the view exposes. A `GridView` of
requirements is no diagram: it is written as Markdown, with no layout
(`src/diagrams/requirements.rs`, `src/render/requirements.rs`).

- **The parser is ortho's own:** a lexer, a recursive-descent parser with one
  method per rule, then name resolution and checks. It is written from the OMG
  specification, not copied from the EPL-licensed pilot implementation.
  Existing parsers fell short: `sysml-v2-lsp` offers no parser API, and
  OpenSysML's does not expose what the views draw.
- **ELK** lays out the implementation, physical and deployment views, whose
  nested boxes and ports need it. It is
  [elk-rs](https://github.com/openedges/elk-rs), ELK ported to Rust and
  compiled in: no Java, no service. The other three views have a fixed shape,
  so ortho lays them out itself.
- **No renderer dependency.** SVG is written as text, so the output is
  deterministic and diffable.

## Parsing

**Name resolution** (`src/parser/scope.rs`) follows SysML v2. A name is
looked up where it is written: among the namespace's members and aliases,
what a definition inherits through `:>`, what a usage's type gives it, and
what the namespace imports; then in each namespace around it; last among the
top-level elements. Each `::` segment is a member, or a public import, of the
one before. A feature chain continues with dots, each segment a feature of
the one before: its own, its type's, or one it subsets, references or
redefines. An unnamed element answers to the name it takes on, `part :>>
engine` to `engine` and `perform a.b` to `b` (`effective_name`); any element
answers to its short name, and a quoted name loses its quotes as it is
parsed. Imports, dependency ends and flow ends are references the views
follow, so a typo in one fails, with *did you mean* for a segment of a chain
(`chain_hint`). An import of what ortho does not have, such as the standard
library, imports nothing.

**Grammar** (`src/parser/grammar.rs`, tokens in `lexer.rs`). What the views
draw has rules of its own, close to the spec's; every other definition and
usage shares one of three, which keep what they name as written. All sit in
one rule, `element`: its prefix is read once and the keyword after it picks
the rule, which stays cheap on a broken file. A file stops at its first
syntax error, which says where it is and what was expected.

**Conformance** (`src/parser/validator.rs`). After linking, the validator
checks what the grammar cannot, all listed in [LANGUAGE.md](LANGUAGE.md): no
reserved word as a name, chains that start at a usage, a `perform` of
behaviour rather than structure, a `satisfy` of a requirement, a part or
actor typed by a part definition, and a use case's subject before its actors.

**Errors and warnings.** The standard says when a model is well-formed, not
when it is complete: `perform`, `allocate` and `#refinement` are optional,
and a view is a filter on the one model (§9.2.20). ortho keeps three cases
apart:

- **An error** is what the standard forbids, or a name that resolves to
  nothing. The model does not load, and nothing is drawn.
- **A warning** is a rule of ortho's method: two views that both exist and
  disagree. The model renders anyway, so work can go in any order, and an
  agent knows what to fix. Without them, an agent told to fix an error could
  delete the line it points at, and the diagrams would look complete.
- **A missing view** is neither. Every view is optional; a check between two
  views applies once the model declares both.

The warnings are found once for the whole model (`Gaps`):

| When the model declares… | ortho warns of… |
|---|---|
| a use case view and a logical view | a use case that no function refines (`unrefined_use_cases`) |
| use cases and trees on one logical view | a tree there that refines none (`unrefined_trees`) |
| a logical view, and an implementation or physical view | a function in scope that no module or part those views draw performs (`unperformed_functions`) |
| a deployment view | an `allocate` end that neither view draws (`foreign_allocation_ends`), and software no host runs (`unhosted_software`) |
| a GridView of requirements, and an implementation or physical view | a requirement it lists that nothing satisfies, itself or through a requirement it is in (`unsatisfied_requirements`) |
| a GridView of requirements | a requirement it lists without an ID, or with another's (`unidentified_requirements`) |
| any package | a top-level package named after a standard library package, which other tools may resolve to the library's |

A function is in scope when a logical view draws it and, in a model with use
cases, its tree refines one. A view ortho cannot draw is skipped with the
reason (`why_undrawable`). Variability, `variation` and `variant` (§7.6),
SysML v2's way to say which functions one product of a range addresses, is
parsed but not yet read.

## Layout and rendering

- **Text is measured without a browser.** `src/render/text_metrics.rs` embeds
  the widths of Arial and DejaVu Sans, which the SVG's font list draws with on
  Windows, Linux and Typst, and `measure_text()` takes the wider for each
  character, so text fits whichever is drawn. Boxes are sized with it, never
  with character counts.
- **ELK's quirks** (`src/layout/elk.rs`): edges come relative to the node
  that contains them, so `org.eclipse.elk.json.edgeCoords: ROOT` is set, or
  the lines on the implementation and physical views move. Layering
  downwards, ELK reads a container's minimum size and content alignment with
  their axes swapped, so they are given swapped. elk-rs names the layered
  options `org.eclipse.elk.alg.layered.…`, not ELK's
  `org.eclipse.elk.layered.…`.
- **Declared order is kept:** `considerModelOrder` is set on the root and on
  every container, so siblings stand in the order declared wherever no
  crossing forbids it.
- **Boxes ELK would set in one row are gridded by ortho.** ELK's `layered`
  sets boxes with no line between them side by side: twelve packages stood
  4522 px across. A package that no line reaches into is a grid in declared
  order (`grid_of`), one box to ELK. More than three siblings joined the same
  way to the same box are one block too (`bundle_node`), gridded about half
  again as wide as the page, with a port for each line.
- **Deployment is packed, not layered** (`rectpacking`, one level at a time):
  with no lines, `layered` put every box in one row.
- **The physical view draws instances, not types.** It walks down from the
  exposed part, inherited parts and connections included, so a type fitted
  twice is two boxes, each wired on its own.
- **The logical view is laid out by ortho** (`src/layout/tree.rs`): a family
  of leaves listed down a spine, any other family in a row off a bus, the
  parent over its middle child. ELK put 27 functions in one row, 3322 px
  across. Use cases the view exposes stand in a row above the functions that
  depend on them.
- **The use case view is laid out by ortho** (`src/layout/use_case.rs`), as
  SysML v2 draws a use case (Part 1, Table 23, §8.2.3.25): its «subject»
  above, primary actors to the left, secondary ones to the right, and
  included use cases below, joined by «include» arrows. The subject and
  actors are the use case's parameters, so each use case draws its own and no
  lines cross; the groups fill rows as wide as landscape A4.
- **Realization, APIs and allocation are compartments.** A line from a
  function to its realizer would need both on one diagram, so a part lists
  its *perform actions*; a module's API is a *ports* compartment, while a
  square on the border is a port a wire lands on; a host lists what is
  allocated to it under *relationships*. `padding_of` makes room for them
  above nested parts.
- **Labels** for ports, wires and «import» are ELK labels, so ELK keeps room
  for them; port labels are painted after every line. Keywords get
  guillemets, names do not.
- **Flow names are placed after the layout** (`src/layout/flow_labels.rs`). A
  flow on a connection is an arrowhead on its line, with what flows beside it
  (§8.2.3.16). As ELK labels, the names took a layer each and pushed the
  survey drone off its page. Placed after, in free space clear of every box,
  port, name and line, they leave the layout as it is; an arrowhead may sit
  on a trunk lines share, never where another line crosses. Only when a name
  finds no place is the diagram laid out again with ELK keeping room for
  every name.
- **Sequence diagrams bypass ELK** (`src/render/sequence.rs`): the gaps
  between lifelines widen only where a label needs it, and there are no
  activation bars, since SysML v2 draws none.
- **The notation** is in [VIEWS.md](VIEWS.md). A box's corners and keyword
  come from what it draws (`box_of`). Each box carries the file and line that
  declare it, as `data-file` and `data-line`, so a viewer can open the line
  when the box is clicked.
- **A box with a view of its own one level down** (`Levels`) carries a mark in
  its bottom-right corner, an `<a href>` to that view's file, so it works in a
  browser too. A box holding nothing else is made `MARK_ROOM` taller before
  the layout, so the mark clears its name and compartments; one holding others
  has the room below them. The levels stay within one kind of view, and each
  SVG names its kind on its root, `data-kind="physical"`, so the previews give
  each kind one tab and show its levels there (`levels.js`): the top first,
  the level below in its place when a box with a mark is double-clicked, and
  the path back up above it. There the mark is a sign, not a link of its own;
  a single click on a box still opens its line, held a quarter second on a box
  with a level below. On the physical view, such a part is drawn closed
  (`extract_folded_physical_graph`): its parts listed, an end inside it that a
  line from outside reaches moved to its border, at a port named by the path,
  `radio.rf`, and the view's name beside the mark (`name_seen_from`), the box
  widened for it (`mark_width`). On the logical view, such a branch is its box
  alone (`extract_folded_logical_graph`), a `#refinement` from inside it moved
  to it. On the implementation view, a package a narrower view exposes lists
  its modules (`extract_folded_implementation_graph`). A box is drawn closed
  wherever it opens a level below, at the top of its view too
  (`Levels::closed`). A view exposing with `::**` draws
  every level.
- **Drawn for landscape A4** (`src/render/page.rs`): `ortho render` warns of a
  view whose 12 px names would print below 6 pt on A4 inside 10 mm margins,
  which allows about 1570 × 1077 px.
- **Themes are colour only** (`src/render/theme.rs`): every coordinate is
  fixed first, and a test asserts both themes place everything alike.

## One model file per view

The examples keep one model file per view, and **a view file names nothing
from another view**, except:

```text
logical                   →  use case
implementation            →  logical, requirements
physical                  →  logical, use case, requirements
deployment                →  implementation, physical
process                   →  implementation, use case
```

Every dependency points back towards what users need: a function tree names
the use case it refines, a component names its functions and the
requirements it satisfies, the product specializes the use cases' subject, and
a scenario's people are their actors, never the other way round. The
requirements, like the use cases, name nothing. A view draws only what it
exposes, so the files it refers to supply names, not boxes.

These rules are the examples' only: [any link can be left out](VIEWS.md), and
the web shop, which has no hardware, has no physical or deployment view. The
example tests load each view with only the files it depends on, so a name
from any other fails. Both ends of an allocation are named once: one
`part sw { ... }` tree of software, in the deployment file beside the
allocations, and one usage of the whole product, which also heads the
physical view.

## Working on the code

You need Rust; `rust-toolchain.toml` pins the version, which `rustup`
installs on the first `cargo` command. The repository's own chores are Rust
too, in `xtask/`, run as `cargo xtask <task>`; `cargo xtask` alone lists
them.

```sh
cargo build                         # target/debug/ortho
cargo run -- render examples/coffee-machine -o out
cargo test                          # every test but OMG's models
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask render-examples         # regenerate the examples' and tests/views/' diagrams/
cargo xtask deck                    # build the pitch deck into marketing/
cargo xtask omg-models              # fetch OMG's models, which needs Git
cargo test -- --ignored             # count how many of OMG's models load
cargo xtask library-names           # list the standard library's names
cargo xtask vscode-grammar          # the extension's grammar, LANGUAGE.md and example copies
cargo xtask zed-grammar             # the Zed highlighting, and the copies the extension, ortho init and the preview carry
```

**Changes reach `main` only by pull request.** The rule set *Protect main*,
with no bypass, forbids deleting or force-pushing `main` and merges a pull
request only once CI (`.github/workflows/ci.yml`) passes: the tests on Linux,
Windows and macOS; fmt, clippy and the generated grammars and copies up to
date; the committed diagrams matching a fresh render; OMG's models counted;
the VS Code extension's tests; and the Zed extension built, with its queries
checked against the grammar it pins. On `main`, CI then publishes the deck to
GitHub Pages. Dependabot opens grouped update pull requests each month for
the Rust crates, the Zed extension and the GitHub Actions; it leaves out the
ELK crate, since a new version moves every diagram. Vulnerabilities are
reported privately, as `SECURITY.md` says.

- **A new keyword** goes in `KEYWORDS` in `lexer.rs`, and is then reserved:
  it can no longer be a name. Run `cargo xtask vscode-grammar` and `cargo
  xtask zed-grammar` after, so both editors colour it.
- **The VS Code extension** (`editors/vscode/`) helps people check and review
  models, which agents will mostly write, so rename, completion and other
  editing help are left out. Its [README](editors/vscode/README.md) is its
  Marketplace page, for systems engineers. Press F5 for a second window on
  the coffee machine with the extension loaded; run this way it carries no
  ortho, so set **Ortho: Path** to `target/debug/ortho`. Its version is
  ortho's, which a test checks. Its grammar, `ai/`, `examples/`, LICENSE and
  icon are copies made by `cargo xtask vscode-grammar`, since `vsce` packs
  only the extension's folder; its CHANGELOG is written by hand. It is plain
  JavaScript with no dependencies and no build step: `src/extension.js` holds
  the commands, the preview and the Problems, and `media/` the preview's
  page, which reads the table of requirements with `media/markdown.js` and
  sorts the views into a tab for each kind and its levels with
  `media/levels.js`. The
  preview renders as the model is typed: ortho runs on a copy of the model's
  files, with what the editors hold, laid out as in the workspace, so it names
  each file as it would the file itself, and writes the table into
  `diagrams` beside them, as `ortho render -o diagrams` would. A requirement's
  box finds the line that declares it by its ID. `npm test` (with `ORTHO_BIN`
  set, against the real ortho) tests what
  needs no VS Code, including how `ortho render`'s `Wrote` lines and `file
  line n: message` problems are read, so keep those stable. The README's
  screenshot is linked from GitHub at the commit that added it, so a new one
  needs the URL moved once its commit is pushed.
- **`ortho lsp`** (`src/lsp/`) is a language server over stdio, its JSON-RPC
  written by hand on `serde_json`. A folder's `.sysml` files are one model:
  every change checks it, with the open files as typed, and reports every
  file. It offers go to definition and nothing else. `tests/lsp.rs` drives it
  as an editor and a browser would.
- **The live preview** (`src/lsp/preview.rs`, its page `preview.html`) is a
  page `ortho lsp` serves on `127.0.0.1`, as Typst's Tinymist does, since Zed
  gives an extension no panel. The views stay in memory until *Save all*
  is pressed; the table of requirements is written as for the folder that
  writes to, so its links work there. The model shown is drawn again once
  typing pauses for half a second: the editor's messages are read on a thread
  of their own, so the server can wait for the pause. The page waits on
  `state` for each newer render and posts `open` when a box, a requirement or
  a link in the table is clicked, which the server passes to the editor as
  `window/showDocument`. It reads the table and sorts the views with copies of
  the VS Code extension's `media/markdown.js` and `media/levels.js`, which
  `cargo xtask zed-grammar` keeps in `src/lsp/`. The page opens in the browser when a model file is
  opened and none is open; the port comes from the project's path, so a page
  left open finds the server again. It follows the model last opened, edited
  or saved, and closes with the last model file where the editor says so;
  Zed says so only when another file opens, so there it stays. Only this
  machine's browser is served: another host name, or a post from another
  page, is refused.
- **`ortho init`** (`src/init/`) writes the AI instructions, and with
  `--example` an example model, so a project needs no editor to start. It
  puts the instructions together as the VS Code extension does, from the same
  files, which `cargo xtask zed-grammar` copies into `src/init/assets/`,
  since crates.io gets only `src/`. Instructions changed by hand are kept
  unless `--force`; AGENTS.md is written only where there is none.
- **The Zed extension** (`editors/zed/`, its own Cargo workspace) is a Rust
  crate Zed builds to WebAssembly, which starts `ortho lsp` (`src/ortho.rs`),
  and the Tree-sitter queries in `languages/sysml/`. It parses with
  Nomograph's tree-sitter-sysml (MIT), pinned in `extension.toml`;
  `highlights.scm` is written by `cargo xtask zed-grammar` from the VS Code
  grammar's keyword groups, so both editors colour alike. The language is
  named *SysML v2*, as Spec42 names it, so both run on the same files. To try
  it, run *zed: install dev extension* and pick `editors/zed` (Zed on Windows
  builds on Windows, so copy the folder there from WSL), and set
  `lsp.ortho.binary.path` to `target/debug/ortho`.
- **The AI instructions**, a Claude Code skill, GitHub Copilot instructions
  and an `AGENTS.md`, are written once, in LANGUAGE.md, VIEWS.md and `ai/`:
  `WORKFLOW.md` how to build, check and review a model, `MISTAKES.md` the
  mistakes agents make with what ortho prints for each, `AGENTS.md` the short
  file. Only putting them together belongs to each way in.
  `tests/agent_files.rs` checks that each mistake draws the message shown and
  that its fix loads cleanly.
- **The examples** cover three domains, so a change that suits only one
  shows. Render them and look at them in a browser whenever rendering
  changes. `tests/views/` holds views written by hand that draw what no
  example does; their diagrams are committed and checked too.
- **OMG's models**, EPL-2.0, are fetched, not committed. `tests/omg_models.rs`
  counts how many load, now all 252, so the count changes only on purpose.
  **The standard library's names**, generated from them into
  `src/model/library.rs`, let `validator.rs` tell a library name from a typo.
- **The deck** inlines the committed diagrams, so render before `cargo xtask
  deck`; the table comparing the examples' sizes is typed by hand.
- **ELK** is pinned to an exact version in `Cargo.toml`, since a new one may
  move boxes; after an update, `cargo xtask render-examples` shows what moved.
  `tests/elk.rs` checks two small graphs against what elkjs, the JavaScript
  ELK, makes of them.

**Repeating the OMG pilot implementation check** from
[LANGUAGE.md](LANGUAGE.md#how-this-is-checked), without conda or Jupyter:

- Download `jupyter-sysml-kernel` from conda-forge. The `.conda` file is a zip
  holding a `.tar.zst`, which holds
  `share/jupyter/kernels/sysml/jupyter-sysml-kernel-<version>-all.jar` and the
  standard library in `sysml.library/`. It needs Java 21.
- Load the library with `SysMLInteractive.loadLibrary`. On Windows that fails,
  because the library's folder names contain spaces that reach the file system
  still URL-encoded: copy the library with the spaces replaced, and read its
  three folders from `jshell` with
  `SysMLInteractive.readAll(folder, true, ".kerml")` for the kernel libraries
  and `".sysml"` for the other two.
- Give one `SysMLInteractive.process(text)` session each example's files in
  dependency order (use case, logical, requirements, implementation, physical,
  deployment, process) and print `getIssues()` after each. Give each block of LANGUAGE.md
  and each test fixture `process(text, false)`, which leaves it out of the
  index, so none leans on another's names. Give it a broken model too: a check
  that cannot fail proves nothing.

## Releasing

`.github/workflows/release.yml` builds ortho for Linux (x86-64 and ARM,
linked statically), Windows (x86-64) and macOS (Apple silicon and Intel),
runs each on the examples where the runner can, and packs it with the README
and licence. For a tag `v` plus the version in `Cargo.toml`, it publishes
them as a GitHub release with their SHA-256 sums. Set the version in
`Cargo.toml` and `editors/vscode/package.json` by a pull request, then tag
the merged commit:

```sh
git tag v0.5.0
git push origin v0.5.0
```

Or run the Release workflow on `main` from the Actions tab with *publish*
ticked, which tags the commit itself. Each archive is named after its target
alone, such as `ortho-x86_64-unknown-linux-musl.tar.gz`, so
`releases/latest/download/<archive>` always finds the newest. A pull request
that changes the build builds everything without publishing.

The same workflow packs the VS Code extension once for each system VS Code
names, each package carrying that system's ortho, and tests the Linux
package and, on Mac runners, both Mac ones, after the extension's own
`makeExecutable`. Nothing is published unless they pass. Then, after the
GitHub release:

- **crates.io**, second, since `cargo binstall ortho` fetches the release's
  archive. A version there can be yanked but never replaced. Every run also
  packs the crate as crates.io would get it and builds it with the Rust that
  `rust-version` names.
- **The VS Code Marketplace and Open VSX**, where a version can never be
  published again; `--skip-duplicate` lets a failed run be run again. Both
  answer *Published* before a package can be installed, and for 0.3.0 the
  Marketplace dropped packages uploaded while it checked the first, so each
  job waits (`.github/scripts/await-extension.sh`) until its store serves
  every package, and fails after 30 minutes.

All three take GitHub's short-lived token by *trusted publishing*, so the
repository holds no publishing secret: crates.io in the crate's settings, the
Marketplace in a policy on the publisher `ola-coding`, and Open VSX as a
trusted publisher on `ola-coding.ortho`. Open VSX registers one only for an
extension that exists, so a new extension's first version needs a namespace
token in the secret `OVSX_PAT`, deleted afterwards.

**The Zed extension** is published by a pull request to
[zed-industries/extensions](https://github.com/zed-industries/extensions),
which carries this repository as a Git submodule and names the folder and
version in its `extensions.toml`:

```toml
[ortho]
submodule = "extensions/ortho"
path = "editors/zed"
version = "0.1.0"
```

A new version moves the submodule to the commit that sets it in
`editors/zed/extension.toml` and `Cargo.toml`. The version is the
extension's own, since it carries no ortho: it downloads ortho's latest
release, so a release of ortho reaches Zed users without one. A change to
`ortho lsp` the extension relies on is released first. Try the extension at
the commit submitted, with no `ortho` on the PATH, so it downloads ortho as a
user's would. The branch is made in `ola-coding/extensions`, with
`extensions.toml` and `.gitmodules` kept sorted. Zed's
[AI policy](https://github.com/zed-industries/extensions/blob/main/AI_POLICY.md)
lets no agent contribute: an agent may prepare the branch, but a person, who
has signed Zed's CLA, opens the pull request and writes its description and
every reply. A pull request left unanswered for three weeks is closed.

## Backlog

Done:

- [x] **One Rust binary**, released from 0.1.0 to 0.6.0 on GitHub, crates.io,
  the VS Code Marketplace and Open VSX.
- [x] **SysML v2 as the spec writes it:** a grammar from the spec, all 252 of
  OMG's models, the spec's view definitions and graphical notation, imports,
  and *did you mean* in chains. Metadata in a relationship's body and a body
  as an expression came from an outside report (#38).
- [x] **Six views**, each to an SVG named after it, readable on landscape A4,
  with text that fits on Windows, Linux and Typst, a flat blue tint, and a
  dark theme for slides.
- [x] **Checks between views**, as warnings: see *Errors and warnings*.
- [x] **Compartments** for realization, APIs and allocation.
- [x] **Item flows on the physical view** (§8.2.3.16). Their ends and payload
  resolve; `of` names any definition, as §7.16.1 lets a payload be anything.
  A segment after an action, such as a send action's `receiver` in OMG's
  models, stays unchecked, since it comes from the standard library.
- [x] **Requirements as a specification ortho writes,** from standard SysML
  v2, not a seventh diagram: a `GridView` as Markdown beside the SVGs, with a
  box for each requirement (ID, name, text, rationale, status), the open ones
  listed at the top, and a traceability table of what each is satisfied by,
  verified by and derived from, in a section per package. `satisfy`, `verify`
  and the ends of a `#derivation connection` resolve, with *did you mean*, and
  are checked as the library defines them. In all three examples, the docs and
  the AI instructions, and as a tab in the VS Code and browser previews.
- [x] **Ways in:** `--watch`, the VS Code extension, `ortho lsp` with a live
  preview in the browser, `ortho init`, and the Zed extension, tried on
  Windows with the project in WSL and on Windows itself.
- [x] **Security:** `main` protected, Dependabot, and private vulnerability
  reporting.
- [x] **Found by SysML v2 users:** ortho is listed in mycr0ft/awesome-sysml
  and daltskin/SysML-v2-Resources. jgsystemsconsulting/awesome-sysml-v2#5 and
  jgsystemsconsulting/awesome-mbse#30 wait for review and need nothing from us.
- [x] **Paths through a link:** a model reached through a link, as macOS's
  temporary folder `/var/folders/…` is to `/private/var/folders/…`, is named
  from the working folder in the diagrams' `data-file` and in the table's links,
  not as `../../var/folders/…`. Where the named path leaves the folder,
  `relative_path` compares the folders' real paths, and keeps whichever climbs
  less; a linked folder inside the working folder keeps the name it is reached by.

Open, in priority order:

- [ ] **Drill-down views:** click a box to open the view one level down, and
  draw a box that has a view of its own closed in the view above, so a big
  model is read level by level and every level fits landscape A4. SysML v2
  defines no navigation, but a diagram and each compartment of a box are views
  that nest (§7.26.5), and a part may list its parts as text, so nothing is
  invented: the model's own views say where the levels are. Nothing is merged
  or dropped; each element is drawn in full one level down. The analysis,
  what other tools do and the mock-up are in
  [docs/drill-down-views.md](docs/drill-down-views.md). Links come first,
  since they help on their own and change no drawing.
  - [x] **Which view opens a box** (`Levels` in `src/model/views.rs`): another
    view that exposes the box's element and stands a level below. A box drawn
    inside another, or below it in a tree, opens any view that exposes it: a
    part, `expose system::drone;` (a feature chain, `system.drone`, is not a
    qualified name and does not parse), or a branch of a function tree. A box
    at the top of its diagram opens a view that exposes only some of the boxes
    there, as a view of one package of software is below the view of all of
    them, each exposed; a view of the same boxes stands beside it. Where two
    views are below, the one declared first. The levels stay within one kind
    of view, each about one concern: hardware goes up and down on the physical
    view, software on the implementation view. The deployment view draws the
    drone too, but for another concern, so its drone opens no physical view
    (decided with Ola on 2026-11-28). A table of requirements draws no box, and
    opens nothing.
  - [x] **Links:** such a box gets a mark in its bottom-right corner, two
    small rounded boxes joined by a line, as UML marks a composite state whose
    insides are drawn elsewhere (UML 2.5, Fig. 14.8, which shows it without
    defining it) and Enterprise Architect a composite element, which in the
    SVG is an `<a href>` to the other view's file, so the link works in a
    browser too. A box holding nothing else grows 20 px to make room for it.
    In the VS Code preview and the browser preview of `ortho lsp`, a
    double-click on the box opens that view, as in Cameo, EA, Capella and
    Structurizr, and a single click still opens its line (decided with Ola on
    2026-11-28); there the mark is a sign, thickened while the box is
    hovered. `tests/views/` has a view per level for a part with
    parts, a part with none, a package and a branch of a function tree. A
    lifeline on the process view links nowhere yet.
  - [x] **Settle three questions,** with Ola on a mock-up to click through
    (decided on 2026-11-28). A connection into a closed part ends on its
    border at a port named by the path from it, `radio.rf`, as the model
    writes the chain; the inner port's name alone, `rf`, would repeat where
    two parts inside have ports of one name. A closed box names the view it
    opens beside the mark, small, for a reader on paper, without the lead-in
    both views' names share up to a separator: `Drone`, seen from `Physical
    view — Survey Drone` (`name_seen_from`). And `expose X::**;`, read as the
    spec reads it, draws every level, the marks kept, while `expose X;` draws
    the parts with views of their own closed.
  - [x] **Fold on the physical view** (`extract_folded_physical_graph`): a
    part another physical view exposes is drawn closed where it is nested,
    with its parts in a `parts` textual compartment, as §7.11 lists them,
    above what it performs. It keeps its own ports, and gets one on its border
    for each end inside it that a connection or flow from outside reaches;
    what connects and flows inside it is drawn one level down. Split into the
    system, the drone and the ground station, the survey drone's top view is
    three boxes and one line, 310 × 554 px instead of 784 × 1008; the examples
    themselves are split by level under *Docs and checks*.
  - [x] **A tab for each kind of view** in both previews, not one for each
    view, so the tabs stay seven however many levels a model has (decided
    with Ola on 2026-11-28). Each SVG names its kind, `data-kind="physical"`
    on its root, and `editors/vscode/media/levels.js`, which `ortho lsp`
    serves a copy of, sorts the views by it. A tab starts at the top of its
    kind, the view no other of its kind links to; a double-click on a box with
    a mark shows the level below in the same tab, and a path above the diagram, `Physical view — Survey
    Drone › Drone`, leads back up, each step named as the mark names it. A
    kind with several views at the top, such as one scenario per process view,
    gets a choice of them. Each tab keeps its own place, since levels do not
    line up across kinds. With an older ortho, whose SVGs name no kind, a view
    keeps a tab of its own.
  - [x] **Fold on the logical view** (`extract_folded_logical_graph`): a
    branch another logical view exposes, `expose MakeBeverage::prepareWater;`,
    is one box with the mark, without its sub-tree, naming its view beside the
    mark. It lists nothing: tried with an *actions* compartment, as a closed
    part lists its parts, the box was awkward and spared little, since the
    tree already sets a branch's lowest level out as a column; other tools
    draw such a function as its box alone, with the rake (Cameo), in italics
    (Capella) or by its number (FFBD) (decided with Ola on 2026-11-28). A
    `#refinement` from a function inside it starts at the closed box. The
    survey drone's tree, its guidance branch closed, is 330 px tall instead of
    480. A view named as the lead-in
    itself shares it too: seen from `Logical view`, `Logical view — Prepare
    water` is `Prepare water`.
  - [x] **Fold on the implementation view**
    (`extract_folded_implementation_graph`): a package a narrower
    implementation view exposes, such as the view of one layer beside the view
    of all of them, is a closed package box, its modules listed by name in a
    *members* compartment (§8.2.3.5), its imports kept, an import from a
    package inside it drawn at it. Unlike a closed function, it keeps its list,
    which replaces module boxes with their ports, as a closed part's replaces
    nested parts. One rule now closes a box on every view: it opens a view of
    its kind one level below (`Levels::closed`), nested or, as these packages
    are, at the top of its view. With a view per layer, the survey drone's
    implementation view is an overview of five layers and three imports, 571 ×
    492 px instead of 1351 × 816.
  - [x] **No levels on the deployment view** (decided with Ola on
    2026-11-29). A deployment view exposes packages of allocations, not the
    devices it draws, so nothing in the model says that one is another's level
    below. A large deployment is split into views side by side, such as one for
    the air and one for the ground, which the Deployment tab offers a choice
    of. Inferring levels from the hosts a view draws waits for a model that
    needs it.
  - [ ] **Docs and checks:** VIEWS.md, LANGUAGE.md's *Keeping a view on one
    page* and the AI instructions in `ai/` say to add a view per level; the
    A4 warning suggests it; the examples split their largest views by level.
    - [x] **The survey drone, rewritten in levels** (with Ola, 2026-11-29): an
      autonomous drone that maps a ground area, from planning the mission to a
      layered 3D map with its trees, water, roads and buildings recognized; an
      operator and an analyst. Its logical view is one tree of six
      capabilities and 34 functions, the guidance that makes the drone
      autonomous among them; it fits its page, so it has no levels. Its
      software is a deployment-neutral stack of four layers, each using only
      the one below: operating systems; a hardware abstraction that hides the
      boards, the devices and the operating systems, a driver for each device;
      Zenoh as the middleware, as ROS 2's rmw_zenoh and PX4's zenoh-pico
      module use it, on every computer, with its storage carrying a mission's
      data on from computer to computer, a bridge putting the devices on the
      bus as topics, and the GPU behind a runtime; and services, split by
      capability. With one bus everywhere, MAVLink and an S3 store went.
      Three levels in all. Its hardware is the system above the drone and the
      ground station, with a cloud computer, every computer one of three levels
      of compute after LF Edge: a PX4 flight controller (constrained device), a
      Jetson and a ruggedized laptop (smart devices), and cloud compute, each
      running the operating system of its level. The laptop passes the RTK
      base's corrections to the drone, and hands the mission's data on to the
      cloud over Wi-Fi, where the map is produced. One deployment view, each
      computer's software a part of its own in `sw`, every usage named after its
      module; four scenarios, each message an item an API between its two ends
      carries (checked by a test). 21 views, each fitting landscape A4. A family
      holding a closed branch of functions is set out in a row, not listed
      (`layout_closed_tree`), so a tree whose capabilities each have a view is
      a row of them. The physical view is laid out both top to bottom and left
      to right, and keeps whichever prints larger on landscape A4, or on a tie
      the one nearer its shape (`LayoutOptions::landscape`): the drone's system
      view is a row, 973 × 380 px, not a column. Two flows opposite ways on one
      connection are valid SysML, but ortho draws their arrowheads tip to tip
      at the line's middle, which reads as one strange mark; the drone's GNSS
      takes its corrections on a port of its own instead, as a real receiver
      does. The implementation
      view's gaps between layers are 30 px, not 70, since ELK sets each
      «import» in a layer of its own (`LayoutOptions::labelled_lines`), now 12.
      A layer with a view of its own, at the top of its view, is a band
      (`NodeShape::Band`): its members by name in a row, every band equally
      wide, where the top packages stack by their imports, one per level;
      side by side, or inside an open package, a closed one lists its members.
      A line that turns between layers keeps 20 px from the boxes it passes,
      though a straight one is 36 px long (`edgeNodeBetweenLayers`). The
      drone's stack is 920 × 660 px, full size on landscape A4, where its
      column of lists was 266 × 839.
    - [x] **The coffee machine in levels** (with Ola, 2026-11-29): its
      physical view, the largest, is the machine in four subsystems, water,
      coffee, milk and electronics, each a view of its own one level down;
      the machine's view, 709 × 720 px, prints at 99 % where all eleven parts
      printed at 86 %. Its logical tree, two software layers, use cases and
      deployment fit their pages, so they keep one view each. Its scenario's
      lifelines are named for their role, `temperature : TemperatureController`,
      which brings it from 71 % to 83 %. Its software is a stack of four
      layers, a view each: application, control, a platform of UI toolkit,
      device drivers and serial link, and the operating systems, Zephyr for
      the board and embedded Linux for the touch panel, whose interface runs on
      a processor of its own. The panel's application reaches the platform
      past the control, so a stack's bands are now lined up by ortho after
      ELK (`line_up_stack`), an import past a layer running down beside them.
      A review for loose ends added the scenario's heating to steam and the
      milk controller's reply, and tests that every module runs somewhere,
      named after itself, and that every message travels on an API between
      its two ends. 15 views.
    - [ ] The web shop splits its largest views by level.
    - [x] **The web shop in levels** (with Ola, 2026-11-29): its
      software is a stack of three layers, as the cloud's service models
      have them: the applications, the shop's own code in its four parts;
      the platform, the services that code runs on and calls (API Gateway,
      Lambda, DynamoDB, EventBridge, SES); and the infrastructure, storage
      and the network to the customer (CloudFront, S3). The storefront is
      static files, so its import skips the platform, down the stack's side.
      877 × 514 px at full size, where all of it printed at 72 %. Only the
      applications have a view below, which draws the four parts closed,
      each with a view of its own one level further: the platform's and the
      infrastructure's services show nothing but their names, so a view of
      each repeated its band. A layer of a stack with no view of its own is
      now a band too, its modules drawn in full, so the stack still lines
      up. What a module or a service uses of the layer below it is a
      `ref part` (Lambda keeps its code in S3, API Gateway takes calls at
      CloudFront's edge), so every import is used. Its one scenario is two,
      placing an order and fulfilling it, the second now with the
      notifier's mails, the clerk's pick list and the carrier's booking:
      90 % and 87 %, where it was 73 %. Its tests read its verification
      cases too. 11 views.
    - [ ] VIEWS.md, LANGUAGE.md and `ai/` say to add a view per level for
      every view (the physical, logical and implementation views already do),
      and the A4 warning suggests it.
- [ ] **From every symbol to its line,** as a box opens the line that
  declares it. Each symbol on a diagram stands for an element with a
  declaration of its own, so nothing is invented. Decided with Ola on
  2026-11-28: a click opens the source and a hover traces, one meaning per
  gesture, as on boxes.
  - [ ] **Clicking lines, flows and ports:** a line opens the `connect`,
    `interface` or `connection` that draws it, a flow's arrowhead or label its
    `flow`, and a port its `port` declaration, the one in its part definition
    wherever the part is fitted; a port on a closed part's border, `radio.rf`,
    opens the inner port's. The other views' lines with a declaration open it
    too: a `#refinement` arrow, an «include», an «import»; a decomposition line
    on the logical view has none, since its child box opens the line. Each
    line gets an invisible wider stroke to catch the click; where ELK merges
    lines into a trunk, the one drawn on top opens. ortho writes `data-file`
    and `data-line` on them as on boxes, so the previews need little more than
    a hover style; the committed diagrams with lines change.
  - [ ] **Highlighting on hover:** hovering a port, a line or a flow
    highlights the whole connection and the ports at both ends, and every
    connection of a port that has several, so a cable can be followed through
    a crowded diagram; a click still opens the source. The SVG records the
    ports each line joins, for the previews to find. Later, perhaps, the other
    way: the `connect` under the editor's cursor highlighted in the preview.
- [ ] **Publish the Zed extension:** zed-industries/extensions#8349, opened on
  2026-11-15, waits for review. Try it on macOS and on a Linux desktop. When
  Nomograph fixes `dependency A::b to C;`, which their grammar reads only with
  `from` (nomograph/tree-sitter-sysml#4, reported on 2026-11-17), and a
  feature chain after `satisfy`, `satisfy a.b;`, which it does not read at all
  (nomograph/tree-sitter-sysml#5, reported on 2026-11-21), move the pin and
  drop CI's allowance for both. Last, once Zed publishes the extension, a
  post in the SysML Forum. Always say SysML v2, never plain SysML, which reads
  as v1.
