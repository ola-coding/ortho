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

ortho is one Rust binary with no runtime, reached only through the commands in
`src/main.rs`: `ortho render`, `ortho check` (`src/check.rs`), `ortho lsp`
(`src/lsp/`) and `ortho init` (`src/init/`). The library in `src/lib.rs`
serves the tests and `xtask/`; it is not a public API. `src/model/views.rs` says which diagram a view is and
names its file, and `src/pipeline.rs` runs that diagram's extractor, layout
and renderer on what the view exposes. A `GridView` of requirements is
written as Markdown, with no layout (`src/diagrams/requirements.rs`,
`src/render/requirements.rs`).

- **The parser is ortho's own,** written from the OMG specification, not
  copied from the EPL-licensed pilot implementation: `sysml-v2-lsp` offers no
  parser API, and OpenSysML's does not expose what the views draw.
- **ELK** lays out the implementation, physical and deployment views and the
  state machines, whose nested boxes, ports and labelled lines need it:
  [elk-rs](https://github.com/openedges/elk-rs), ELK ported to Rust and
  compiled in, with no Java and no service. The use cases, function trees and
  scenarios have a fixed shape, so ortho lays them out itself.
- **No renderer dependency.** SVG is written as text, so the output is
  deterministic and diffable.

## Parsing

**Name resolution** (`src/parser/scope.rs`) follows SysML v2. A name is looked
up where it is written: among the namespace's members and aliases, what a
definition inherits through `:>`, what a usage's type gives it, and what the
namespace imports; then in each namespace around it; last among the top-level
elements. Each `::` segment is a member, or a public import, of the one
before; each `.` segment a feature of the one before: its own, its type's, or
one it subsets, references or redefines. An unnamed element answers to the
name it takes on, `part :>> engine` to `engine` and `perform a.b` to `b`
(`effective_name`), and any element to its short name. Imports, dependency
ends and flow ends are references the views follow, so a typo fails, with
*did you mean* for a segment of a chain (`chain_hint`). One typo is one
error: a segment looked up in something that failed and was reported, such
as a part whose type names nothing, is not reported again
(`after_a_reported_failure`).

**Grammar** (`src/parser/grammar.rs`, tokens in `lexer.rs`). What the views
draw has rules of its own, close to the spec's; every other definition and
usage shares one of three, which keep what they name as written. All sit in
one rule, `element`, whose prefix is read once before the keyword picks the
rule. A file stops at its first syntax error.

**Conformance** (`src/parser/validator.rs`) checks what the grammar cannot,
all listed in [LANGUAGE.md](LANGUAGE.md).

**Errors and warnings.** The standard says when a model is well-formed, not
when it is complete: `perform`, `allocate` and `#refinement` are optional, and
a view is a filter on the one model (§9.2.20). So an **error** is what the
standard forbids, or a name that resolves to nothing, and nothing is drawn; a
**warning** is a rule of ortho's method, two views that both exist and
disagree, and the model renders anyway, so work can go in any order and an
agent told to fix something does not delete the line instead; and a **missing
view** is neither. The warnings are found once for the whole model (`Gaps`):

| When the model declares… | ortho warns of… |
|---|---|
| a use case view and a logical view | a use case that no function refines (`unrefined_use_cases`) |
| use cases and trees on one logical view | a tree there that refines none (`unrefined_trees`) |
| a logical view, and an implementation or physical view | a function in scope that no module or part those views draw performs (`unperformed_functions`) |
| a deployment view | an `allocate` end that neither view draws (`foreign_allocation_ends`), and software no host runs (`unhosted_software`) |
| a GridView of requirements, and an implementation or physical view | a requirement it lists that nothing satisfies (`unsatisfied_requirements`) |
| a GridView of requirements | a requirement it lists without an ID, or with another's (`unidentified_requirements`) |
| a verification case | a requirement listed that none verifies (`unverified_requirements`) |
| any package | a top-level package named after a standard library package |

A view ortho cannot draw is skipped with the reason (`why_undrawable`).
Variability, `variation` and `variant` (§7.6), is parsed but not yet read.

## Layout and rendering

- **Text is measured without a browser.** `src/render/text_metrics.rs` embeds
  the widths of Arial and DejaVu Sans, which the SVG's font list draws with on
  Windows, Linux and Typst, and `measure_text()` takes the wider for each
  character. Boxes are sized with it, never with character counts.
- **ELK's quirks** (`src/layout/elk.rs`): edges come relative to their
  container, so `edgeCoords: ROOT` is set; laying out downwards, ELK reads a
  container's minimum size and content alignment with their axes swapped, so
  they are given swapped; elk-rs names the layered options
  `org.eclipse.elk.alg.layered.…`. `considerModelOrder` keeps siblings in the
  order declared wherever no crossing forbids it.
- **Boxes ELK would set in one row are gridded by ortho.** A package no line
  reaches into is a grid in declared order (`grid_of`), one box to ELK; more
  than three siblings joined the same way to one box are one block too
  (`bundle_node`). Twelve packages had stood 4522 px across.
- **The physical view is laid out both ways,** down and right, and keeps
  whichever prints larger on landscape A4, a tie going to the one nearer the
  page's shape (`LayoutOptions::landscape`), so a chain of parts is a row. It
  draws instances, not types: it walks down from the exposed part, so a type
  fitted twice is two boxes.
- **A stack of layers** (`NodeShape::Band`, `src/layout/stack.rs`): where the
  implementation view's top packages stack by their imports (`stacked`, a
  cycle broken in declared order), each is a band of its members in a row,
  all equally wide (`stand_bands_equally_wide`). ELK lays them out with
  short gaps, since it gives each «import» label a layer of its own
  (`LayoutOptions::labelled_lines`, 12 px between layers, 20 px from a line
  that turns), and then `line_up_stack` sets the bands in one column, an
  import to the next layer straight down, one past a layer in a lane on the
  right, one back up on the left: ELK moved a passed layer aside for the line.
