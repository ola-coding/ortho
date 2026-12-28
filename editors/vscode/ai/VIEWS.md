<!-- Copied from ortho's VIEWS.md by `cargo xtask vscode-grammar`. -->

# The six views

ortho's views follow Kruchten's 4+1, with two changes: his Physical view is
split into **Physical**, the product itself, and **Deployment**, which hardware
runs which software; and **Logical** holds the functions themselves, while the
structure that delivers them lives on Implementation and Physical.

Start from what users need (Use case), sort it into functions (Logical),
realize them in software (Implementation) and hardware (Physical), place the
one on the other (Deployment), and show how the software talks at run time
(Process). Beside the use cases, the requirements say what the system shall
do, and how well.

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

Every arrow is optional: a view needs another only where its model names
something in it, so an implementation view of a cloud solution needs no use
cases or functions. [LANGUAGE.md](LANGUAGE.md) says what to write for each
view.

**Notation.** Every view is drawn in SysML v2's graphical notation (§8.2.3).
A definition is a box with square corners and a usage one with rounded
corners, each with its keyword above its name: «part def», «part», «action».
The frame's tab names the view, and its bottom-right corner the file that
declares it. Colour carries no meaning: one flat tint marks a box's name.

## Levels and layers

A real model outgrows one page, and that is as it should be. Divide it as
MBSE practice does: each view about one concern and one level of the system's
breakdown. Nothing is merged or dropped; each element is drawn in full on its
own level. ortho draws for landscape A4 and notes a view whose names would
print below 6 pt once it is shrunk to fit.

**A level is a view of its own.** A view that exposes part of what another
view of its kind draws, one subsystem, branch or layer, is a level below it,
and the view above draws that part closed. A closed box is marked with the
name of the view below and a chevron, `Drone ›`, under its own name or, on a
package, in the bottom-right corner; the name leaves out the words both names
begin with, `Physical view —` seen from `Physical view — Survey Drone`. In the
previews a click on the box opens that level; in an SVG on its own, the
mark links to the other file. A view that exposes `X::**` draws every level
open, the chevrons kept. SysML v2 lets views nest (§7.26.5) but defines no
navigation: the chevron is ortho's, as a tree view marks a node it can open.

The levels stay within one kind of view, each about one concern, and within
one kind of diagram: a state opens its states, never a function tree.

| View | One level down | The view above draws it |
|---|---|---|
| Logical | a branch of the tree; a state holding states | its box alone |
| Physical | a subsystem, a part with parts | closed, its parts listed; a connection from outside ends on its border at a port named by the path inside, `radio.rf` |
| Implementation | a layer, or a package in one | a band of its members by name in a stack, else closed with its members listed |
| Use case, process, deployment | no levels | — |

Use cases, scenarios and deployments are split side by side instead: a view
for each actor or kind of use case, one scenario per view, at most about eight
lifelines, and a view for each host or group of hosts. Give a level a view of
its own only where it has more to show than the view above can: a view that
fits its page needs no level below.

**Layers.** Software is a stack of layers, each a package that imports only
from the layers below it: from the next alone in a strict stack, from any
below in a relaxed one. Where the packages at the top of an implementation
view stack this way, ordered by their imports, each on a level of its own,
ortho draws each as a band: its modules and packages in a row, every band
equally wide, in one column, shaped for a landscape page. An import to the
next layer runs straight down between the bands, one that skips a layer runs
down beside the stack, on its right, and one back up runs on its left. A layer
with a view of its own names its members, which that view draws in full; one
without draws them in full itself, so a layer of services that show nothing
but their names needs no view below. Packages that stand side by side,
because nothing is imported between them or two import from the same one, are
domains rather than layers: each that has a view of its own is drawn closed,
its members listed. A package inside a layer, such as one part of the
applications, can have a view a level further down.

The examples show three stacks: the survey drone's strict one, services on
middleware on a hardware abstraction on operating systems; the coffee
machine's relaxed one, whose application also reaches past the control to the
platform; and the web shop's applications, platform and infrastructure, with
the storefront's static files straight on the infrastructure.

## Use case view

How the system is used, and by whom, never how it works. Each use case is
drawn as SysML v2 draws one (Part 1, Table 23): its subject above, its primary
actors to its left, secondary ones to its right, and the use cases it includes
below. Each use case draws its own copy of its subject and actors, so no line
crosses another, and the groups fill rows as wide as landscape A4.

## Logical view

What the system does, as a tree of functions, whatever ends up performing
them. Functions outlive their realizations: arming a mechanism has been a
hatch, a relay and firmware. Each function appears once and names nothing
that realizes it; the parts and modules name their functions themselves. A
function nothing performs is a gap, and so is a use case no tree refines.

Drawn as a work-breakdown chart, each parent above its children on one stem
from a filled diamond, since the parent owns them. A branch's lowest level is
listed downwards, so a broad tree keeps a page's proportions.

