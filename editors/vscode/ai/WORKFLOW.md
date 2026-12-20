<!-- Copied from ortho's ai/WORKFLOW.md by `cargo xtask vscode-grammar`. -->

The `.sysml` files in a folder are one SysML v2 model. ortho reads them together and draws, as SVG, every view the model declares, and writes a table of requirements as Markdown. Three files say what to write:

- [LANGUAGE.md](LANGUAGE.md): what ortho reads, view by view, and what each view draws from it. Read it before you change a model, and write only what it describes.
- [VIEWS.md](VIEWS.md): what each view is for, how a big model is split into levels and layers, and how to word a requirement.
- [MISTAKES.md](MISTAKES.md): mistakes agents make, each with what ortho prints and the right shape.

## Build a model in order

A model answers its questions in this order, one view each:

1. **Use case view:** what people ask the system for, and who asks.
2. **Requirements:** what the system shall do, and how well, listed by a `GridView`, each with an ID that says where it sits, `<'REQ-1.2'>` inside `<'REQ-1'>`, a title in plain words, `'Heat-up time'`, and one statement in one of the EARS patterns VIEWS.md shows, always with *shall*: *The machine shall …*, *When …*, *While …*, *Where …* or *If … then …*. Like a use case, a requirement names no part or program.
3. **Logical view:** what the system does, as trees of functions, each refining the use case it details. A function names what is done, never what does it. Where what the system does depends on its state, a `state def` beside the trees says which function runs in each state, and what signal moves it on.
4. **Implementation view** and **physical view:** the software modules and the hardware parts, each naming the functions it realizes with `perform` and the requirements it meets with `satisfy`.
5. **Deployment view:** which computer runs which software.
6. **Process view:** one scenario at a time, who sends what to whom.

Every view is optional, so start where the user's question is. Once two views exist, though, they have to agree, and ortho warns where they do not:

- every function at the bottom of a tree is performed by a module or a part;
- every use case of the use case view is refined by a function tree, or a branch of one; an included use case needs its own refinement;
- every program is allocated to a computer;
- every requirement in a table is satisfied by a module or a part, itself or through a requirement it is nested in;
- once the model has a verification case, every requirement in a table is verified by one, each nested requirement by its own `verify`.

Three complete models to follow are in https://github.com/ola-coding/ortho/tree/main/examples, each with its requirements in `requirements.sysml` and the cases that verify them in `verification.sysml`: a coffee machine and a survey drone, products with all six views, and a web shop on AWS, software only. All three split their large views into levels, and their software into a stack of layers.

## Structure a big model in levels and layers

Decide the breakdown before you write: the system into subsystems and parts, the function tree into branches, the software into layers and the packages in them. Then give a level a view of its own only where the view above cannot show it on its page; VIEWS.md, *Levels and layers*, says what each view then draws.

- **Hardware:** one part def per subsystem, nested in the product's, and one usage of the product, `part system : SurveySystem;`, which the product's physical view exposes. A subsystem's view exposes it by its path, `expose system::drone;`, never through a second usage of its own.
- **Software:** one package per layer at the top of the model, no package around them, each importing only from the layers below it; a lower layer that has to tell an upper one something offers an API or publishes an event. Keep the APIs in a package of their own. The view of all layers exposes each; a layer gets a view of its own only where its modules have more to show than their names, such as ports and functions. Parts of a large layer are packages inside it, each with a view a level further down.
- **Functions:** one tree; a branch gets a view of its own only when the tree does not fit.
- **Use cases, scenarios and deployments** are split side by side, a view for each actor, scenario or group of hosts, each exposing a package or scenario of its own.
- **Names:** call each view `'<Kind> view — <Name>'`, such as `'Physical view — Drone'`, so that the closed box in the view above reads `Drone`.

## Check your work with ortho

After every change, check the model's folder:

```sh
ortho check <model folder>
```

It writes nothing. It prints one line for each problem, then how many there are, and exits 0 only when there is no error or warning; add `--format json` to get them as JSON instead. Each problem ends with its code in brackets, such as `[unrefined-use-case]`, which stays the same from release to release; in the JSON, a problem that breaks a rule of the SysML v2 standard also names the rule as the standard does, under `rule`. To see the diagrams, render them into a temporary folder, `ortho render <model folder> -o <a temporary folder>`; write them into the model's own folder only when asked to update them.

- **Errors**, each starting `Error:`, are what SysML v2 forbids, or a name that resolves to nothing. ortho draws nothing until they are fixed, so the warnings of drawing wait for them too.
- **Warnings**, each starting `Warning:`, are views of the model that disagree, or a requirement without an ID. The model draws, but it is not finished.
- **A view too big for its page** is a note, `Note: <file> line <n>: '<view>' is too wide for landscape A4`, or too tall, at the line that declares the view, since no line of the model is wrong. It passes the check, but a reader cannot read the view. Split the view into levels as above, or side by side. Never merge, shorten, rename or delete model elements to make it fit: the model is the truth, and a view is a window onto part of it.
- **`Note: … ortho does not draw`** names a view ortho does not draw, and why. It passes the check: the view is valid SysML v2.

Each problem names its file and line. Fix every error and every warning before you finish, and split every view too big for its page. If you leave one, say which one and why.

## Fix the cause, not the line

Never delete or comment out the line a problem points at to make it go away. A `perform`, a `satisfy`, a `#refinement dependency` or an `allocate` that no longer resolves means a name changed: find the new name, which the error suggests in a chain such as `beverage.prepareCoffee.storeBeans`, and update the reference. When you rename an element, update every reference to it in every file of the folder, then check again.

## Say what you know and what you assumed

- **Invent no figures.** Leave out a value the user did not give, or give an assumed one and say so in the element's `doc`, `doc /* Mass assumed: no figure given. */`. Mark a requirement's assumed figure `@StatusInfo { status = StatusKind::tbr; }`. Tell the user which values you assumed.
- **Claim only checks you ran.** Say the model has no errors or warnings only after `ortho check` has said so.
- **Say what ortho does not draw.** Write what no view draws, such as states or calculations, as LANGUAGE.md's *Parsed, not drawn* describes, and tell the user that no diagram shows it. Never bend it into the shape of a view that draws.

## Reviewing a model

When asked to review a model rather than change it:

1. Check it with `ortho check`, and report every error and warning with its file and line.
2. Look for what ortho cannot see: each mistake in MISTAKES.md for which ortho prints nothing; use cases that say how rather than what; requirements that say two things at once or have no figure to check; elements a reader needs explained that have no `doc`; views each about more than one concern or level; layers that import from a layer above.
3. Report what you found, each with its file and line and the fix you suggest. Change the model only when asked.
