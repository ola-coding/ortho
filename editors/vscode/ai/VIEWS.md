<!-- Copied from ortho's VIEWS.md by `cargo xtask vscode-grammar`. -->

# The six views

ortho's views follow Kruchten's 4+1, with two changes. His Physical view is
split in two: **Physical** is the product itself — mechanics, electronics,
cabling and computers — and **Deployment** is which hardware runs which
software. And the **Logical** view holds the functions themselves, not the
structure that delivers them; that structure lives on Implementation and
Physical.

Start from what users need (Use case), sort it into functions (Logical),
realize them in software (Implementation) and hardware (Physical), place the
one on the other (Deployment), and show how the software talks at run time
(Process). Beside the use cases, the requirements say what the system shall
do, and how well; the software and hardware say which of them they satisfy.

```mermaid
flowchart TD
    UC["Use case view - How the system is used"]
    LOG["Logical view - What the system does"]
    IMP["Implementation view - Static structure of software"]
    PHY["Physical view - Structure of physical product"]
    DEP["Deployment view - Which hardware runs which software"]
    PROC["Process view - How software modules interact at runtime"]
    REQ["Requirements - What the system shall do, and how well"]

    UC --> LOG
    LOG --> IMP
    LOG --> PHY
    IMP --> PROC
    IMP --> DEP
    PHY --> DEP
    REQ --> IMP
    REQ --> PHY
```

Every arrow is optional. A view needs another only where its model names
something in it, so one can stand alone: an implementation view of a cloud
solution built from a vendor's services needs no use cases or functions.

