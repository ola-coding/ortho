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

- **The model is the source.** Every view is drawn from the text, so a
  diagram cannot drift from the model, and a review shows the change to both.
- **Standard SysML v2, in and out.** ortho reads OMG SysML v2.0's textual
  notation, loading all 252 of OMG's models, and draws in its graphical
  notation (§8.2.3), so another SysML v2 tool reads the same model.
- **Requirements checked against the design.** A table says who is
  responsible for each and whether the model's own numbers meet it: *met,
  1.9 L ≥ 1.5 L*. Requirements kept in DOORS, Polarion or Excel can be
  imported.
- **Written by agents, reviewed by people.** `ortho init` tells an agent the
  SysML v2 ortho reads and has it check its work; people review the text, the
  diagrams, or the model as a website.
- **One program.** No modelling tool, licence server, Java or network calls:
  the same model gives the same SVG on a laptop and in CI.
- **Big models, [level by level](VIEWS.md#levels-and-layers),** each view
  sized for landscape A4, with a dark theme for slides.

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

The requirements are written rather than drawn, as a
[specification in Markdown](examples/coffee-machine/diagrams/requirements-coffee-machine.md).
A model needs only the views it wants: [VIEWS.md](VIEWS.md) says what each
is for, and [LANGUAGE.md](LANGUAGE.md) what to write.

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
ortho site <models...> -o <folder> [--source <url>] [--theme light|dark-glass]
ortho init [--example coffee-machine|survey-drone|web-shop]
ortho import <file> -o <folder>
ortho lsp
```

The models are `.sysml` files and folders, read as one model.

- **`render`** writes each view the model declares as an SVG named after it:
  `view 'Logical view'` writes `logical-view.svg`, and
  `view <logical> 'Logical view'` writes `logical.svg`. A table of
  requirements is written as Markdown. `--watch` renders on every save.
- **`check`** writes nothing and prints every problem with its file, line
  and [code](LANGUAGE.md#problem-codes), such as two views that disagree, a
  unit of the wrong kind or a requirement the numbers do not meet. It exits 1 on an error or a
  warning, 2 when the files cannot be read, and 0 otherwise. `--format json`
  is for agents, `--format github` for the lines of a pull request.
- **`site`** writes the model as one web page, `index.html`, to click
  through as in the editor preview, which any web server can serve or a
  browser open from disk. With `--source`, a box opens the line that declares
  it at `<url>/<file>#L<line>`, the file named from the folder ortho runs in,
  and a link can name a view: `index.html#logical-view.svg`.
- **`init`** writes instructions for Claude Code, GitHub Copilot and other
  agents into a folder; `--example` copies an example model too.
- **`import`** reads requirements that DOORS, Polarion or another tool
  exported as ReqIF, a `.reqif` or `.reqifz`, or that an Excel sheet or a CSV
  file lists under a header row such as *ID*, *Requirement*, *Status*, and
  writes them once as SysML v2, the source from then on: `requirements.sysml`,
  a package for each specification, sheet and heading and each requirement
  with its ID, title and text, and `verification.sysml` for its test cases
  and planned methods. It writes over nothing, and says what SysML v2 has no
  place for.
- **`lsp`** is a language server for Zed, Neovim, Helix, Emacs or any editor
  that speaks LSP: problems as you type, the editor basics, and a live
  preview in the browser.

`render`, `site`, `init`, `import` and `lsp` exit 0 when they succeed and 1
when they fail. `ortho <command> --help` gives every option.

## In CI

Commit the models and the diagrams ortho writes from them, so a pull
request shows each view it changes, before and after, under *Files changed*.
This workflow checks the model, fails if a diagram is out of date, since
rendering is deterministic, and on `main` publishes the model as a website
with GitHub Pages:

```yaml
name: Model
on:
  push:
    branches: [main]
  pull_request:
permissions:
  contents: read
jobs:
  model:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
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
      - name: The model as a website
        run: ortho site models -o site --source "${{ github.server_url }}/${{ github.repository }}/blob/${{ github.sha }}"
      - uses: actions/upload-pages-artifact@v5
        with:
          path: site
  pages:
    if: github.ref == 'refs/heads/main'
    needs: model
    runs-on: ubuntu-latest
    permissions:
      pages: write
      id-token: write
    environment:
      name: github-pages
      url: ${{ steps.deploy.outputs.page_url }}
    steps:
      - id: deploy
        uses: actions/deploy-pages@v5
```

Paths from the repository's root, as here, let `--format github` put each
problem on its line in a pull request, and the site name the model's files
at the commit it was built from. The run gives the server's address, so this
works on github.com and GitHub Enterprise Cloud alike, GHE.com included: set
Settings → Pages → Source to *GitHub Actions*. On Enterprise Cloud the site
can be private, seen only by those who can read the repository, and on
GHE.com it must be; where Pages is not allowed, upload `site` with
`actions/upload-artifact` for readers to download. A new release may redraw
a diagram, so pin the version, `releases/download/v1.2.0/`.

## Examples

Three complete models, their views and requirements in `diagrams/`:

- [coffee-machine](examples/coffee-machine/): a bean-to-cup coffee machine in
  four subsystems, the best place to start reading.
- [survey-drone](examples/survey-drone/): an autonomous drone that maps a
  ground area, from planning the mission to a layered 3D map, with hardware
  from a flight controller to the cloud.
- [web-shop](examples/web-shop/): an online shop on AWS, software only, so
  four of the six views.

Each is also a website to click through, written by `ortho site` on every
change: the [coffee machine](https://ola-coding.github.io/ortho/coffee-machine/),
the [survey drone](https://ola-coding.github.io/ortho/survey-drone/) and the
[web shop](https://ola-coding.github.io/ortho/web-shop/). The
[pitch deck](https://ola-coding.github.io/ortho/) shows every view of the
first two beside the model source.

## Limits

- **Six views, not every SysML v2 diagram.** Calculations and the rest of
  SysML v2 load, but no view draws them
  ([LANGUAGE.md](LANGUAGE.md#parsed-not-drawn)).
- **Arithmetic, not analysis.** ortho knows the standard library's names,
  units and quantities, but does not load it. It works out values and
  constraints made of numbers, units and attributes, not calculations,
  functions or simulations.

[STABILITY.md](STABILITY.md) says what stays the same from release to
release, [DEVELOPMENT.md](DEVELOPMENT.md) how ortho works inside and what
comes next, and issues are welcome.

## License

MIT, see [LICENSE](LICENSE).
