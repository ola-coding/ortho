<!-- Copied from ortho's ai/WORKFLOW.md by `cargo xtask vscode-grammar`. -->

The `.sysml` files in a folder are one SysML v2 model. ortho reads them together and draws, as SVG, every view the model declares, and writes a table of requirements as Markdown. Three files say what to write:

- [LANGUAGE.md](LANGUAGE.md): what ortho reads, view by view, what each view draws from it, and where two views have to agree. Read it before you change a model, and write only what it describes.
- [VIEWS.md](VIEWS.md): what each view is for, how a big model is split into levels and layers, and how to word a requirement.
- [MISTAKES.md](MISTAKES.md): mistakes agents make, each with what ortho prints and the right shape.

## Build a model in order

A model answers its questions in this order, one view each:

1. **Use case view:** what people ask the system for, and who asks.
2. **Requirements:** what the system shall do, and how well, listed by a `GridView`, each with an ID that says where it sits, `<'REQ-1.2'>` inside `<'REQ-1'>`, a title in plain words, `'Heat-up time'`, and one statement in an EARS pattern, always with *shall*: *The machine shall …*, *When …*, *While …*, *Where …* or *If … then …*. Like a use case, a requirement names no part or program. Requirements kept in DOORS, Polarion, another tool or a spreadsheet come in once, `ortho import export.reqifz -o model` or `ortho import list.xlsx -o model`, and are edited here from then on.
3. **Logical view:** what the system does, as trees of functions, each refining the use case it details, and the states it runs them in. A function names what is done, never what does it.
4. **Implementation view** and **physical view:** the software modules and the hardware parts, each naming the functions it realizes with `perform`. The system's part def, which holds them, names each of its requirements with `satisfy`, and with `allocate` the part or module responsible; a part satisfies only a requirement derived for it. Where the requirement has a constraint and the design a figure, bind it there, `satisfy 'Water capacity' { attribute :>> capacity = water.tank.capacity; }`, and `ortho check` compares them. Use a figure the design has, never one made up to pass; if it is not met, say so rather than change the requirement.
5. **Deployment view:** which computer runs which software, and beside it the requirements allocated to software.
6. **Process view:** one scenario at a time, who sends what to whom.

Every view is optional, so start where the user's question is. Once two views exist, though, they have to agree, and ortho warns where they do not. Three complete models to follow are in https://github.com/ola-coding/ortho/tree/main/examples: a coffee machine and a survey drone, products with all six views, and a web shop on AWS, software only, each with its requirements in `requirements.sysml` and the cases that verify them in `verification.sysml`.

## Structure a big model in levels and layers

Decide the breakdown before you write: the system into subsystems and parts, the function tree into branches, the software into layers and the packages in them. Then give a level a view of its own only where the view above cannot show it on its page.

- **Hardware:** one part def per subsystem, nested in the product's, and one usage of the product, `part system : SurveySystem;`, which the product's physical view exposes; a subsystem's view exposes it by its path, `expose system::drone;`.
- **Software:** one package per layer at the top of the model, each importing only from the layers below it; a lower layer that has to tell an upper one something offers an API or publishes an event.
- **Functions:** one tree; a branch gets a view of its own only when the tree does not fit.
- **Use cases, scenarios and deployments** are split side by side, a view for each actor, scenario or group of hosts.

## Check your work with ortho

After every change, check the model's folder:

```sh
ortho check <model folder>
```

It writes nothing, prints each problem with its file, line and code, such as `[unrefined-use-case]`, and exits 0 only when there is no error or warning; `--format json` gives the problems as JSON. To see the diagrams, run `ortho render <model folder> -o <a temporary folder>`; render into the model's own folder only when asked to update its diagrams.

- **Errors** are what SysML v2 forbids, or a name that resolves to nothing. ortho draws nothing until they are fixed.
- **Warnings** are views that disagree, a requirement without an ID or that nothing satisfies, a value with the wrong unit or none, or a requirement the model's numbers do not meet. The model draws, but it is not finished.
- **Notes** pass the check. A view *too wide for landscape A4*, or too tall, cannot be read: split it into levels as above, or side by side. Never merge, shorten, rename or delete model elements to make it fit: the model is the truth, and a view is a window onto part of it. A view *ortho does not draw* is valid SysML v2.

Fix every error and every warning before you finish, and split every view too big for its page. If you leave one, say which one and why. One to leave is `requirement-not-met`, unless a figure was mistyped: it is a finding, not a slip. Report the requirement and both figures, and let people decide whether the design or the requirement changes.

## Fix the cause, not the line

Never delete or comment out the line a problem points at to make it go away. A `perform`, a `satisfy`, a `#refinement dependency` or an `allocate` that no longer resolves means a name changed: find the new name, which the error suggests in a chain such as `beverage.prepareCoffee.storeBeans`, and update the reference. When you rename an element, update every reference to it in every file of the folder, then check again.

## Say what you know and what you assumed

- **Invent no figures.** Leave out a value the user did not give, or give an assumed one and say so in the element's `doc`, `doc /* Mass assumed: no figure given. */`. Mark a requirement's assumed figure `@StatusInfo { status = StatusKind::tbr; }`. Tell the user which values you assumed.
- **Claim only checks you ran.** Say the model has no errors or warnings only after `ortho check` has said so.
- **Say what ortho does not draw.** Write what no view draws, such as calculations or constraints, as LANGUAGE.md's *Parsed, not drawn* describes, and tell the user that no diagram shows it. Never bend it into the shape of a view that draws.

## Reviewing a model

When asked to review a model rather than change it:

1. Check it with `ortho check`, and report every error and warning with its file and line.
2. Look for what ortho cannot see: each mistake in MISTAKES.md for which ortho prints nothing; use cases that say how rather than what; requirements that say two things at once or have no figure to check; elements a reader needs explained that have no `doc`; views each about more than one concern or level; layers that import from a layer above.
3. Report what you found, each with its file and line and the fix you suggest. Change the model only when asked.