- **Deployment is packed, not layered** (`rectpacking`, one level at a time).
- **A state machine reads left to right** (`LayoutOptions::rightwards`, a
  `StateTransitionView`, `src/diagrams/states.rs`): its cycles broken in the
  order the states are declared, so a transition back runs back, each label
  above its line, and a box grown so the lines meeting one side stand 16 px
  apart. `then b;` parses as a usage named `b` marked `then`; after `entry;`
  it is where the machine starts, and `b` is looked up among the states alone.
- **The logical view is laid out by ortho** (`src/layout/tree.rs`): a family
  of leaves listed down a spine, any other family in a row off a bus, a
  family holding a closed branch in a row (`layout_closed_tree`). ELK had put
  27 functions in one row.
- **The use case view is laid out by ortho** (`src/layout/use_case.rs`), as
  SysML v2 draws a use case (Part 1, Table 23), the groups filling rows as
  wide as landscape A4.
- **Realization, APIs and allocation are compartments,** since a line from a
  function to its realizer would need both on one diagram; `padding_of` makes
  room for them above nested parts. A square on a border is a port a wire
  lands on.
- **Labels** for ports, wires and «import» are ELK labels. **Flow names** are
  placed after the layout, in free space clear of every box, port, name and
  line (`src/layout/flow_labels.rs`); only when one finds no place is the
  diagram laid out again with ELK keeping room for every name.
- **Sequence diagrams bypass ELK** (`src/render/sequence.rs`), with no
  activation bars, since SysML v2 draws none.
- **Each box, line, flow and port carries the file and line** that declare
  it, `data-file` and `data-line`, so a viewer can open the line when it is
  clicked: what draws a line, for a branch of the function tree the function
  below, for a port on a closed part's border the inner port, for a state
  machine's dot its `entry`, and for its bullseye the first transition there.
  A line or message is drawn over an unseen 8 px stroke (`class="hit"`) that
  catches the click, and a port has an unseen square above every line, so it
  wins where a line ends on it.
- **Drawn for landscape A4** (`src/render/page.rs`): `ortho render` warns of a
  view whose 12 px names would print below 6 pt on A4 inside 10 mm margins,
  about 1570 × 1077 px.
- **Themes are colour only** (`src/render/theme.rs`): a test asserts both
  themes place everything alike.

## Levels