[LANGUAGE.md](LANGUAGE.md) says what to write for each view;
[README.md](https://github.com/ola-coding/ortho/blob/main/README.md) how to render it.

Every view is drawn in SysML v2's graphical notation (§8.2.3). A definition
is a box with square corners and a usage one with rounded corners, each with
its keyword above its name: «part def», «part», «action». The frame's tab
names the view, and its bottom-right corner the file that declares it. The
notation leaves colour open, so ortho's carries no meaning: one flat tint marks
a box's name, and the keyword says what the box is.

A box that another view of the same kind shows one level down, as a physical
view exposing `system::drone` shows the drone, carries a small mark in its
bottom-right corner: two small rounded boxes joined by a line, as UML marks a
composite state whose insides are drawn elsewhere, and Enterprise Architect a
composite element. In the previews, double-click the box to open that level;
in the SVG on its own, the mark links to that view's diagram, beside this one.
The levels stay within one kind of view, each about one concern: hardware goes
up and down on the physical view, software on the implementation view. SysML
v2 defines no such mark; it is how ortho lets you move between levels.

## Use case view

How the system is used, and by whom — nothing about how it works.

Each use case is drawn as SysML v2 draws one (Part 1, Table 23): the use case,
a «use case» box, with its subject, a «subject» box, above it, its primary
actors, stick figures, to its left, its secondary ones to its right, and the
use cases it includes below it, each joined by a solid «include» arrow. The
subject and the actors are the use case's own, so each use case draws its own
copy of them, and no line crosses another. The groups stand in rows as wide as
landscape A4, in the order the model declares them.

## Logical view

What the system does, as a tree of functions, whatever ends up performing
them. Functions outlive their realizations: arming a mechanism has been a
hatch, a relay and firmware. Control functions — arming, interlocking,
sequencing — move between media; energy and material functions — containing
a volume, raising a temperature — do not.

Each function appears once, and names nothing that realizes it: the parts on
the Implementation and Physical views name their functions themselves. A
function nothing performs is a gap. Each tree details what a use case asks for,
and says so: it refines that use case. A use case nothing refines is a gap too,
which ortho finds from the model, so the view may draw the trees alone.

Drawn as a work-breakdown chart: one box per function, the root an «action
def» and the rest «action»s, each parent above its children on a single stem.
The stem leaves the parent at a filled diamond, since the parent owns them.
A use case the view exposes stands above its tree, with a dashed arrow up to
it. The lowest level of a branch is listed vertically, so a broad tree keeps a
page's proportions.

A branch that a logical view of its own draws, one level down, is drawn closed:
its box alone, the functions under it left to that view, which it names beside
the mark. A refinement from a function inside it starts at that box. A view that exposes `Tree::**` draws every level open.

## Implementation view

The static structure of the software: modules, and the dependencies between
their packages. Run-time behaviour belongs to Process, hardware to Physical.

Packages are tabbed rectangles, named in their tab, nested, holding their
modules. A dashed «import» arrow points at a package depended upon, «import»*
where `Pkg::*` imports its members. A module's heading says what it
specializes, such as the vendor's service it is built on:
`OrderTable :> DynamoDB`. Its box lists the functions it realizes (*perform
actions*) and its API (*ports*: what it offers, and, conjugated with `~`, what
it needs). No lines join modules: where they publish and subscribe rather than
call, a line would claim a coupling that does not exist. Packages stand in the
order the model declares them; those no import joins stand in rows, not in one
long row.

Where the packages at the top of the view stack, ordered by their imports, each
on a level of its own, each is drawn as a band: its modules and packages in a
row, every band equally wide, the bands in one column, shaped for a landscape
page. An import from one layer to the next runs straight down between them, and
one that skips a layer runs down beside the stack, on its right, or on its left
where it leads back up. A layer that a narrower implementation view draws, one
level down, such as a view of one layer beside the view of all of them, shows
its modules and packages by name alone, without their compartments, which the
view below draws, and the view that draws it is named beside the mark. A layer
with no view of its own draws its modules in full, so a layer whose modules
show nothing but their names needs no view below. Where the packages at the top
stand side by side instead, because nothing is imported between them or two
import from the same one, and inside a package the view draws open, a package
that a narrower view draws is closed: its modules listed by name in a
*members* compartment. Its imports are kept, whichever way it is drawn.

## Physical view

The product as topology: what connects, mounts and wires to what.
Dimensions and placement are out of scope, and a cable is a connection, not a
part.

Drawn as an interconnection view. Each part is a box headed `name : Type`,
nested in the part that contains it, so a type fitted twice is two boxes.
Ports are small squares on the border; connections are plain lines from port
to port, labelled as declared, `: Interface` where they have one. What flows
along a connection is a filled arrowhead on its line, pointing the way it goes,
beside the name of what flows, `Water` (§8.2.3.16); a flow between ports no
connection joins is a line of its own. A part lists the functions it realizes.
Attribute values are not drawn.

A part that a physical view of its own draws, one level down, is drawn closed:
it lists its parts in a *parts* compartment instead of drawing them (§7.11),
and a connection from outside to a port inside it ends on its border, at a
port named by the path inside it, `radio.rf`. Beside the mark it names the
view that draws it, without the words both views' names begin with, so a
reader on paper knows where to look: `Drone`, in `Physical view — Survey
Drone`. A view that exposes `system::**`, every level below (§7.26.2), draws
them all open.

## Deployment view

Which hardware runs which software — the only view whose subject is a
relation, between elements of Implementation and Physical.

Each computer is a «part» box listing what is allocated to it, such as
`allocated sw::recipeEngine`, in its *relationships* compartment, inside the
device it is fitted in. Nothing is drawn inside a computer: a box drawn inside
another is its member, and software is not a computer's.

The deployment view has no levels. A view exposes the allocations, not the
devices it draws, so nothing says that one is another's level below. A large
deployment is split into views side by side instead, such as one for what runs
in the air and one for the ground, each exposing a package of its allocations.

## Process view

How the software modules interact at run time, in one scenario.

Drawn as a sequence diagram: a lifeline per participant, a person or a
module, each headed by a «part» box. Messages are arrows from lifeline to
lifeline, in order from top to bottom, labelled as declared: `name of
Payload`.

## Requirements

What the system shall do, and how well, each requirement stated once. The use
cases say what people ask for; the requirements add what a reviewer can check:
within 60 s, at least 1.5 L, 99.9 % of every month.

Like a use case, a requirement is stated of the system as a black box and
names no part or program: the machine shall hold at least 1.5 L of water, not
the tank. The part or module that meets it says so, as it names its
functions, so the requirement outlives the design that first met it.

What a requirement is comes from SysML v2 (§7.21): its ID is its short name,
its statement the text of its `doc`, and the requirements nested in it are
its subrequirements, satisfied by whatever satisfies it. The ID says where the
requirement sits, as in OMG's own examples: REQ-1.2 is the second in REQ-1.
The name is its title, in plain words: *Heat-up time*.

Each statement takes one of the five patterns of EARS, the Easy Approach to
Requirements Syntax, so each says *shall*, and what it depends on comes first:

| Pattern | Template | For instance |
|---|---|---|
| Ubiquitous | The *system* shall *response*. | The machine shall hold at least 1.5 L of water. |
| Event-driven | When *trigger*, the *system* shall *response*. | When an order is placed, the shop shall reserve its stock. |
| State-driven | While *state*, the *system* shall *response*. | While the brew group is under pressure, the machine shall keep it shut. |
| Optional feature | Where *feature is included*, the *system* shall *response*. | Where the machine has a milk system, the machine shall froth milk drawn straight from the user's carton. |
| Unwanted behaviour | If *trigger*, then the *system* shall *response*. | If the radio link has been lost for 5 s, then the drone shall return to its launch point and land. |
| Complex, the others combined | While *state*, when *trigger*, the *system* shall *response*. | While the machine is in standby, when the user chooses an espresso, the machine shall deliver it within 60 s. |

*Should*, *may*, *will* and *must* have no place in a requirement. Each
states one requirement, positively, with a figure a test can check: at least
1.5 L, 9 bar plus or minus 1 bar. A rationale says why, where that is not
plain.

A figure no one has settled yet is still written, and marked: TBD, to be
determined, TBR, to be resolved, or TBC, to be confirmed. The mark, not the
rationale, says the figure is open, and the table lists every open one at its
top, so none is forgotten.

Not a diagram but a specification: a heading for each requirement, with its
ID, statement, rationale and status in a box of their own, so each can be cited
and checked alone. A nested requirement stands one heading level deeper. A
traceability table follows, giving each requirement what satisfies it, linked
to the line that declares it, or the requirement it is satisfied through, and
the verification cases that show it is met, each with its method: inspection,
analysis, demonstration or test.

A requirement on a lower level, a part's share of the machine's power, is
derived from the one above it, not nested in it, and kept in a package of its
own: the table gives each such package a section, and says what each
requirement is derived from.

## References

- Philippe Kruchten, "Architectural Blueprints — The 4+1 View Model of
  Software Architecture", *IEEE Software* 12 (6), pp. 42–50, November 1995.
- [OMG Systems Modeling Language (SysML)](https://www.omg.org/spec/SysML/) —
  the specification the grammar is written against.
- [SysML v2 Release](https://github.com/Systems-Modeling/SysML-v2-Release) —
  the language specification, textual notation and pilot implementation.
- Alistair Mavin, Philip Wilkinson, Adrian Harwood and Mark Novak, "Easy
  Approach to Requirements Syntax (EARS)", *17th IEEE International
  Requirements Engineering Conference*, pp. 317–322, 2009,
  [doi:10.1109/RE.2009.9](https://doi.org/10.1109/RE.2009.9) — how each
  requirement is worded.
