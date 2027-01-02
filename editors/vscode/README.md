# Ortho for SysML v2

**See the architecture while you write the model.** Ortho draws six views of a
SysML v2 model in the graphical notation of SysML v2: use case, logical,
implementation, physical, deployment and process. It also shows the requirements as
a table. The views change while you type.

![A tour of the coffee machine example in VS Code: switching views in the preview, drilling down, and clicking a box to jump to its line in the model](https://raw.githubusercontent.com/ola-coding/ortho/3632b1eb60209a74dbf8f350d8c95963f13ce298/editors/vscode/images/preview.gif)

AI agents can write the model, and people can review it. Ortho shows all problems
in the Problems panel.

## Start

1. Open the Command Palette (Ctrl+Shift+P, or Cmd+Shift+P on a Mac).
2. Run **Ortho: Open Example**, and choose a coffee machine, a survey drone or a web
   shop.
3. Change the model. The diagrams change while you type.

To see your own model, open a `.sysml` file and press Ctrl+K V (Cmd+K V on a Mac).
The extension contains ortho. You do not have to install other programs.

## The preview

- **Go to the text:** click a box, a line, a port, a flow or a requirement to open
  its line.
- **Go to a level:** click a box with a mark, such as `Drone ›`, to open the view
  below it. Use the path above the diagram to go back.
- **Zoom:** choose a size in the header, or use Ctrl+mouse wheel or a pinch. Click the
  background to change between Fit and actual size.
- **Requirements:** the table shows who is responsible for each requirement, and if the
  values in the model meet it: *met, 1.9 L ≥ 1.5 L*.
- **Save:** *Save SVG…*, *Save Markdown…* and *Save all…* write the same files as
  `ortho render`.

If the model has an error, the last correct views stay, but are faded.

## The editor

- Colors for the SysML v2 text
- Problems while you type, such as an unknown name, a wrong unit, or a function that
  no part performs
- Go to Definition (F12), Find References (Shift+F12), Rename (F2) and hover
- Completion and an outline

## AI instructions

Run **Ortho: Add AI Instructions** to add instructions to your project for Claude
Code, GitHub Copilot and other agents. They teach the agent to write SysML v2 and to
check its work with ortho. Then tell the agent: *help me start a model*.

## Your model

All `.sysml` files in one folder are one model. Ortho draws the views that the model
declares. [LANGUAGE.md](https://github.com/ola-coding/ortho/blob/main/LANGUAGE.md)
tells you what to write, and
[VIEWS.md](https://github.com/ola-coding/ortho/blob/main/VIEWS.md) what belongs in
each view.

`ortho` is also a command in the terminals of VS Code. For example, `ortho import
list.xlsx -o model` imports requirements from Excel, CSV, DOORS or Polarion.

## Settings

| Setting | Default | What it does |
| --- | --- | --- |
| `ortho.path` | empty | The ortho to run, as a command or a path. If it is empty, the extension uses its own. VS Code ignores the value of a folder that you do not trust. |
| `ortho.theme` | `light` | `light` for documents, or `dark-glass` for dark slides. |

## Privacy

The extension and ortho do not collect data, and do not use the network. The views
stay in the storage of VS Code until you save them.

## More

See [ortho on GitHub](https://github.com/ola-coding/ortho) for the command line, CI
and [issues](https://github.com/ola-coding/ortho/issues).
