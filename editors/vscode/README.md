# Ortho for SysML v2

**See the architecture while you write the model.** Ortho draws six
architectural views of a SysML v2 model, in SysML v2's own graphical
notation: use case, logical, implementation, physical, deployment and
process, and writes its requirements as a specification. It shows them beside
the text and draws them again as you type.

![A tour of the coffee machine example in VS Code: switching views in the preview, drilling down, and clicking a box to jump to its line in the model](https://raw.githubusercontent.com/ola-coding/ortho/3632b1eb60209a74dbf8f350d8c95963f13ce298/editors/vscode/images/preview.gif)

It is made for models that AI agents write and people review. ortho's checks
land in the Problems panel, and an agent working in VS Code's terminal checks
its work with the same ortho as the preview.

## Getting started

1. Run **Ortho: Open Example** from the Command Palette (Ctrl+Shift+P, or
   Cmd+Shift+P on a Mac) and pick one: a coffee machine, a survey drone or a
   web shop on AWS. It is copied into a folder you choose and opens with the
   preview beside it.
2. Change the model. The diagrams follow as you type.
3. For a model of your own, open a `.sysml` file and click the preview button
   at the top right of the editor, or press Ctrl+K V (Cmd+K V on a Mac).

The extension carries ortho, built for your system, so there is nothing else
to install.

## Features

- **SysML v2 coloring:** keywords, the names that definitions and packages
  declare, comments, strings, quoted names, numbers and metadata such as
  `#Safety`. The keywords are exactly the ones ortho reads. Ctrl+/ comments a
  line.
- **The diagrams beside the model,** a tab for each kind of view. Click a box,
  a line, a port or a flow to open the line that declares it.
- **Zoom.** A diagram opens at Fit, the whole of it in the panel, a small one
  enlarged up to 150%. Pick a size in the header, or zoom around the pointer
  with Ctrl+mouse wheel or a pinch on the touchpad; click the background to
  switch between Fit and actual size.
- **Level by level.** A subsystem, a branch of functions or a layer of
  software that has a view of its own is drawn closed, marked with the name of
  its view and a chevron, `Drone ›`; layers that stack are drawn as a stack.
  Click the box and the same tab shows that level; the path above the
  diagram leads back up.
- **The requirements as a table,** in a tab of its own, as GitHub shows the
  Markdown ortho writes: a box for each requirement, with its formal part,
  who is responsible for it, and whether the model's own numbers meet it:
  *met, 1.9 L ≥ 1.5 L*. Click a requirement, or a part, to open its line.
- **Drawn as you type,** from what the editor holds, saved or not. While the
  model does not load, as when a line is half typed, the last views stay,
  faded.
- **Problems where you write.** A name that does not resolve, a syntax error,
  two views that disagree, such as a function nothing performs, a value with
  the wrong unit, or a requirement the numbers do not meet, is underlined and
  listed in the Problems panel as you type.
- **Go to definition.** F12, or Ctrl+click, on a name opens the line that
  declares it, in whichever file of the model it is.
- **Hover, references and rename.** Hover over a name for its declaration and
  documentation; Shift+F12 lists every place it is used; F2 renames it in
  every file, and refuses a name that would break the model.
- **An outline and completion.** The Outline view and the breadcrumbs show
  each file's packages, definitions and usages. Completion offers the keywords
  that may come next, the definitions after `:`, the features after `.` and
  the members after `::`.
- **SVG and Markdown for documents and slides.** *Save SVG…* saves the
  diagram shown, *Save Markdown…* the table of requirements, and *Save all…*
  every view into a folder, exactly as `ortho render` writes them there.
- **AI instructions.** *Ortho: Add AI Instructions* asks which folder they go
  in, the open folder first, then the model's, and writes a skill for Claude
  Code, instructions for GitHub Copilot and, unless the folder has an agent
  file already, an `AGENTS.md` for other agents. They carry the SysML v2
  ortho reads, and tell the agent to check its work with ortho after every
  change and fix what it reports. It asks before replacing a file.

## Your model

A model is every `.sysml` file in the folder of the file you preview, read
together. It draws only the views it declares, with SysML v2's standard view
definitions: [LANGUAGE.md](https://github.com/ola-coding/ortho/blob/main/LANGUAGE.md)
says what to write for each, and
[VIEWS.md](https://github.com/ola-coding/ortho/blob/main/VIEWS.md) what each
shows.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `ortho.path` | empty | The ortho to run, as a command or a path. Empty runs the one the extension carries. |
| `ortho.theme` | `light` | `light` for documents, or `dark-glass`, a transparent version for dark slides. |

VS Code's terminals get the same ortho first on their PATH, so `ortho render`
there draws what the preview does, and `ortho import list.xlsx -o model` brings
in requirements from Excel, CSV, DOORS or Polarion. In a folder you have not trusted, its own
`ortho.path` is ignored, so a cloned repository cannot choose what the
extension runs.

## Privacy

The extension collects no telemetry and makes no network calls, and neither
does ortho. The views, and the copy of the model they are drawn from, stay in
VS Code's storage until you save them.

## More

ortho is also a command-line program, for rendering the diagrams in CI so they
never drift from the model: see
[ortho on GitHub](https://github.com/ola-coding/ortho), where
[issues](https://github.com/ola-coding/ortho/issues) are welcome.
