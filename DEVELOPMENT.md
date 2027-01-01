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
`src/main.rs`: `render`, `check` (`src/check.rs`), `site` (`src/site/`), `lsp`
(`src/lsp/`), `init` (`src/init/`) and `import` (`src/import/`). The library
in `src/lib.rs` serves the tests and `xtask/`. `src/model/views.rs` says which
diagram a view is and names its file, and `src/pipeline.rs` runs that
diagram's extractor, layout and renderer on what the view exposes. A
`GridView` of requirements is written as Markdown, with no layout
(`src/diagrams/requirements.rs`, `src/render/requirements.rs`).

- **The parser is ortho's own,** written from the OMG specification, not
  copied from the EPL-licensed pilot implementation: `sysml-v2-lsp` offers no
  parser API, and OpenSysML's does not expose what the views draw.
- **ELK** lays out the implementation, physical and deployment views and the
  state machines, whose nested boxes, ports and labelled lines need it:
  [elk-rs](https://github.com/openedges/elk-rs), compiled in, with no Java
  and no service. The use cases, function trees and scenarios have a fixed
  shape, so ortho lays them out itself.
- **SVG is written as text,** with no renderer dependency, so the output is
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
ends and flow ends are references too, so a typo fails, with *did you mean*
for a segment of a chain (`chain_hint`), and is reported once, not again for
each name looked up through it (`after_a_reported_failure`). A redefined
feature is not inherited, what redefines it is (KerML §8.3.3.1.10), also where
a parameter redefines the one in its place without saying so.

**Names that name nothing** (`src/parser/names.rs`) make a model invalid
wherever they are written (KerML §8.2.3.5.1). The grammar keeps the names the
views follow as references, and all others as written: `namings` lists those,
for the problems and for an editor. Refusing a valid model is worse than
missing a typo, so a name is passed over where it may come from what ortho
does not see: an element of the library's whose features it does not know, or
something that names nothing and has an error of its own. What is known of the
library is in `src/model/library.rs`: its names, and the features it gives
each kind of element (SysML v2's Tables 31 and 32), a number or a quantity, a
standard view, and what its keywords such as `#derivation` annotate. Checked
on 2027-01-01 against OMG's pilot implementation with a right and a wrong name
in each place (`tests/names.rs`), and on the projects of Sysand's index.

**Grammar** (`src/parser/grammar.rs`, tokens in `lexer.rs`). What the views
draw has rules of its own, close to the spec's; every other definition and
usage shares one of three, which keep what they name as written. All sit in
one rule, `element`, whose prefix is read once before the keyword picks the
rule. A file stops at its first syntax error. **Conformance**
(`src/parser/validator.rs`) checks what the grammar cannot, all listed in
[LANGUAGE.md](LANGUAGE.md).

**Errors and warnings.** The standard says when a model is well-formed, not
when it is complete: `perform`, `allocate` and `#refinement` are optional, and
a view is a filter on the one model (§9.2.20). So an **error** is what the
standard forbids, or a name that resolves to nothing, and nothing is drawn; a
**warning** is a rule of ortho's method, two views that both exist and
disagree, and the model renders anyway, so work can go in any order and an
agent told to fix something does not delete the line instead; and a **missing
view** is neither. The warnings are found once for the whole model (`Gaps`),
each only once the views it compares exist; LANGUAGE.md's
[Problem codes](LANGUAGE.md#problem-codes) lists them, and `CODES` in
`src/check.rs` gives each problem its code. A view ortho cannot draw is
skipped with the reason (`why_undrawable`). Variability, `variation` and
`variant` (§7.6), is parsed but not yet read.

**Units** (`src/model/evaluate.rs`). Expressions are evaluated with the
standard library's units, which `cargo xtask library-units` reads with ortho's
parser into `src/model/units.rs`, facts only: each unit's names, dimension and
size in the coherent SI unit, and each quantity's dimension and unit type, by
which a fix suggests a unit people use (`EVERYDAY_UNITS`: litres before
`m^3`). It leaves out eight units whose value OMG's library gives another
dimension than their type, and puts right the tonne and the astronomical unit,
which it gives a factor 10⁶ and 10¹¹ out. A unit of the wrong kind is a
warning, not an error (decided with Ola on 2026-12-26): SysML v2 makes such a
value fail its type, but OMG's pilot implementation does not check it.

**Requirements met** (`src/model/verdict.rs`). A `satisfy` asserts that its
requirement holds, so its constraints are evaluated with the values its body
gives, in a *scene*: what declares the features, the most specific first, the
`satisfy`, the requirement, its defs, then the part, so a redefinition counts
before what it redefines, found by following `:>>` and never by name. A wrong
*met* is the worst answer, so whatever is not known is said instead: a `:=`,
several parts, °C beside K (the library's `'°C'` has no zero of its own), a
value through the subject. Bound in the `satisfy` only, for now (decided with
Ola on 2026-12-28): the spec's §7.21.4 and Annex A do so, and a verification
gives its measured values the same way.

## Layout and rendering

- **Text is measured without a browser:** `src/render/text_metrics.rs` embeds
  the widths of Arial and DejaVu Sans, which the SVG's font list draws with on
  Windows, Linux and Typst, and `measure_text()` takes the wider for each
  character. Boxes are sized with it, never with character counts.
- **ELK's quirks** (`src/layout/elk.rs`): edges come relative to their
  container, so `edgeCoords: ROOT` is set; laying out downwards, ELK reads a
  container's minimum size and content alignment with their axes swapped, so
  they are given swapped; elk-rs names the layered options
  `org.eclipse.elk.alg.layered.…`; `considerModelOrder` keeps siblings in the
  order declared wherever no crossing forbids it.
- **Rows ELK would make too long are gridded by ortho:** a package no line
  reaches into, in declared order (`grid_of`), and more than three siblings
  joined alike to one box (`bundle_node`), each one box to ELK.
- **The physical view is laid out both ways,** down and right, keeping
  whichever prints larger on landscape A4 (`LayoutOptions::landscape`), so a
  chain of parts is a row. It draws instances, not types, so a type fitted
  twice is two boxes.
- **A stack of layers** (`NodeShape::Band`, `src/layout/stack.rs`): where the
  implementation view's top packages stack by their imports (`stacked`, a
  cycle broken in declared order), each is a band of its members, all equally
  wide (`stand_bands_equally_wide`). ELK lays them out with each «import»
  label in a layer of its own (`LayoutOptions::labelled_lines`), then
  `line_up_stack` sets the bands in one column: an import to the next layer
  straight down, one past a layer in a lane on the right, one back up on the
  left, since ELK moved a passed layer aside for the line.
- **Deployment is packed, not layered** (`rectpacking`, one level at a time).
- **A state machine reads left to right** (`LayoutOptions::rightwards`,
  `src/diagrams/states.rs`), its cycles broken in the order the states are
  declared, so a transition back runs back. `then b;` parses as a usage named
  `b` marked `then`; after `entry;` it is where the machine starts, and `b`
  is looked up among the states alone.
- **The logical view is laid out by ortho** (`src/layout/tree.rs`): a family
  of leaves down a spine, any other family in a row off a bus, a family
  holding a closed branch in a row (`layout_closed_tree`). **So is the use
  case view** (`src/layout/use_case.rs`), as SysML v2 draws a use case (Part
  1, Table 23), its groups filling rows as wide as landscape A4.
- **Realization, APIs and allocation are compartments,** since a line from a
  function to its realizer would need both on one diagram; `padding_of` makes
  room for them above nested parts.
- **Flow names** are placed after the layout, clear of every box, port, name
  and line (`src/layout/flow_labels.rs`); only when one finds no place is the
  diagram laid out again with ELK keeping room for every name.
- **Sequence diagrams bypass ELK** (`src/render/sequence.rs`), with no
  activation bars, since SysML v2 draws none.
- **Each box, line, flow and port carries the file and line** that declare
  it, `data-file` and `data-line`, so a viewer opens the line on a click: for
  a branch of the function tree the function below, for a port on a closed
  part's border the inner port, for a state machine's dot its `entry`, for its
  bullseye the first transition there. A line or message is drawn over an
  unseen 8 px stroke (`class="hit"`), and a port has an unseen square above
  every line, so it wins where a line ends on it.
- **Drawn for landscape A4** (`src/render/page.rs`): a view whose 12 px names
  would print below 6 pt on A4 inside 10 mm margins, about 1570 × 1077 px,
  gets a note.
- **Themes are colour only** (`src/render/theme.rs`): a test asserts both
  themes place everything alike.

## Levels

A box with a view of its own one level down (`Levels`, `src/model/views.rs`)
is drawn closed and carries a mark, an `<a href>` to that view's file. The
view that opens a box is of the same kind and the same kind of diagram, a
state machine or not, and exposes the box's element a level below: for a box
inside another, or below it in a tree, any such view; for one at the top of
its diagram, a view exposing only some of the boxes there; of two, the one
declared first. A box is closed wherever it opens a level (`Levels::closed`),
and what a closed box shows opens nothing, one level at a time. `expose
X::**;` draws every level.

What a closed box shows: a part lists its parts, a line from outside ending
on its border at the inner end's path, `radio.rf`
(`extract_folded_physical_graph`); a branch is its box alone
(`extract_folded_logical_graph`), and so is a state, a transition into it
ending on its border (`extract_folded_state_graph`); a package is a band or
lists its members (`extract_folded_implementation_graph`). The mark is the
view's name, without the lead-in both names share (`name_seen_from`), and a
chevron, on a line `MARK_ROOM` high, for which the box grows (`mark_width`,
`padding_of`). Each SVG names its kind on its root, `data-kind="physical"`,
and the previews give each kind one tab (`levels.js`), the top first, the
level below in its place on a click, and a path back up.

**Why so** (decided with Ola from 2026-11-28 to 12-05, trying each step in the
VS Code preview). SysML v2 defines no navigation and no drill-down mark
(§7.26.4), but a diagram and each compartment of a box are views that nest
(§7.26.5, §8.2.3.1), a part may list its parts as text, and `expose X::**;`
exposes every level (§7.26.2): the model's own views say where the levels
are, and nothing is invented, merged or dropped. Cameo, Enterprise Architect,
Capella and Structurizr open another diagram from a box; SysON and Tom
Sawyer expand boxes in place, which would make a saved SVG depend on what
someone clicked.

- **The mark is `Drone ›`,** as a tree view marks a node it can open: under a
  box's name, since ports line its border, and in a package's bottom-right
  corner, where UML and EA put theirs. On a sheet of specimens, UML's
  composite-state mark read as two ports and a connection, a magnifying glass
  means search, and SysML v2's ellipsis (§8.2.3.2) says only that something
  is left out. **A closed box names its view,** for a reader on paper.
- **One click goes down a level,** in place of the desktop tools'
  double-click, so a reader stays in the diagrams down to a box with none,
  whose click opens its line; the box that frames a level is the element
  above, and opens its line (decided with Ola on 2026-12-26, after feedback
  from users). In the previews the mark is a sign, in an SVG on its own a
  link.
- **Levels stay within one kind of view,** each about one concern, and **the
  deployment view has none:** it exposes allocations, not the devices it
  draws, so nothing says one view is below another.
- **A connection into a closed part ends at the path,** since the name alone
  repeats where two parts inside have ports of one name.
- **A closed branch is its box alone,** as in Cameo, Capella and FFBDs:
  listing its functions spared little.
- **A stack of layers is wide bands,** not a column of listed packages (266 ×
  839 px for the drone), and only a real stack, since packages side by side
  would be one long row of bands. A layer with no view of its own is a band
  too, its members in full.

## One model file per view

The examples keep one model file per view, and a view file names nothing
from another view but these, each pointing back towards what users need:

```text
logical                   →  use case
requirements              →  use case
implementation            →  logical, use case, requirements
physical                  →  logical, use case, requirements
deployment                →  implementation, physical, requirements
process                   →  implementation, use case
```

These rules are the examples' only, and [any view can be left
out](VIEWS.md), as the web shop leaves out the physical and deployment views.
The example tests load each view with only the files it depends on, so a
name from any other fails. Both ends of an allocation are named once: one
`part sw { ... }` tree beside the allocations, and one usage of the whole
product, which also heads the physical view.

## Importing requirements

`ortho import` reads the ReqIF that DOORS, DOORS Next, Polarion and most tools
export, or an Excel sheet or a CSV file, and writes the requirements once as
SysML v2, the source from then on,
with no way back: teams move off these tools rather than keep requirements in
two places (decided with Ola on 2026-12-26, from exports published on
GitHub). `reqif.rs` reads the file with roxmltree, which refuses a DTD, so no
entity reaches outside it, and `zip.rs` opens a `.reqifz` with miniz_oxide,
each file inflated to at most 1 GiB. `sysml.rs` maps, finding
attributes by the names of the ProSTEP iViP implementation guide,
`ReqIF.ForeignID`, `ReqIF.Text`, `ReqIF.ChapterName` and `ReqIF.Name`, then
by a few that tools of their own use. What it writes it checks with `check`
first, and it writes over nothing.

- **A specification is a package and a heading a package in it;** an item
  with text is a requirement, its ID the short name, DOORS's number after its
  module's `ReqIF.Prefix`; its title the name, unless it is the ID or the
  start of the text, as Polarion fills it in; its text the `doc`. Names made
  from the statement were tried and dropped: too many alike, and only in
  English.
- **A status is a `StatusKind`:** approved, accepted and the like none, since
  merging a reviewed change approves it; draft and new open; proposed tbc;
  rejected, obsolete and deleted not imported.
- **A link is written only where SysML v2 has one:** a derivation, a
  `#refinement`, and a test case's *verifies* as a `verification def` whose
  objective verifies the requirement. DOORS's *Satisfies* between
  requirements, from a lower level to the one above, is a derivation too,
  since in SysML v2 the design satisfies a requirement; the report says so. A
  planned *Verification Method* is a case of its own, `'Verify KET-12'`,
  unless a test case in the file verifies the requirement, since SysML v2 puts
  the method on the case. Every other link, attribute and picture is left out,
  and said.
- **A sheet is a specification,** with no standard to follow: `table.rs`
  finds the header row, in the first 20, by a column for the text, such as
  *Requirement*, and the others by their English headers: ID, title,
  status, verification method, section and parent. A row with text is a
  requirement, `'Row 12'` its ID when it has none, as Excel numbers the row;
  a row with one cell filled and no text a heading, a number such as 3.1
  giving its depth; a parent nests it. `xlsx.rs` reads a workbook's cells,
  not their formatting, and `csv.rs` a CSV file in UTF-8 or Windows-1252,
  split by the comma, semicolon or tab that finds the most columns in the
  header row.
- **`tests/reqif/`** holds `every-rule.reqif`, written for a rule each, and
  files shaped as DOORS and Polarion export, and **`tests/sheets/`** a
  workbook and a CSV file shaped as Excel saves them, all written for ortho;
  `cargo xtask pilot-check` checks what the import writes from the ReqIF.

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
cargo xtask library-units           # list the standard library's units and quantities
cargo xtask vscode-grammar          # the extension's grammar, ai/ and example copies
cargo xtask zed-grammar             # the Zed highlighting, and the copies ortho init, the preview and the site carry
```

**Changes reach `main` only by pull request.** The rule set *Protect main*
forbids deleting or force-pushing `main` and merges only once CI
(`.github/workflows/ci.yml`) passes: the tests on Linux and Windows; fmt,
clippy and the generated grammars and copies up to date; the committed
diagrams matching a fresh render; OMG's models counted; the VS Code
extension's tests; and the Zed extension built, its queries checked against
the grammar it pins. A change to documents nothing builds, tests or copies,
such as the backlog, runs none of it, and those checks pass as skipped. On
`main`, CI publishes the deck to GitHub Pages, and beside it each example as
`ortho site` writes it, at `/<example>/`.
Dependabot opens grouped updates monthly, leaving out the ELK crate, since a
new version moves every diagram. Vulnerabilities are reported privately
([SECURITY.md](SECURITY.md)).

- **A new keyword** goes in `KEYWORDS` in `lexer.rs`, and is then reserved;
  run `cargo xtask vscode-grammar` and `cargo xtask zed-grammar` after.
- **The VS Code extension** (`editors/vscode/`) helps people check and review
  models, which agents will mostly write. Its
  [README](editors/vscode/README.md) is its Marketplace page, its CHANGELOG is
  written by hand, and its version is ortho's, which a test checks. It is
  plain JavaScript with no build step: `src/extension.js` holds the commands,
  the preview and the Problems; `src/server.js` starts `ortho lsp` through
  `vscode-languageclient`, its one dependency (run `npm ci` before F5; the
  release runs `npm ci --omit=dev`); `media/` holds the preview's page. Its
  grammar, `ai/`, `examples/`,
  LICENSE and icon are copies made by `cargo xtask vscode-grammar`, since
  `vsce` packs only its folder. The preview runs ortho on a copy of the
  model's files as the editors hold them, laid out as in the workspace. A
  diagram opens at Fit, enlarged no further than 150%, where ortho's 9 px text
  is as large as VS Code's 13 px; only what is below the header scrolls
  (`#page`); and there is no drag-to-pan, which would clash with clicking a
  box. Press F5 for a window with the extension loaded and set **Ortho:
  Path** to `target/debug/ortho`. `npm test`, with `ORTHO_BIN` set, tests how
  `ortho render`'s `Wrote` lines and `file line n: message` problems are
  read, so keep those stable. The README's screenshot is linked at the commit
  that added it, so a new one needs the URL moved.
- **`ortho lsp`** (`src/lsp/`) is a language server over stdio, its JSON-RPC
  written by hand, checking a folder's `.sysml` files as one model on every
  change, with the open files as typed. Definition, and in `names.rs` the
  outline, hover, references and rename, read names through the linker's
  editor API (`names_in_chain`, `named_in`, `member_of`, `features_after`),
  so a name means what it means for the views. Icons show what KerML says an
  element is (`Shown`), a definition as a type and a usage as a member; port
  and interface definitions show as Interface, by Ola's choice, since SysML v2
  gives no icons. A rename is refused when the renamed model would report
  more errors. `complete.rs` asks the parser what may come where the text
  breaks off (`continuation`), offers `declaration_starts` where a
  declaration may begin, and names only where SysML v2 writes a referring
  name. An editor with
  a preview and problems of its own starts it with the
  `initializationOptions` `page` and `problems` set to `false`. `tests/lsp.rs`
  drives it as an editor and a browser would.
- **The live preview** (`src/lsp/preview.rs`, `preview.html`) is a page
  `ortho lsp` serves on `127.0.0.1`, as Tinymist does, since Zed gives an
  extension no panel, on a port from the project's path. A click posts
  `open`, passed on as `window/showDocument`; another host name, or a post
  from another page, is refused. Its `markdown.js` and `levels.js` are copies
  made by `cargo xtask zed-grammar`.
- **The site** (`src/site/`) is one page holding the model as JSON, with
  nothing to fetch, so a company can host it inside: private Pages on
  Enterprise Cloud, GHE.com included, any web server, or the file from a run.
  It runs the VS Code preview's `preview.js`, `zoom.js` and `preview.css`,
  copies `cargo xtask zed-grammar` makes, with `site.js` in VS Code's place
  (`window.orthoHost`), and `site.css` gives the `--vscode-*` colours
  GitHub's. A click opens `<source>/<file>#L<line>` in the same tab, and
  each view shown is a step in the browser's history, so Back returns to it;
  paths are from the working folder, so CI runs it in the repository's root.
  Clicks act as in the editor, with no save buttons, and a requirement's
  element opens its line, not a diagram, until colleagues have used it
  (decided with Ola on 2026-12-23).
- **The AI instructions,** a Claude Code skill, GitHub Copilot instructions
  and an `AGENTS.md`, are written once, in LANGUAGE.md, VIEWS.md and `ai/`;
  only putting them together belongs to `ortho init` and the VS Code
  extension. `ortho init` writes them, and with `--example` an example, from
  copies `cargo xtask zed-grammar` makes in `src/init/assets/`, since
  crates.io gets only `src/`; instructions changed by hand are kept unless
  `--force`, and AGENTS.md is written only where there is no agent file.
  `tests/agent_files.rs` checks that each mistake in `ai/MISTAKES.md` draws
  the message shown and its fix loads cleanly.
- **The Zed extension** (`editors/zed/`, its own Cargo workspace) is a Rust
  crate built to WebAssembly that starts `ortho lsp`, with Tree-sitter
  queries for Nomograph's tree-sitter-sysml (MIT), pinned in
  `extension.toml`; `cargo xtask zed-grammar` writes `highlights.scm` from the
  VS Code grammar, so both colour alike. The language is named *SysML v2*, as
  Spec42 names it. To try it, run *zed: install dev extension* on
  `editors/zed` (on Windows, from a copy outside WSL) and set
  `lsp.ortho.binary.path`.
- **The examples** cover three domains, so a change that suits only one
  shows: look at them whenever rendering changes. `tests/views/` holds views
  that draw what no example does, committed and checked too.
- **OMG's models**, EPL-2.0, are fetched, not committed; `tests/omg_models.rs`
  counts how many load, now all 252. The standard library's names, and the
  features it gives each kind of element, such as a part's `ownedPorts`,
  generated from them into `src/model/library.rs`, let `names.rs` tell a
  library name from a typo.
- **OMG's pilot implementation**, also EPL-2.0, is fetched into `.pilot/` by
  `cargo xtask pilot-check` (Java 21), which checks every example, each block
  of LANGUAGE.md, each model in `tests/fixtures/`, each right shape in
  `ai/MISTAKES.md` and what `ortho import` writes from `tests/reqif/`,
  failing on any error or warning but the library defect LANGUAGE.md names
  (accepted on `satisfy` lines only), or if a broken model passes. It pins the release OMG's models are fetched at: move the two
  together. `PilotCheck.java` gives the one-file models one shared session,
  each left out of its index as a Jupyter cell is, and each example a session
  that reads every file before validating any.
- **The deck** inlines the committed diagrams, so render before `cargo xtask
  deck`; its table of the examples' sizes is typed by hand.
- **ELK** is pinned to an exact version; after an update, `cargo xtask
  render-examples` shows what moved. `tests/elk.rs` checks two small graphs
  against what elkjs makes of them.

## Documentation

Short, and each topic in one home, linked from the others rather than said
again (decided with Ola on 2026-12-25, after actionlint, Ruff and
ShellCheck, whose READMEs are front doors and whose codes have a reference
of their own):

| File | For | Holds |
|---|---|---|
| README.md | people new to ortho | what it is, the pictures, install, a first diagram, a line per command, one CI workflow, the examples, links; about 1,000 words |
| VIEWS.md | people learning the six views, and agents | what each view is for, levels and layers, how to word a requirement |
| LANGUAGE.md | mainly agents writing models | what to write and what it draws; the problem codes, each warning linked to its rule in VIEWS.md |
| `ai/` | agents writing models | WORKFLOW.md the steps, MISTAKES.md tested wrong and right shapes |
| STABILITY.md | people and agents using ortho | what stays the same through 1.x |
| SECURITY.md | anyone who finds a vulnerability | how to report it, which releases get fixes |
| DEVELOPMENT.md | people and agents developing ortho | internals, decisions, releasing, the backlog |
| `editors/*/README.md` | people installing an extension | store pages, which stand alone |

A command's options are in `ortho <command> --help`, and changes in the
release notes. GitHub Copilot's instructions bundle LANGUAGE.md and `ai/`
but not VIEWS.md, so a rule of the method an agent must follow needs a line
in WORKFLOW.md too.

## Releasing

`.github/workflows/release.yml` builds ortho for Linux (x86-64 and ARM,
linked statically), Windows (x86-64) and macOS (Apple silicon and Intel),
runs each on the examples where the runner can, packs it with the README and
licence, and packs the VS Code extension for each system VS Code names, each
carrying that system's ortho, testing the Linux package and, on Mac runners,
both Mac ones. A pull request that changes the build builds everything
without publishing. Set the version in `Cargo.toml` and
`editors/vscode/package.json` by a pull request, with the release's notes in
`.github/release-notes.md` under a first line naming the version, then tag the merged commit,
or run the Release workflow on `main` with *publish* ticked, which tags it
itself:

```sh
git tag v1.0.0
git push origin v1.0.0
```

Nothing is published unless every build and test passes. Then, in order:

- **The GitHub release,** with SHA-256 sums, each archive named after its
  target alone, such as `ortho-x86_64-unknown-linux-musl.tar.gz`, so
  `releases/latest/download/<archive>` finds the newest.
- **crates.io**, second, since `cargo binstall ortho` fetches the release's
  archive. A version can be yanked but never replaced; every run packs the
  crate and builds it with the Rust that `rust-version` names.
- **The VS Code Marketplace and Open VSX**, where a version can never be
  published again; `--skip-duplicate` lets a failed run be run again. Each
  job waits until its store serves every package
  (`.github/scripts/await-extension.sh`), failing after 30 minutes, since for
  0.3.0 the Marketplace dropped packages uploaded while it checked the first.

All three use *trusted publishing*, so the repository holds no publishing
secret: crates.io in the crate's settings, the Marketplace in a policy on the
publisher `ola-coding`, and Open VSX as a trusted publisher on
`ola-coding.ortho`, which it registers only for an extension that exists: a
new extension's first version needs a namespace token in the secret
`OVSX_PAT`, deleted afterwards.

**The Zed extension** is published by a pull request to
[zed-industries/extensions](https://github.com/zed-industries/extensions),
which carries this repository as a Git submodule (`extensions/ortho`, with
`path = "editors/zed"` in its `extensions.toml`). A new version moves the submodule to the commit that sets it in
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

- [x] **One Rust binary**, released from 0.1.0 to 1.0.0 on GitHub, crates.io,
  the VS Code Marketplace and Open VSX.
- [x] **SysML v2 as the spec writes it:** a grammar from the spec, all 252 of
  OMG's models, the spec's view definitions and graphical notation, and *did
  you mean* in chains (#38 came from an outside report).
- [x] **Six views**, each to an SVG named after it, readable on landscape A4,
  with checks between them as warnings, and a dark theme.
- [x] **Requirements as a specification,** a `GridView` written as Markdown:
  a box for each requirement, the open ones first, what each is satisfied by,
  verified by and derived from, and its formal part in a second table.
- [x] **Ways in:** `--watch`, the VS Code extension, `ortho lsp` with a live
  preview in the browser, `ortho init`, and the Zed extension.
- [x] **Security:** `main` protected, Dependabot, private vulnerability
  reporting. **Listed** in mycr0ft/awesome-sysml and
  daltskin/SysML-v2-Resources; jgsystemsconsulting/awesome-sysml-v2#5 and
  jgsystemsconsulting/awesome-mbse#37 wait for review.
- [x] **Paths through a link,** as macOS's `/var` is to `/private/var`, are
  named from the working folder (`relative_path`).
- [x] **[Levels](#levels),** layers drawn as a stack, and the three examples
  split into levels that fit landscape A4.
- [x] **OMG's pilot implementation in CI,** with a standard library defect
  accepted on `satisfy` lines until
  Systems-Modeling/SysML-v2-Pilot-Implementation#832 is fixed.
- [x] **From every symbol to its line:** a click on a box, line, flow, port or
  message opens what declares it. Highlighting a whole connection on hover
  was dropped (2026-12-05): a line already runs port to port, and lights up
  under the mouse.
- [x] **State machines on the logical view** (decided with Ola on 2026-12-05,
  from SysML v2's Table 17, Kruchten's state charts and Capella's modes): a
  `StateTransitionView` of a `state def` beside the trees, a level below for a
  state holding states, and *exhibit states* on the part that runs it.
- [x] **The editor basics in `ortho lsp`:** completion, hover, an outline,
  find references and rename.
- [x] **Zoom in the VS Code preview** (#71 came from an outside request):
  Fit, a zoom picker in the header, and Ctrl+wheel or a pinch, decided with
  Ola on 2026-12-19 from drawn mock-ups.
- [x] **A pass or fail for CI and agents:** `ortho check`, with a stable code
  for each problem (`CODES`, kept in step with LANGUAGE.md by
  `tests/check.rs`), and the JSON a `format` version. A note on the drawing
  passes (decided with Ola on 2026-12-20). Before 1.0, since a new exit code
  after it breaks pipelines.
- [x] **The docs for 1.0,** shortened so that each document has one purpose
  and says each thing once (2026-12-20).
- [x] **The pitch deck** shows all three examples, the web shop on a sheet of
  its own, and `ortho check` in the steps and in CI (2026-12-20).
- [x] **1.0.0** (2026-12-20): what stays stable is in
  [STABILITY.md](STABILITY.md).
- [x] **The model as a website:** `ortho site`, hostable inside a company
  (2026-12-23). GitHub shows HTML in a repository as its source, so the page
  needs Pages or a download.
- [x] **The docs for 1.1** (2026-12-25), into the homes in
  [Documentation](#documentation): the README a front door of about 1,000
  words, with one CI workflow, and the problem codes in LANGUAGE.md.
- [x] **1.1.0** (2026-12-25): `ortho site`, and the docs for 1.1.
- [x] **Diagrams in pull requests** were dropped (2026-12-25): the
  committed SVGs already show each changed view before and after under
  *Files changed*, and a bot that comments them would need write access,
  which pull requests from forks don't get, and somewhere to keep images.
- [x] **One click to drill deeper,** in the previews and on the site, in
  place of the double-click (2026-12-26).
- [x] **Requirements imported** from DOORS, Polarion and other tools as ReqIF,
  and from Excel and CSV, once, into SysML v2: [Importing
  requirements](#importing-requirements) (2026-12-26).
- [x] **A requirement satisfied by its subject** (2026-12-28): a `satisfy`
  makes its part the requirement's subject (§8.4.17.3), so the coffee
  machine's parts no longer satisfy the machine's requirements, and
  `satisfier-not-subject` warns of one that does. The standard comes before
  the six views and ortho's conventions (decided with Ola).
- [x] **The examples reviewed** (2026-12-28) against the standard and the rules
  above: in all three the system satisfies its requirements and allocates
  them, and requirements with figures have constraints. Mistakes no tool finds
  are gone too, such as an availability beyond what the AWS services it needs
  promise together.
- [x] **1.2.0** (2026-12-28): `ortho import`, requirements checked against the
  design, and who is responsible for each.
- [x] **Who is responsible for a requirement,** under *Allocated to* in the
  table (decided with Ola on 2026-12-28), as SysML v2's Annex A allocates one:
  the machine satisfies its requirements, so the table no longer named the
  parts. The standard fixes no columns, and DOORS and Polarion leave the links
  to each project. Each section has a table of its own, with only the links
  it has, since the machine's requirements are allocated and the parts' derived.
- [x] **Numbers that compute** (2026-12-28, cut down with Ola on 12-26): the
  library's units with `wrong-unit`, and whether each requirement is met, in
  the table and as `requirement-not-met`: [Parsing](#parsing).
- [x] **Valid SysML v2 that ortho refused** (2027-01-01), found by checking the
  52 projects on Sysand's public index: most ways to say what a flow carries,
  a state's `do action` named from outside it, the library's features in a
  chain, and `metadata m defined by M;`. Each was checked first against the
  standard and OMG's pilot implementation.
- [x] **Unknown names everywhere** (2027-01-01): ortho reported them only in
  what its views follow. Now a model that uses the library without importing
  it is refused too, as the standard has it, with the import to add:
  [Parsing](#parsing). Large models are read several times faster.
- [x] **1.2.1** (2027-01-01): valid models that 1.2.0 refused, and the unknown
  names it missed.

Next, in order (reordered with Ola on 2026-12-26, after feedback from
users):

- [ ] **Questions an agent can ask:** `ortho mcp`, on the engine `ortho lsp`
  uses, answering *what satisfies REQ-5?* or *what breaks if this part is
  renamed?* without searching the text.
- [ ] **Interop:** reading `.kpar` and Sysand projects and the SysML v2 API;
  also PNG and PDF, and a formatter.

Waiting:

- [ ] **Budgets and values on part boxes,** such as mass and power, wait
  until colleagues ask for them (2026-12-26).
- [ ] **Test results as requirement status:** read the JUnit results CI
  writes and mark each requirement passed or failed through the verification
  case that verifies it. Ola's colleagues want it thought through first
  (2026-12-26): results from CI lie partly outside SysML v2, and ortho stays
  true to the standard.

Not tied to a release:

- [ ] **Publish the Zed extension:** zed-industries/extensions#8349, opened on
  2026-11-15, waits for review. Try it on macOS and on a Linux desktop. When
  Nomograph's grammar reads `dependency A::b to C;` without `from`
  (nomograph/tree-sitter-sysml#4) and `satisfy a.b;`
  (nomograph/tree-sitter-sysml#5), move the pin and drop CI's allowance for
  both. Last, once Zed publishes the extension, a post in the SysML Forum.
  Always say SysML v2, never plain SysML, which reads as v1.
