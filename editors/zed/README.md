# Ortho for SysML v2, in Zed

**See the architecture while you write the model.** Ortho draws six views of a
SysML v2 model in the graphical notation of SysML v2: use case, logical,
implementation, physical, deployment and process. It also shows the requirements as
a table. This extension shows the problems in Zed and the views in your browser.

## The preview

Open a `.sysml` file, and its views open in your browser. They change while you type.

- **Go to the text:** click a box, a line, a port, a flow or a requirement, and Zed
  opens its line.
- **Go to the view:** on the declaration of a view, run the code action *Show in the
  preview* (Ctrl-., or Cmd-. on a Mac).
- **Go to a level:** click a box with a mark, such as `Drone ›`, to open the view
  below it. Use the path above the diagram to go back.
- **Requirements:** the table shows who is responsible for each requirement, and if the
  values in the model meet it.
- **Save:** *Save all* writes the views to the folder `diagrams/` beside the model.
  *Save SVG* and *Save Markdown* download one view.

If the model has an error, the last correct views stay, but are faded.

## The editor

- Colors for the SysML v2 text, from
  [tree-sitter-sysml](https://gitlab.com/nomograph/tree-sitter-sysml) by Nomograph
  (MIT)
- Problems while you type, in all files of the model
- Go to definition, find references, rename and hover
- Completion and an outline

## Start a project

In the terminal of Zed:

```sh
ortho init                           # AI instructions for this folder
ortho init --example coffee-machine  # also an example: or survey-drone, or web-shop
ortho import list.xlsx -o model      # requirements from Excel, CSV, DOORS or Polarion
```

Then tell your AI agent: *help me start a model*.

All `.sysml` files in one folder are one model. Ortho draws the views that the model
declares. [LANGUAGE.md](https://github.com/ola-coding/ortho/blob/main/LANGUAGE.md)
tells you what to write.

## Settings

The extension uses the `ortho` on your PATH. If there is none, it downloads the latest
release from GitHub. Under `lsp.ortho` in the settings of Zed:

- `binary.path`: a different ortho
- `initialization_options.preview`: `false` if the preview must not open automatically
- `initialization_options.diagrams`: the folder for *Save all*. The default is
  `"diagrams"`.
- `initialization_options.theme`: `"light"` (default), or `"dark-glass"` for dark
  slides

```json
{
  "lsp": {
    "ortho": {
      "binary": { "path": "/path/to/ortho" },
      "initialization_options": { "preview": false, "diagrams": "out" }
    }
  }
}
```
