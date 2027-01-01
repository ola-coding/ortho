# Changelog

The extension has the version of the ortho it carries.

## 1.2.1 (2027-01-01)

- **New errors as you type:** a name that names nothing is reported wherever it
  is written, such as a library name whose package is not imported, and the
  error says what to import. A model that had no problems may show some, and is
  not drawn until they are fixed.
- **Valid SysML v2 that was refused** is read, such as a flow that carries a
  feature, `flow of hot : Water :> drinks from a.water to b.water;`.
- **Go to Definition, Find References and Rename** also reach the names in
  values and expressions.
- **Large models** are checked several times faster.
- minimatch, which the extension carries, is updated past its known
  vulnerabilities.

It carries ortho 1.2.1. Run *Ortho: Add AI Instructions* again, so that agents
know the new rules.

## 1.2.0 (2026-12-28)

- **One click goes down a level** in the preview, where it took a
  double-click. A box with no level below still opens its line.
- **The table of requirements** says who is responsible for each requirement,
  once one is allocated, and whether the model's own numbers meet it: *met,
  1.9 L ≥ 1.5 L*. Each section has a traceability table of its own.
- **New problems as you type:** a value with the wrong unit or none, a
  requirement the numbers do not meet, and a part that satisfies a requirement
  of the whole system. A model that had no problems may show some.
- **Requirements from other tools:** `ortho import list.xlsx -o model` in the
  terminal reads Excel, CSV, and what DOORS and Polarion export as ReqIF.

It carries ortho 1.2.0. Run *Ortho: Add AI Instructions* again, so that agents
know the new rules.

## 1.1.0 (2026-12-25)

The preview is unchanged. The AI instructions the extension writes now list
the problem codes `ortho check` gives, each warning linked to its rule.

It carries ortho 1.1.0, which adds `ortho site`: the model as one web page
to click through as in the preview, for readers who never open an editor.

## 1.0.0 (2026-12-20)