A box with a view of its own one level down (`Levels`, `src/model/views.rs`)
is drawn closed and carries a mark, an `<a href>` to that view's file. Which
view opens a box: another of the same kind, and of the same kind of diagram,
a state machine or not, that exposes the box's element and stands a level
below. A box drawn inside another, or below it in a tree,
opens any view that exposes it; one at the top of its diagram, a view that
exposes only some of the boxes there; of two, the one declared first. A box
is closed wherever it opens a level (`Levels::closed`), and what a closed box
shows opens nothing, one level at a time. `expose X::**;` draws every level.
On the physical view a closed part lists its parts, an end inside it that a
line from outside reaches moved to its border as `radio.rf`
(`extract_folded_physical_graph`); on the logical view a closed branch is its
box alone (`extract_folded_logical_graph`), and so is a closed state, a
transition into a state inside it ending on its border
(`extract_folded_state_graph`); on the implementation view a
closed package is a band or lists its members
(`extract_folded_implementation_graph`). The view's name, without the
lead-in both names share (`name_seen_from`), and a chevron stand on a line
`MARK_ROOM` high: centred under a box's name, in its name compartment, or in a
package's bottom-right corner. The graph node carries the view it opens, so
the box is widened for the line (`mark_width`) and made taller, or a box
holding others leaves the room above them (`padding_of`).
Each SVG names its kind on its root, `data-kind="physical"`, and the previews
give each kind one tab (`levels.js`), the top first and the level below in
its place on a double-click, with a path back up.

**Why so.** SysML v2 defines no navigation and no drill-down mark (§7.26.4),
but a diagram and each compartment of a box are views that nest (§7.26.5,
§8.2.3.1), a part may list its parts as text, and `expose X::**;` exposes
every level (§7.26.2): the model's own views say where the levels are, and
nothing is invented, merged or dropped. Cameo, Enterprise Architect, Capella
and Structurizr open another diagram on a double-click and mark the box with
an icon; SysON and Tom Sawyer expand boxes in place, which would make a saved
SVG depend on what someone clicked. Decided with Ola on 2026-11-28 and 29,
trying each step in the VS Code preview:

- **The mark** is the view's name and a chevron, `Drone ›`, as a tree view
  marks a node it can open, an iOS list a row that drills down, and the
  previews' path a step down. A box carries it under its name, since ports
  line its border; a package in its bottom-right corner, where UML and EA put
  theirs. Compared on a sheet of specimens on 2026-12-05: UML's composite-state
  mark, two boxes joined by a line, read as two ports and a connection;
  Structurizr's magnifying glass also means search; SysML v2's ellipsis
  (§8.2.3.2) says only that something is left out. A double-click goes down a
  level and a single click still opens the line; in the previews the mark is a
  sign, in an SVG on its own a link.
- **Levels stay within one kind of view,** each about one concern. The
  deployment view draws the drone too, but opens no physical view.
- **A connection into a closed part** ends at the path, `radio.rf`, since the
  name alone repeats where two parts inside have ports of one name. **A closed
  box names its view,** for a reader on paper.
- **A closed branch is its box alone:** listing its functions was tried and
  spared little, and Cameo, Capella and FFBDs do not list them either.
- **A stack of layers is wide bands,** not a column of listed packages, which
  came out 266 × 839 px for the drone; packages side by side would set bands
  in one long row, so only a real stack is drawn so. A layer with no view of
  its own is a band too, its members in full.
- **The deployment view has no levels:** it exposes allocations, not the
  devices it draws, so nothing says that one view is below another.

## One model file per view

The examples keep one model file per view, and **a view file names nothing
from another view**, except:

```text
logical                   →  use case
requirements              →  use case
implementation            →  logical, requirements
physical                  →  logical, use case, requirements
deployment                →  implementation, physical
process                   →  implementation, use case
```

Every dependency points back towards what users need: a function tree names
the use case it refines, a requirement the use cases' subject as its own, a
component its functions and the requirements it satisfies, the product the
use cases' subject, and a scenario's people their actors. The use cases name
nothing. These rules are the examples' only, and [any link can be left
out](VIEWS.md): the web shop has no physical or deployment view. The example tests load each view with
only the files it depends on, so a name from any other fails. Both ends of an
allocation are named once: one `part sw { ... }` tree beside the allocations,
and one usage of the whole product, which also heads the physical view.

