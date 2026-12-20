<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/ortho-logo-dark.svg">
    <img src="logo/ortho-logo.svg" alt="ortho" width="320">
  </picture>
</h1>

**Architecture diagrams from SysML v2 text.** Write your model in the SysML v2
textual notation, commit it next to your code, and `ortho` draws six
architectural views of it as SVG, in SysML v2's own graphical notation, and
writes its requirements as a specification in Markdown. Just as a technical
drawing shows one object through several standard views, so the diagrams show
one model.

<p align="center">
  <img src="examples/coffee-machine/diagrams/physical-view-coffee-machine.svg"
       alt="ortho's physical view of a coffee machine: parts with ports, wired together, each listing the functions it performs"
       width="820">
</p>

## Why ortho

- **The model is the source, the diagrams follow.** Every view is drawn from
  the text, so a diagram cannot drift from the model, and a review shows the
  change to both.
- **Standard SysML v2, in and out.** ortho reads OMG SysML v2.0's textual
  notation, loading all 252 of OMG's example, training and validation models,
  and draws in its graphical notation (§8.2.3). Views are declared with the
  standard view definitions, so another SysML v2 tool reads the same model.
- **Written by AI agents, reviewed by people.** `ortho init` tells an agent
  the SysML v2 ortho reads and has it check its work with ortho; you review
  the text and the diagrams.
- **One program, nothing else.** No modelling tool, no licence server, no
  Java and no network calls. The same model gives the same SVG on a laptop
  and in CI.
- **Big models, level by level.** Give a subsystem, a branch of functions or
  a layer of software a view of its own, and the view above draws it closed,
  linked to it; software that stacks in layers is drawn as a stack.
- **Made for paper and slides.** Diagrams are sized for landscape A4, with a
  dark theme for slides.

## The six views

The [coffee machine example](examples/coffee-machine/), one model in six
views. Click a diagram to see it full size.

<table>
  <tr>
    <td align="center" valign="top"><a href="VIEWS.md#use-case-view"><b>Use case</b></a><br>
      <a href="examples/coffee-machine/diagrams/use-case-view-coffee-machine.svg"><img src="examples/coffee-machine/diagrams/use-case-view-coffee-machine.svg" alt="Use case view of the coffee machine" width="420"></a></td>
    <td align="center" valign="top"><a href="VIEWS.md#logical-view"><b>Logical</b></a><br>
      <a href="examples/coffee-machine/diagrams/logical-view-coffee-machine.svg"><img src="examples/coffee-machine/diagrams/logical-view-coffee-machine.svg" alt="Logical view of the coffee machine" width="420"></a></td>
  </tr>
  <tr>
    <td align="center" valign="top"><a href="VIEWS.md#implementation-view"><b>Implementation</b></a><br>
      <a href="examples/coffee-machine/diagrams/implementation-view-coffee-machine.svg"><img src="examples/coffee-machine/diagrams/implementation-view-coffee-machine.svg" alt="Implementation view of the coffee machine" width="340"></a></td>
    <td align="center" valign="top"><a href="VIEWS.md#physical-view"><b>Physical</b></a><br>
      <a href="examples/coffee-machine/diagrams/physical-view-coffee-machine.svg"><img src="examples/coffee-machine/diagrams/physical-view-coffee-machine.svg" alt="Physical view of the coffee machine" width="420"></a></td>
  </tr>
  <tr>
    <td align="center" valign="top"><a href="VIEWS.md#deployment-view"><b>Deployment</b></a><br>
      <a href="examples/coffee-machine/diagrams/deployment-view-coffee-machine.svg"><img src="examples/coffee-machine/diagrams/deployment-view-coffee-machine.svg" alt="Deployment view of the coffee machine" width="200"></a></td>
    <td align="center" valign="top"><a href="VIEWS.md#process-view"><b>Process</b></a><br>
      <a href="examples/coffee-machine/diagrams/process-view-coffee-machine.svg"><img src="examples/coffee-machine/diagrams/process-view-coffee-machine.svg" alt="Process view of the coffee machine" width="420"></a></td>
  </tr>
</table>

| View | Shows | Drawn from what you write |
| --- | --- | --- |
| Use case | How the system is used, and by whom | `use case`, `subject`, `actor`, `include` |
| Logical | What the system does: a tree of functions, the use case each refines, and the states it runs them in | `action def`, `action`, `#refinement dependency`, `state def`, `transition` |
| Implementation | The static structure of the software: packages, modules, their APIs and the functions they perform | `package`, `part def`, `port`, `perform` |
| Physical | The product itself: its parts, their ports, how they are wired and what flows between them | `part`, `port`, `connect`, `interface`, `flow` |
| Deployment | Which hardware runs which software | `allocate` |
| Process | How the software modules talk at run time, as a sequence of messages | `occurrence def`, `message` |

A model needs only the views it wants. [VIEWS.md](VIEWS.md) says what each
view is for, and [LANGUAGE.md](LANGUAGE.md) what to write for it.