Beside the trees, a state machine says what the system is doing as its user
sees it, which function runs in each state, and what moves it on: drawn as
SysML v2 draws states, a dot where it starts, a bullseye where it is done,
and a line with an open arrowhead for each transition, labelled with what the
system notices, `AtTemperature`, and in brackets when it applies,
`[withMilk]`. It names no part either; the part that runs it lists it under
*exhibit states*, as it lists what it performs. Kruchten draws an object's internal behaviour, its state
charts, in the logical view; Capella too gives each level its modes and
states beside its functions.

## Implementation view

The static structure of the software: modules, and the dependencies between
their packages. Run-time behaviour belongs to Process, hardware to Physical.
A module lists the functions it realizes and its API: what it offers and,
conjugated, what it needs. No lines join modules: where they publish and
subscribe rather than call, a line would claim a coupling that does not
exist. Packages no import joins stand in rows; layers that stack stand as one
(see [Layers](#levels-and-layers)).

## Physical view

The product as topology: what connects, mounts and wires to what. Dimensions
and placement are out of scope, and a cable is a connection, not a part. Each
part is drawn where it is fitted, nested in the part that contains it, so a
type fitted twice is two boxes. Draw a flow where what passes, and which way,
matters to the reader, such as water, steam and power.

## Deployment view

Which hardware runs which software: the only view whose subject is a
relation, between elements of Implementation and Physical. Each computer
lists what is allocated to it, inside the device it is fitted in. Nothing is
drawn inside a computer, since software is not a computer's member.

## Process view

How the software modules interact at run time, in one scenario: a lifeline per
person or module, and the messages between them from top to bottom.

## Requirements

What the system shall do, and how well, each requirement stated once. The use
cases say what people ask for; the requirements add what a reviewer can check:
within 60 s, at least 1.5 L, 99.9 % of every month. Not a diagram but a
specification, a heading and a box for each, and a traceability table for each
section: who is responsible for each requirement, what satisfies it, whether
the model's numbers meet it, and what verifies it.

Like a use case, a requirement is stated of the system as a black box and
names no part or program: the machine shall hold at least 1.5 L of water, not
the tank. What meets it says so, so the requirement outlives the design that
first met it. One whose subject is the system, as a [formal
part](LANGUAGE.md#requirements) gives it, is met by the system and allocated
to the part or module responsible for it, or to several. Its ID says where it
sits, as in OMG's own examples: REQ-1.2 is the second in REQ-1. Its name is
its title, in plain words: *Heat-up time*. A requirement on a lower level, a
part's share of the machine's power, is derived from the one above it, not
nested in it.

Each statement takes one of the patterns of EARS, the Easy Approach to
Requirements Syntax, so each says *shall*, and what it depends on comes first:

| Pattern | Template | For instance |
|---|---|---|
| Ubiquitous | The *system* shall *response*. | The machine shall hold at least 1.5 L of water. |
| Event-driven | When *trigger*, the *system* shall *response*. | When an order is placed, the shop shall reserve its stock. |
| State-driven | While *state*, the *system* shall *response*. | While the brew group is under pressure, the machine shall keep it shut. |
| Optional feature | Where *feature is included*, the *system* shall *response*. | Where the machine has a milk system, the machine shall froth milk drawn straight from the user's carton. |
| Unwanted behaviour | If *trigger*, then the *system* shall *response*. | If the radio link has been lost for 5 s, then the drone shall return to its launch point and land. |
| Complex, the others combined | While *state*, when *trigger*, the *system* shall *response*. | While the machine is in standby, when the user chooses an espresso, the machine shall deliver it within 60 s. |

*Should*, *may*, *will* and *must* have no place in a requirement. Each states
one requirement, positively, with a figure a test can check, and a rationale
says why where that is not plain. A figure no one has settled yet is still
written, and marked TBD, TBR or TBC, to be determined, resolved or confirmed;
the table lists every open one at its top.

A figure can also be stated formally: the attribute it constrains, with its
unit, and what the requirement assumes and requires of it, `capacity >= 1.5
[L]`. The statement stays the requirement, and the formal part says the same
for a reviewer or a tool to check, so change the two together.

## References

- Philippe Kruchten, "Architectural Blueprints — The 4+1 View Model of
  Software Architecture", *IEEE Software* 12 (6), pp. 42–50, November 1995.
- [OMG Systems Modeling Language (SysML)](https://www.omg.org/spec/SysML/) and
  the [SysML v2 Release](https://github.com/Systems-Modeling/SysML-v2-Release):
  the specification, textual notation and pilot implementation.
- Alistair Mavin, Philip Wilkinson, Adrian Harwood and Mark Novak, "Easy
  Approach to Requirements Syntax (EARS)", *17th IEEE International
  Requirements Engineering Conference*, pp. 317–322, 2009,
  [doi:10.1109/RE.2009.9](https://doi.org/10.1109/RE.2009.9).