## Working on the code

You need Rust; `rust-toolchain.toml` pins the version. The repository's chores
are Rust too, `cargo xtask <task>`; `cargo xtask` alone lists them.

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
cargo xtask vscode-grammar          # the extension's grammar, ai/ and example copies
cargo xtask zed-grammar             # the Zed highlighting, and the copies ortho init and the preview carry
```

**Changes reach `main` only by pull request.** The rule set *Protect main*
forbids deleting or force-pushing `main` and merges only once CI
(`.github/workflows/ci.yml`) passes: the tests on Linux, Windows and macOS;
fmt, clippy and the generated grammars and copies up to date; the committed
diagrams matching a fresh render; OMG's models counted; the VS Code
extension's tests; and the Zed extension built, its queries checked against
the grammar it pins.
On `main`, CI publishes the deck to GitHub Pages. Dependabot opens grouped
updates monthly, leaving out the ELK crate, since a new version moves every
diagram. Vulnerabilities are reported privately ([SECURITY.md](SECURITY.md)).

- **A new keyword** goes in `KEYWORDS` in `lexer.rs`, and is then reserved;
  run `cargo xtask vscode-grammar` and `cargo xtask zed-grammar` after.
- **The VS Code extension** (`editors/vscode/`) helps people check and review
  models, which agents will mostly write. Its
  [README](editors/vscode/README.md) is its Marketplace page, and its
  version ortho's, which a test checks. It is plain JavaScript with no build
  step: `src/extension.js` holds the commands, the preview and the Problems;
  `src/server.js` starts `ortho lsp` for what the editor does with names,
  through Microsoft's `vscode-languageclient`, its one dependency (run `npm
  ci` in its folder before F5; the release runs `npm ci --omit=dev` before
  `vsce` packs it); `media/` the preview's page, `media/markdown.js` reading the table of
  requirements, `media/levels.js` sorting the views into tabs and
  `media/zoom.js` sizing a diagram to its zoom. Its
  grammar, `ai/`, `examples/`, LICENSE and icon are copies made by `cargo
  xtask vscode-grammar`, since `vsce` packs only its folder; its CHANGELOG is
  written by hand. The preview runs ortho on a copy of the model's files, as
  the editors hold them, laid out as in the workspace, so it names each file
  and writes the table as `ortho render -o diagrams` would. A diagram opens
  at Fit, the whole of it in the panel, enlarged no further than 150%, where
  ortho's smallest text, 9 px, is as large as VS Code's 13 px. Only what is
  below the header scrolls (`#page`), so the tabs and the zoom picker stay in
  view however far a zoomed diagram is scrolled to the side (a follow-up on
  #71); the page has no drag-to-pan, which would clash with clicking a box.
  Press F5 for
  a second window with the extension loaded and set **Ortho: Path** to
  `target/debug/ortho`. `npm test`, with `ORTHO_BIN` set, tests what needs no
  VS Code, including how `ortho render`'s `Wrote` lines and `file line n:
  message` problems are read, so keep those stable. The README's screenshot is
  linked at the commit that added it, so a new one needs the URL moved.
- **`ortho lsp`** (`src/lsp/`) is a language server over stdio, its JSON-RPC
  written by hand. A folder's `.sysml` files are one model, checked on every
  change with the open files as typed. It goes to definition and, in
  `names.rs`, outlines a file, hovers, finds references and renames. All of
  these read names through the linker's editor API (`names_in_chain`,
  `named_in`, `member_of`, `features_after`), so a name means what it means
  for the views, including the names the AST keeps as text. Outline and
  completion icons show what KerML says an element is (`Shown`): a definition
  as a type (Class, Struct, Enum, Function) and a usage as a member (Field,
  Property, EnumMember, Method). Port and interface definitions show as
  Interface, by Ola's choice; SysML v2 gives no icons. The outline leaves out
  relationships (imports, dependencies) and an annotation's features. A rename is
  refused when the model renamed would report more errors. `complete.rs` asks
  the parser what may come where the text breaks off (`continuation`), offers
  `declaration_starts` where a declaration may begin, and offers names only
  where SysML v2 writes a referring name. It looks them up in the model with
  the half-typed name cut out, or else with its line blanked. An editor with
  a preview and problems of its own, as the VS Code extension, starts it with
  the `initializationOptions` `page` and `problems` set to `false`.
  `tests/lsp.rs` drives it as an editor and a browser would.
- **The live preview** (`src/lsp/preview.rs`, `preview.html`) is a page `ortho
  lsp` serves on `127.0.0.1`, as Tinymist does, since Zed gives an extension
  no panel. It draws once typing pauses for half a second, keeps the views in
  memory until *Save all*, and posts `open` when a box or a link is clicked,
  which the server passes on as `window/showDocument`. It uses copies of
  `markdown.js` and `levels.js`, kept in `src/lsp/` by `cargo xtask
  zed-grammar`. It opens when a model file is opened and none is open, on a
  port from the project's path, and follows the model last opened, edited or
  saved. Another host name, or a post from another page, is refused.
- **`ortho init`** (`src/init/`) writes the AI instructions, and with
  `--example` an example, from the same files as the VS Code extension, which
  `cargo xtask zed-grammar` copies into `src/init/assets/`, since crates.io
  gets only `src/`. Instructions changed by hand are kept unless `--force`;
  AGENTS.md is written only where there is no agent file.
- **The Zed extension** (`editors/zed/`, its own Cargo workspace) is a Rust
  crate built to WebAssembly that starts `ortho lsp`, and Tree-sitter queries
  for Nomograph's tree-sitter-sysml (MIT), pinned in `extension.toml`;
  `highlights.scm` is written by `cargo xtask zed-grammar` from the VS Code
  grammar, so both colour alike. The language is named *SysML v2*, as Spec42
  names it. To try it, run *zed: install dev extension* on `editors/zed` (on
  Windows, from a copy outside WSL) and set `lsp.ortho.binary.path`.
- **The AI instructions,** a Claude Code skill, GitHub Copilot instructions
  and an `AGENTS.md`, are written once, in LANGUAGE.md, VIEWS.md and `ai/`
  (`WORKFLOW.md`, `MISTAKES.md`, `AGENTS.md`); only putting them together
  belongs to each way in. `tests/agent_files.rs` checks that each mistake
  draws the message shown and its fix loads cleanly.
- **The examples** cover three domains, so a change that suits only one
  shows: look at them in a browser whenever rendering changes. `tests/views/`
  holds views that draw what no example does, committed and checked too.
- **OMG's models**, EPL-2.0, are fetched, not committed; `tests/omg_models.rs`
  counts how many load, now all 252. The standard library's names, generated
  from them into `src/model/library.rs`, let `validator.rs` tell a library
  name from a typo.
- **OMG's pilot implementation**, the reference for SysML v2, also EPL-2.0,
  is fetched into `.pilot/` by `cargo xtask pilot-check` (Java 21), which
  checks every example, each block of LANGUAGE.md, each model in
  `tests/fixtures/` and each right shape in `ai/MISTAKES.md`, and fails on
  any error or warning but the library defect LANGUAGE.md names (accepted on
  `satisfy` lines only), or if a broken model passes. It pins the release
  OMG's models are fetched at: move the two together. `PilotCheck.java` gives
  a model in one file to one shared session, left out of its index as the
  Jupyter kernel leaves a cell, and each example a session of its own that
  reads every file before validating any, so their order does not matter.
- **The deck** inlines the committed diagrams, so render before `cargo xtask
  deck`; its table of the examples' sizes is typed by hand.
- **ELK** is pinned to an exact version; after an update, `cargo xtask
  render-examples` shows what moved. `tests/elk.rs` checks two small graphs
  against what elkjs makes of them.

## Releasing

`.github/workflows/release.yml` builds ortho for Linux (x86-64 and ARM,
linked statically), Windows (x86-64) and macOS (Apple silicon and Intel),
runs each on the examples where the runner can, and packs it with the README
and licence. For a tag `v` plus the version in `Cargo.toml`, it publishes
them as a GitHub release with their SHA-256 sums. Set the version in
`Cargo.toml` and `editors/vscode/package.json` by a pull request, then tag
the merged commit, or run the Release workflow on `main` with *publish*
ticked, which tags it itself:

```sh
git tag v0.9.0
git push origin v0.9.0
```

Each archive is named after its target alone, such as
`ortho-x86_64-unknown-linux-musl.tar.gz`, so
`releases/latest/download/<archive>` finds the newest. A pull request that
changes the build builds everything without publishing. The same workflow
packs the VS Code extension for each system VS Code names, each carrying that
system's ortho, and tests the Linux package and, on Mac runners, both Mac
ones. Nothing is published unless they pass. Then, after the GitHub release:

- **crates.io**, second, since `cargo binstall ortho` fetches the release's
  archive. A version can be yanked but never replaced; every run packs the
  crate and builds it with the Rust that `rust-version` names.
- **The VS Code Marketplace and Open VSX**, where a version can never be
  published again; `--skip-duplicate` lets a failed run be run again. Each job
  waits (`.github/scripts/await-extension.sh`) until its store serves every
  package, since for 0.3.0 the Marketplace dropped packages uploaded while it
  checked the first, and fails after 30 minutes.

All three use GitHub's short-lived token by *trusted publishing*, so the
repository holds no publishing secret: crates.io in the crate's settings, the
Marketplace in a policy on the publisher `ola-coding`, and Open VSX as a
trusted publisher on `ola-coding.ortho`, which it registers only for an
extension that exists: a new extension's first version needs a namespace
token in the secret `OVSX_PAT`, deleted afterwards.

**The Zed extension** is published by a pull request to
[zed-industries/extensions](https://github.com/zed-industries/extensions),
which carries this repository as a Git submodule:

```toml
[ortho]
submodule = "extensions/ortho"
path = "editors/zed"
version = "0.1.0"
```

A new version moves the submodule to the commit that sets it in
`editors/zed/extension.toml` and `Cargo.toml`. The version is the extension's
own: it downloads ortho's latest release, so a release of ortho reaches Zed
users without one, and a change to `ortho lsp` it relies on is released
first. Try it at the commit submitted, with no `ortho` on the PATH. The
branch is made in `ola-coding/extensions`, with `extensions.toml` and
`.gitmodules` kept sorted. Zed's
[AI policy](https://github.com/zed-industries/extensions/blob/main/AI_POLICY.md)
lets no agent contribute: an agent may prepare the branch, but a person who
has signed Zed's CLA opens the pull request and writes its description and
every reply. A pull request left unanswered for three weeks is closed.

## Backlog

Done:

- [x] **One Rust binary**, released from 0.1.0 to 0.9.0 on GitHub, crates.io,
  the VS Code Marketplace and Open VSX.
- [x] **SysML v2 as the spec writes it:** a grammar from the spec, all 252 of
  OMG's models, the spec's view definitions and graphical notation, imports,
  and *did you mean* in chains (#38 came from an outside report).
- [x] **Six views**, each to an SVG named after it, readable on landscape A4,
  with checks between them as warnings, compartments for realization, APIs
  and allocation, item flows on the physical view, and a dark theme.
- [x] **Requirements as a specification,** a `GridView` written as Markdown:
  a box for each requirement, the open ones at the top, and what each is
  satisfied by, verified by and derived from.
- [x] **Ways in:** `--watch`, the VS Code extension, `ortho lsp` with a live
  preview in the browser, `ortho init`, and the Zed extension.
- [x] **Security:** `main` protected, Dependabot, private vulnerability
  reporting. **Listed** in mycr0ft/awesome-sysml and
  daltskin/SysML-v2-Resources; jgsystemsconsulting/awesome-sysml-v2#5 and
  jgsystemsconsulting/awesome-mbse#30 wait for review.
- [x] **Paths through a link,** as macOS's `/var` is to `/private/var`, are
  named from the working folder (`relative_path`).
- [x] **[Levels](#levels):** a box with a view of its own drawn closed and
  linked to it, layers drawn as a stack, and the three examples split into
  levels that fit landscape A4.
- [x] **OMG's pilot implementation in CI** (`cargo xtask pilot-check`), with
  a standard library defect accepted on `satisfy` lines until
  Systems-Modeling/SysML-v2-Pilot-Implementation#832 is fixed.
- [x] **From every symbol to its line:** a click on a box, line, flow, port or
  message opens what declares it, and a level below is marked with a chevron.
  Highlighting a whole connection on hover was dropped (2026-12-05): a line
  already runs port to port, and lights up under the mouse.
- [x] **The formal part of a requirement** in a second table under its box,
  what its `requirement def` gives beside what it adds.
- [x] **State machines on the logical view** (decided with Ola on 2026-12-05,
  from SysML v2's Table 17, Kruchten's state charts and Capella's modes): a
  `StateTransitionView` of a `state def` beside the trees, a level below for a
  state holding states, and *exhibit states* on the part that runs it.
- [x] **The editor basics in `ortho lsp`:** completion, hover, an outline,
  find references and rename.
- [x] **Zoom in the VS Code preview** (#71 came from an outside request):
  Fit, a zoom picker in the header, and Ctrl+wheel or a pinch, decided with
  Ola on 2026-12-19 from drawn mock-ups.
- [x] **A pass or fail for CI and agents:** `ortho check` prints every
  problem `render` and `lsp` find, with its file, line and column, and exits
  1 on any error or warning, and 2 when the files cannot be read; a note on
  the drawing (too big for A4, a view kind ortho does not draw) passes,
  decided with Ola on 2026-12-20. Each problem has a short stable code,
  and the standard's constraint name as its rule where it has one (`CODES` in `src/check.rs`,
  listed in the README, kept in step by `tests/check.rs`), and the JSON a
  `format` version. `--format
  json` for agents, `--format github` for annotations on a pull request. The
  AI instructions check with it. Before 1.0, since a new exit code after it
  breaks pipelines.

Open, in priority order, the first two for 1.0 (decided with Ola on
2026-12-19):

- [ ] **Docs brought up to date:** the README's Limits still says no view
  draws states (they are drawn since 0.8.0) and that ortho is young, at
  version 0.9; the pitch deck shows two of the three examples.
- [ ] **1.0:** release. What stays stable is written down in
  [STABILITY.md](STABILITY.md): the commands, exit codes, the names of the
  files `render` writes, the SysML v2 LANGUAGE.md describes, and problems with
  their `file line n: message` form and codes; how a view looks, messages'
  wording and the Rust library are not.

After 1.0, perhaps, the first two first, being the most *as code*:

- [ ] **Test results as requirement status:** read the JUnit results CI
  writes and mark each requirement passed or failed through the verification
  case that verifies it.
- [ ] **Diagrams in pull requests:** a GitHub Action that comments the views
  a pull request changes, before and after, so a review need not picture the
  change from the text.
- [ ] **Questions an agent can ask:** `ortho mcp`, on the engine `ortho lsp`
  uses, answering *what satisfies REQ-5?* or *what breaks if this part is
  renamed?* without searching the text.
- [ ] **Numbers that compute:** load the standard library so units and
  constraints evaluate: attributes on part boxes (mass, power), budgets
  that add up, and a `require constraint` such as REQ-5's `capacity >= 1.5
  [L]` checked against the part that satisfies it.
- [ ] **The model as a website:** one static site of every view, its levels
  linked, and the requirements, for readers who never open an editor.
- [ ] **Interop:** reading `.kpar` and Sysand projects, the SysML v2 API,
  ReqIF or CSV for DOORS and Polarion; also PNG and PDF, and a formatter.

Not needed for 1.0:

- [ ] **Publish the Zed extension:** zed-industries/extensions#8349, opened on
  2026-11-15, waits for review. Try it on macOS and on a Linux desktop. When
  Nomograph's grammar reads `dependency A::b to C;` without `from`
  (nomograph/tree-sitter-sysml#4) and `satisfy a.b;`
  (nomograph/tree-sitter-sysml#5), move the pin and drop CI's allowance for
  both. Last, once Zed publishes the extension, a post in the SysML Forum.
  Always say SysML v2, never plain SysML, which reads as v1.