## Requirements

A `GridView` of requirements is written rather than drawn: a specification in
Markdown, which GitHub shows as it is, with a box for each requirement's ID,
statement, rationale, status and formal part, and a traceability table
linking each to the parts and modules that satisfy it and the verification
cases that verify it.
This requirement, with `satisfy 'Water capacity';` in the water tank's part
def, is written as the
[coffee machine's](examples/coffee-machine/diagrams/requirements-coffee-machine.md)
REQ-5:

```sysml
requirement <'REQ-5'> 'Water capacity' {
    doc /* The machine shall hold at least 1.5 L of water. */
    @Rationale { text = "About a day's coffee for a household of four, so the tank needs filling once a day at most."; }
    subject machine : CoffeeMachine;
    attribute capacity : VolumeValue;
    require constraint { capacity >= 1.5 [L] }
}
```

## Install

In VS Code, install
[Ortho for SysML v2](https://marketplace.visualstudio.com/items?itemName=ola-coding.ortho)
from the Marketplace; in Cursor or VSCodium, from
[Open VSX](https://open-vsx.org/extension/ola-coding/ortho). It carries
ortho, so there is nothing else to install.

Otherwise, download ortho for your system from the
[latest release](https://github.com/ola-coding/ortho/releases/latest), unpack
it and put `ortho` (`ortho.exe` on Windows) in a folder on your `PATH`:

| System               | File                                      |
| -------------------- | ----------------------------------------- |
| Windows              | `ortho-x86_64-pc-windows-msvc.zip`        |
| macOS, Apple silicon | `ortho-aarch64-apple-darwin.tar.gz`       |
| macOS, Intel         | `ortho-x86_64-apple-darwin.tar.gz`        |
| Linux, x86-64        | `ortho-x86_64-unknown-linux-musl.tar.gz`  |
| Linux, ARM           | `ortho-aarch64-unknown-linux-musl.tar.gz` |

macOS refuses to open a file downloaded with a browser until
`xattr -d com.apple.quarantine ortho` lifts the quarantine. With
[Rust](https://rustup.rs) installed, `cargo install ortho` builds it from
[crates.io](https://crates.io/crates/ortho).

## Your first diagram

Create `logical.sysml`:

```sysml
package Functions {
    private import StandardViewDefinitions::*;

    action def MakeBeverage {
        action prepareWater {
            action storeWater;
            action heatWater;
        }
        action prepareCoffee {
            action grindBeans;
            action extractShot;
        }
        action controlMachine {
            action selectBeverage;
            action sequenceRecipe;
        }
    }

    view 'Logical view — Coffee Machine' : GeneralView {
        expose MakeBeverage;
    }
}
```

The `view` is the diagram: its name is the heading, and it shows what it
exposes. Render it:

```sh
ortho render logical.sysml -o diagrams
```

and open `diagrams/logical-view-coffee-machine.svg` in a browser.

## Commands

```text
ortho render <models...> -o <folder> [--theme light|dark-glass] [--watch]
ortho check <models...> [--format text|json|github]
ortho init [--example coffee-machine|survey-drone|web-shop]
ortho lsp
```

- **`render`** reads the `.sysml` files and folders given as one model and
  writes an SVG for each view, named after it: `view 'Logical view'` writes
  `logical-view.svg`, and `view <logical> 'Logical view'` writes
  `logical.svg`. A `GridView` of requirements is written as `.md` instead.
  `--watch` renders again on every save. A view too big to read on its page
  is still drawn, with a warning: [split it into levels](VIEWS.md#levels-and-layers).
- **`check`** reads the model as `render` does, writes nothing, and prints
  every problem with its file and line, then how many there are. It exits 1
  on any error, which is what SysML v2 forbids, or warning, a model that is
  valid but not consistent or finished; 2 when the files cannot be read; and
  0 otherwise. A note on the drawing, a view too big for its page or of a
  kind ortho does not draw, is printed but passes.
  Each problem ends with its code, such as `[unrefined-use-case]`; see
  [Problem codes](#problem-codes). `--format json` gives the problems as JSON, for
  agents; `--format github` as annotations on the lines of a pull request.
- **`init`** writes AI instructions into the folder: a skill for Claude Code,
  instructions for GitHub Copilot and an `AGENTS.md` for other agents.
  `--example` also copies an example model.
- **`lsp`** is a language server for Zed, Neovim, Helix, Emacs or any editor
  that speaks LSP: problems as you type; go to definition, hover, find
  references and rename; an outline; completion; and a live preview of the
  diagrams and the requirements in your browser, drawn as you type.

## In CI

Commit the models and what ortho writes from them. CI can then check the
model, failing on any error or warning, and render again, failing if a
diagram changed, since rendering is deterministic. In GitHub Actions:

```yaml
- name: Install ortho
  run: |
    curl -sSL https://github.com/ola-coding/ortho/releases/latest/download/ortho-x86_64-unknown-linux-musl.tar.gz | tar xz -C "$RUNNER_TEMP"
    echo "$RUNNER_TEMP/ortho-x86_64-unknown-linux-musl" >> "$GITHUB_PATH"
- name: The model has no problems
  run: ortho check models --format github
- name: Diagrams are up to date
  run: |
    ortho render models -o diagrams
    test -z "$(git status --porcelain diagrams)" || { git status diagrams; exit 1; }
```

`--format github` shows each problem on its line in the pull request. Give
the models' path from the repository's root, as here, so the annotations
find their files.

To stay on one version, use `releases/download/v0.9.0/` in place of
`releases/latest/download/`.

## Problem codes

`ortho check` gives each problem a short code that stays the same from release
to release, so a pipeline or an agent can act on it without reading the
message. Where the rule is the SysML v2 standard's own, the table gives the
standard's name for it too: a constraint of the language, as OMG's pilot
implementation reports it, or of its library. The JSON of `--format json`
has it as `"rule"` beside `"code"`, and `"format": 1`, which goes up only if
a field changes or goes away.

| Code | Level | What it means | Standard's rule |
|---|---|---|---|
| `syntax` | error | The file does not parse as SysML v2. | |
| `unresolved-name` | error | A name resolves to nothing. | |
| `feature-through-owner` | error | A qualified name reaches a feature through its owner, `A::B::c`; start at a usage and continue with dots. | |
| `part-type` | error | A part or actor is typed by something other than a part definition. | `validatePartUsagePartDefinition` |
| `perform-target` | error | `perform` names something that is not an action. | `validatePerformActionUsageReference` |
| `satisfy-target` | error | `satisfy` names something that is not a requirement. | `validateSatisfyRequirementUsageReference` |
| `verify-target` | error | `verify` names something that is not a requirement. | |
| `subject-first` | error | A use case, or its definition, declares an actor before its subject. | `validateCaseDefinitionSubjectParameterPosition`, `validateCaseUsageSubjectParameterPosition` |
| `derivation-end-not-requirement` | error | An end of a derivation is not a requirement. | |
| `derivation-one-original` | error | A derivation has no original requirement, or more than one. | |
| `derivation-none-derived` | error | A derivation has no derived requirement. | |
| `derivation-original-derived` | error | A derivation's original requirement is derived in it too. | `originalNotDerived` |
| `view-file-taken` | error | Two views would be written to the same file. | |
| `library-package-name` | warning | A top-level package has a standard library package's name and hides it. | |
| `duplicate-requirement-id` | warning | Two requirements in the tables have the same ID. | |
| `requirement-without-id` | warning | A requirement in a table has no ID. | |
| `unrefined-use-case` | warning | No function refines a use case. | |
| `unrefined-function-tree` | warning | A logical view draws a function tree beside use cases, and it refines none. | |
| `unperformed-function` | warning | No part or module performs a function. | |
| `unhosted-software` | warning | No deployment view allocates a module to a host. | |
| `allocated-module-not-drawn` | warning | A deployment allocates a module the implementation view does not draw. | |
| `allocated-part-not-drawn` | warning | A deployment allocates to a part the physical view does not draw. | |
| `unsatisfied-requirement` | warning | No part or module satisfies a requirement. | |
| `unverified-requirement` | warning | No verification case verifies a requirement. | |
| `view-too-big` | note | A view is too big to read on landscape A4. | |
| `view-kind-not-drawn` | note | A view is of a kind ortho does not draw. | |

## Examples

Three complete models, each with its views and requirements in its
`diagrams/` folder, its large views split into levels and its software a
stack of layers:

- [coffee-machine](examples/coffee-machine/): a bean-to-cup coffee machine in
  four subsystems, the best place to start reading.
- [survey-drone](examples/survey-drone/): an autonomous drone that maps a
  ground area, from planning the mission to a layered 3D map, with hardware
  from a flight controller to the cloud.
- [web-shop](examples/web-shop/): an online shop on AWS, software only, so
  four of the six views.

The [pitch deck](https://ola-coding.github.io/ortho/) shows every view of
the first two beside the model source.

## Limits

- **Six views, not every SysML v2 diagram.** States, calculations and
  constraints load, but no view draws them yet
  ([LANGUAGE.md](LANGUAGE.md#parsed-not-drawn)).
- **Requirements as a table, not a diagram.** The table says what each
  requirement is derived from, and what satisfies and verifies it; no view
  draws requirements as boxes and arrows.
- **No standard library.** ortho knows the library's names, so a model may
  use them, but does not load it.

ortho is young, at version 0.9. The [backlog](DEVELOPMENT.md#backlog) lists
what comes next, [STABILITY.md](STABILITY.md) what stays the same from
release to release, [DEVELOPMENT.md](DEVELOPMENT.md) how ortho works inside,
and issues are welcome.

## License

MIT, see [LICENSE](LICENSE).