- **Zoom in the preview** (#71): a diagram opens at Fit, the whole of it in
  the panel, a small one enlarged up to 150%, where it was never drawn
  larger than its actual size. A picker in the header offers Fit or a size
  from 50% to 400%, and Ctrl+mouse wheel, or a pinch on a touchpad, zooms
  around the pointer. A click on the background still switches between Fit
  and actual size, and each view keeps its zoom while the model is edited.
  The header stays in view however far a zoomed diagram is scrolled.
- **A quieter header:** the line naming the model, its number of views and
  the time of the last render is gone, leaving the header room to stay on
  one row. The panel's title names the model, and a model that does not load
  fades its views and shows why. The zoom picker and the save buttons take
  the line's place at the right.

It carries ortho 1.0.0, the first release that promises what stays stable
([STABILITY.md](https://github.com/ola-coding/ortho/blob/main/STABILITY.md)),
with `ortho check`, a pass or fail for CI and agents.

## 0.9.0 (2026-12-07)

- **Go to definition:** F12, or Ctrl+click, on a name opens the line that
  declares it, in whichever file of the model it is. The extension runs
  `ortho lsp` for it beside the preview, and needs VS Code 1.91.
- **Hover** over a name to see its declaration, its qualified name and its
  documentation.
- **Find all references** (Shift+F12) to a name, across the model's files,
  each segment of a chain such as `beverage.prepareCoffee.grindBeans`
  included.
- **Rename** (F2) a name where it is declared and everywhere it is used. A
  name that would leave the model with more errors, such as one already
  taken, is refused, with why.
- **An outline** of each file in the Outline view, the breadcrumbs and Go to
  Symbol (Ctrl+Shift+O).
- **Completion** of the keywords that may come next, the definitions after
  `:`, the features after `.`, the members after `::`, and the elements a
  `perform`, `satisfy`, `connect` or the like may name. A name from a package
  not imported is written with its qualified name.
- **Add AI Instructions asks where they go,** naming each folder: the open
  folder first, where every agent working in the window reads them, then the
  folder of the model you are working on, or any other. It had written into
  the open folder without asking.
- **One typo, one problem:** a part whose type is misspelled is reported
  once, at the type, not again at every port a connection or a flow reaches
  through it.

It carries ortho 0.9.0. Its `ortho lsp` now answers go to definition, hover,
references, rename, the outline and completion for any editor that runs it,
not only VS Code. The extension's page shows a short clip of it at work in
place of a screenshot.

## 0.8.0 (2026-12-06)

- **Click a line, a port or a flow** to open the line that declares it, as a
  box does: the `connect` or `flow` that draws a line, the `include`,
  `import`, refinement or message an arrow stands for, and a port's `port`,
  the inner one's on a closed part's border. A thin line is easy to hit, and
  shows faintly under the mouse.
- **A chevron marks a level below,** after the name of its view,
  `Electronics ›`: under a box's name, clear of the ports on its border, or in
  a package's bottom-right corner. It replaces the two linked boxes.
- **The formal part of a requirement,** in a second table under its box: the
  `requirement def` it is defined by, linked, its subject, its attributes
  with their units, and its assume and require constraints, what a def
  declares shown beside what the requirement adds.
- **State machines** on the logical tab, beside the function trees: a
  `StateTransitionView` draws a `state def` as SysML v2 draws states, the
  function each state runs listed under *state actions*, each transition
  labelled `trigger[guard]`, and a bullseye where a state is done. A state
  holding states can have a view of its own, a level below, and the part that
  runs the machine lists it under *exhibit states*. The coffee machine example
  has its states.
- **Back up from a level below** in a tab with several views at its top: the
  top of the path is a button there, as in any other tab.

It carries ortho 0.8.0, which since 0.7.0 also does all this in the SVGs it
writes, so the browser preview of `ortho lsp` opens lines and ports and
shows chevrons, formal parts and state machines too. CI now checks every
example and test model with OMG's pilot implementation as well.

## 0.7.0 (2026-11-29)

- **Level by level:** a subsystem, a branch of functions or a layer of
  software with a view of its own is drawn closed in the view above, with a
  small mark of two linked boxes and the name of its view. Double-click it and
  the same tab shows that level, with a path back up; each kind of view has
  one tab, however many levels the model has.
- **Stacks of layers:** software in layers, each importing from those below,
  is drawn as a stack of equally wide bands, an import past a layer running
  down beside it.
- **Landscape A4:** the physical view is set out left to right where that
  prints larger, and the arrows between layers are short. A view too big for
  its page says how to split it.
- **The examples in levels:** the survey drone is now an autonomous mapping
  drone, the coffee machine has four subsystems and an operating system for
  its touch panel, and the web shop's software is a stack of applications,
  platform and infrastructure, with two scenarios.
- **AI instructions** say how to split a model into levels and layers, with
  three more mistakes to avoid.

It carries ortho 0.7.0, which since 0.6.0 also draws the levels in the SVGs
it writes: a closed box links to the file of its level below, and each SVG
names its kind of view, so the browser preview of `ortho lsp` has the same
tabs and levels. `ortho render` says how to split a view too big for its
page, and `ortho init` writes the instructions on levels and layers.

## 0.6.0 (2026-11-27)

- **Status:** each requirement's box ends in a Status column, from
  `@StatusInfo`, a dash where none is set, and the requirements still TBD, TBR
  or TBC are listed at the top of the table.
- **Verified by:** once the model has a verification case, the traceability
  table names each case that verifies a requirement, linked, with its
  `@VerificationMethod`. Each example now has a `verification.sysml`.
- **Derived from:** once the model has a `#derivation connection`, the
  traceability table names what each requirement is derived from. A table
  whose requirements are declared in more than one package gives each package
  a section, introduced by its doc. The coffee machine now has three part
  requirements, derived from its system requirements.
- **AI instructions** say how to write status, verification and derivation.

It carries ortho 0.6.0, which since 0.5.0 also checks them: `verify r;` names
`r`, with *did you mean*, and a requirement no case verifies is warned of once
the model has a case. The ends of a derivation must name requirements, with
*did you mean*, and a derivation has one original, one or more derived, and
the original is not derived in it. A model opened through a link, such as
macOS's `/var`, is named from the working folder in the links it writes.

## 0.5.0 (2026-11-22)

- **Requirements:** a `GridView` of requirements is written as a
  specification in Markdown, `requirements-<model>.md`, and the preview shows
  it in a tab of its own, after the diagrams, as GitHub shows it. Click a
  requirement, or a part that satisfies it, to open its line. *Save
  Markdown…* saves it, and *Save all…* saves it with the diagrams, its links
  pointing at the model from where it is saved. The three examples now have
  requirements.
- **Drawn as you type:** the preview and the Problems panel follow the model as
  it is typed, without saving. While it does not load, the last views stay,
  faded.
- **Flows on the physical view:** what passes between ports, such as water or
  power, drawn as an arrowhead on the connection's line with the name of what
  flows beside it, or as a line of its own where no connection joins the
  ports. The coffee machine and the survey drone now show their flows.
- **Save View… and Save All Views…** replace *Save Diagram as SVG…* and *Save
  All Diagrams as SVG…*, since a view may be a table.
- **Fixed:** a render that fails shows why in the preview, rather than
  *Rendering…* that never ends.

It carries ortho 0.5.0, which since 0.4.1 also checks requirements: it warns
of one nothing satisfies, one without an ID and two with the same ID, and a
`satisfy` that names no requirement is an error, with *did you mean*.

## 0.4.1 (2026-11-19)

It carries ortho 0.4.1, which reads two more forms of SysML v2 that 0.4.0
refused ([#38](https://github.com/ola-coding/ortho/issues/38)): metadata in a
dependency's body, and a body as a guard, `if { ... }.result`.

## 0.4.0 (2026-11-14)

- **Add AI Instructions** also writes an `AGENTS.md`, for Zed, Codex, Cursor
  and other agents, unless the workspace has an agent file already. The skill
  now carries what each view is for, the order to build a model in, the
  mistakes agents make with what ortho prints for each, how to split a view
  too big for its page, and how to review a model.
- **Open Example** offers a third model, a web shop on AWS: software only,
  with four views. The logical views of all three draw the function trees
  alone, with the refinements to the use cases kept in the model.

It carries ortho 0.4.0, which since 0.3.0:

- warns of a use case no function refines once the model has both a use
  case view and a logical view, whether or not a logical view draws the use
  case, and counts a refinement from a branch for its whole tree;
- tells actors of one type apart by their names: `user : User` and
  `serviceGuy : User` are two actors;
- runs as a language server, `ortho lsp`, for Zed and other editors, with a
  live preview of the diagrams in the browser;
- writes the AI instructions, and an example with `--example`, by
  `ortho init`.

## 0.3.0 (2026-11-08)

The first release on the VS Code Marketplace and Open VSX.

- **A live preview** beside a `.sysml` file, with a tab for each view the
  model declares, drawn again on every save. Click a box to open the line
  that declares it.
- **Save the diagrams as SVG:** the view shown, or every view into a folder.
- **ortho's problems in the Problems panel,** underlined in the file.
- **SysML v2 colouring,** from the keywords ortho reads.
- **Add AI Instructions:** a Claude Code skill and GitHub Copilot instructions
  that teach an agent the SysML v2 ortho reads and to check its work with it.
- **Open Example:** the coffee machine or the survey drone, copied into a
  folder you pick.
- **ortho inside,** built for your system, also on the PATH of VS Code's
  terminals. In a folder you do not trust, the folder cannot choose another.

It carries ortho 0.3.0, which since 0.2.0:

- warns where two views of a model disagree: a function nothing performs, a
  use case no function tree refines, software no deployment puts on a host;
- refuses a part or an actor typed by behaviour or data;
- suggests the name meant when a segment of a chain names nothing;
- marks each box with the file and line that declare it;
- writes the views in the order a model is read, from use case to process;
- renders again on every save with `ortho render --watch`.
