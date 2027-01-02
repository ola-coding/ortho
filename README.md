<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/ortho-logo-dark.svg">
    <img src="logo/ortho-logo.svg" alt="ortho" width="320">
  </picture>
</h1>

**Architecture diagrams from SysML v2 text.** Write your model in the textual
notation of SysML v2, and keep it beside your code. `ortho` draws six views of it
as SVG, in the graphical notation of SysML v2, and writes its requirements as a
Markdown table.

<p align="center">
  <img src="examples/coffee-machine/diagrams/physical-view-coffee-machine.svg"
       alt="ortho's physical view of a coffee machine: parts with ports, wired together, each listing the functions it performs"
       width="820">
</p>

## Why ortho

- **The model is the source.** ortho draws each view from the text. Thus, a
  diagram always agrees with the model.
- **Standard SysML v2.** ortho reads the notation of OMG SysML v2.0, and loads all
  252 models from OMG. Other SysML v2 tools can read the same model.
- **Requirements against the design.** A table shows who is responsible for each
  requirement, and if the values in the model meet it: *met, 1.9 L ≥ 1.5 L*.
- **Agents write, people review.** `ortho init` teaches an AI agent to write a
  model with you and to check its work.
- **One program.** There is no modeling tool, license server, Java or network call.
  The same model always gives the same SVG.

## The six views

These are the views of the [coffee machine example](examples/coffee-machine/).
Click a diagram to see its full size.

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

The [requirements](examples/coffee-machine/diagrams/requirements-coffee-machine.md)
are a table. All views are optional. [VIEWS.md](VIEWS.md) tells you what belongs in
each view, and [LANGUAGE.md](LANGUAGE.md) what to write.

## Install

**In VS Code,** install
[Ortho for SysML v2](https://marketplace.visualstudio.com/items?itemName=ola-coding.ortho).
**In Cursor or VSCodium,** install it from
[Open VSX](https://open-vsx.org/extension/ola-coding/ortho). The extension contains
ortho.

**For the command line,** download ortho from the
[latest release](https://github.com/ola-coding/ortho/releases/latest). Put the
program in a folder on your `PATH`.

| System               | File                                      |
| -------------------- | ----------------------------------------- |
| Windows              | `ortho-x86_64-pc-windows-msvc.zip`        |
| macOS, Apple silicon | `ortho-aarch64-apple-darwin.tar.gz`       |
| macOS, Intel         | `ortho-x86_64-apple-darwin.tar.gz`        |
| Linux, x86-64        | `ortho-x86_64-unknown-linux-musl.tar.gz`  |
| Linux, ARM           | `ortho-aarch64-unknown-linux-musl.tar.gz` |

On macOS, run `xattr -d com.apple.quarantine ortho` before you start a program that
you downloaded with a browser. If you have [Rust](https://rustup.rs), you can run
`cargo install ortho` instead.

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

Draw it, and open `diagrams/logical-view-coffee-machine.svg` in a browser:

```sh
ortho render logical.sysml -o diagrams
```

To make a model with an AI agent, run `ortho init` in your project. Then tell the
agent: *help me start a model*.

## Commands

```text
ortho render <models...> -o <folder> [--theme light|dark-glass] [--watch]
ortho check <models...> [--format text|json|github]
ortho site <models...> -o <folder> [--source <url>] [--theme light|dark-glass]
ortho init [--example coffee-machine|survey-drone|web-shop]
ortho import <file> -o <folder>
ortho lsp
```

`<models>` are `.sysml` files and folders. ortho reads them as one model. For all
options, run `ortho <command> --help`.

- **`render`** writes each view as an SVG file, and a table of requirements as a
  Markdown file. The name of the file comes from the view: `view 'Logical view'`
  gives `logical-view.svg`, and `view <logical> 'Logical view'` gives `logical.svg`.
  With `--watch`, it writes them again when you save.
- **`check`** writes no files. It shows each problem with its file, line and
  [code](LANGUAGE.md#problem-codes). The exit code is 0 for no errors or warnings, 1
  for errors or warnings, and 2 if it cannot read the files.
- **`site`** writes the model as one web page, `index.html`. With `--source`, a click
  on a box opens `<url>/<file>#L<line>`. A link can open one view:
  `index.html#logical-view.svg`.
- **`init`** writes instructions for Claude Code, GitHub Copilot and other agents.
  With `--example`, it also copies an example.
- **`import`** reads requirements from ReqIF (DOORS, Polarion and other tools), Excel
  or CSV, and writes them as SysML v2. Do this one time. Then the model is the
  source. It does not write over files, and it tells you what it did not import.
- **`lsp`** is a language server with a live preview, for Zed, Neovim, Helix, Emacs
  and other editors.

The exit code of the other commands is 0 if they are successful, and 1 if not.

## In CI

Commit the model and its diagrams. A pull request then shows each changed view. This
workflow checks the model and its diagrams, and publishes the model as a website:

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

- Run ortho from the root of the repository. Then `--format github` can show each
  problem on its line.
- In the settings of the repository, set Pages → Source to *GitHub Actions*. This is
  the same on github.com and on GHE.com, where the site is private.
- If you cannot use Pages, upload `site` with `actions/upload-artifact`.
- A new release can change a diagram. To prevent this, use one version:
  `releases/download/v1.2.1/`.

## Examples

| Model | Website | What it shows |
|---|---|---|
| [Coffee machine](examples/coffee-machine/) | [open](https://ola-coding.github.io/ortho/coffee-machine/) | a product with four subsystems. Start here. |
| [Survey drone](examples/survey-drone/) | [open](https://ola-coding.github.io/ortho/survey-drone/) | a large product, from the flight controller to the cloud |
| [Web shop](examples/web-shop/) | [open](https://ola-coding.github.io/ortho/web-shop/) | software on AWS, with four of the six views |

The [pitch deck](https://ola-coding.github.io/ortho/) shows the views beside the
model text.

## Limits

- ortho draws six views, not all SysML v2 diagrams. It loads the other elements, but
  [does not draw them](LANGUAGE.md#parsed-not-drawn).
- ortho calculates values and constraints that contain numbers, units and attributes.
  It does not do calculations with functions, or simulations.

## More

- [STABILITY.md](STABILITY.md): what stays the same in new releases
- [SECURITY.md](SECURITY.md): how to report a vulnerability
- [DEVELOPMENT.md](DEVELOPMENT.md): how ortho works, and what comes next
- [Issues](https://github.com/ola-coding/ortho/issues): questions and problems

## License

MIT, see [LICENSE](LICENSE).
