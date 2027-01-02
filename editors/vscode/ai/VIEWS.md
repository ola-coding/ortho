<!-- Copied from ortho's VIEWS.md by `cargo xtask vscode-grammar`. -->

# The six views

This page is the method. It tells you what belongs in each view, how to divide
a large model, and how to write names and text.
[LANGUAGE.md](LANGUAGE.md) tells you what SysML v2 to write.

Make the views in this sequence:

| View | The question it answers |
|---|---|
| [Use case](#use-case-view) | Who uses the system, and for what result? |
| [Requirements](#requirements) | What shall the system do, and how well? |
| [Logical](#logical-view) | Which functions does the system do? |
| [Implementation](#implementation-view) | Which modules is the software made of? |
| [Physical](#physical-view) | Which parts is the product made of? |
| [Deployment](#deployment-view) | Which computer runs which software? |
| [Process](#process-view) | Who sends what to whom, and when? |

All views are optional. If a model has two views, they must agree. If they do
not agree, ortho gives a [warning](LANGUAGE.md#problem-codes).

The views come from Kruchten's 4+1 model, with two changes. Kruchten's physical
view is divided into Physical and Deployment. The logical view shows functions
only, because the structure is in the implementation and physical views.

## Levels and layers

ortho draws each view for one landscape A4 page. If a view does not fit on its
page, divide it. Do not delete, merge or rename elements to make it fit.

| View | How to divide it |
|---|---|
| Use case | One view for each actor, or for each group of use cases |
| Logical | One level for each top function, or for a state that contains states |
| Implementation | One level for each layer, or for a package in a layer |
| Physical | One level for each subsystem |
| Deployment | One view for each host, or for each group of hosts |
| Process | One view for each scenario, with a maximum of six lifelines |

**A level** is a view that shows one part of the view above it. The view above
shows that part as a closed box. Make a level only if the view above does not
fit on its page.

**A function tree** stays in one view if it has two levels and a maximum of
seven top functions. Put more functions on a third level. If the tree then does
not fit, make a level for each top function, not for one of them only.

**A layer** is a software package that imports only from the layers below it. In
a strict stack, a layer imports only from the next layer. In a relaxed stack, it
can import from all layers below. If a lower layer must tell an upper layer
something, it offers an API or publishes an event.

## Use case view

A use case is a goal that an actor reaches with the system. The result has value
for the actor (§7.25). *Make a cappuccino* is a use case. *Fill the tank* is only
a step. Show the goal, not how the system works.

An actor is one of these:

- a person who wants the result
- a system of a different owner that does a part of the use case, such as a
  payment provider. This is a secondary actor.

Equipment that a person holds, wears or connects is not an actor. It is a part of
the system, or a requirement tells what the system must work with. SysML v2
permits all external entities as actors (§7.22). This limit is a rule of our
method.

Do these tests on each use case:

1. Is the actor satisfied with only this result? If not, it is a step. Put it in
   the functions or in a scenario.
2. Does the system do something in it? If not, remove it.
3. Is an included use case also wanted alone, shared by two use cases, or done
   with a different actor? If not, remove the `include`.

Write the result in the `doc`, in the present tense: *The wearer understands
speech in background noise.* A small product usually has two to five use cases.

## Logical view

A function is something that the system must do to give its users their results.
SysML v2 lets an action contain other actions (§7.17), but gives no rules for the
tree. These rules are our method:

1. Each function has one place in the tree. Two functions that do the same work
   on the same thing are one function.
2. The functions below a parent do all the work of the parent and no other work.
   They do not overlap.
3. Put functions with the same purpose together. Do not group them by use case, by
   sequence or by technology. Give a function that serves all the others, such as
   `supplyEnergy`, its own branch.
4. A function does not name the part or module that does it. It must also be correct
   for a different design: `supplyEnergy`, not `chargeBattery`.
5. The parent of a function tells *why* the system does it. The functions below it
   tell *how*. The top of the tree leads to a use case.
6. A tree has a maximum of seven top functions, and three to six functions below
   each.

**A state machine** shows the states that the user sees, the function that runs in
each state, and the signal that changes the state. It does not name parts.

## Implementation view

The view shows the software modules and the dependencies between their packages.
It does not show hardware or the sequence of events.

A module lists the functions that it does, the APIs that it offers and the APIs
that it needs. There are no lines between modules. Modules that publish and
subscribe do not know each other, and a line would show a dependency that does
not exist.

## Physical view

The view shows the parts of the product and the connections between them. It does
not show dimensions or positions.

- Put each part in the part that contains it.
- A cable is a connection, not a part.
- Show a flow, such as water or power, only if the reader must know what flows
  and in which direction.

## Deployment view

The view shows the software that each computer runs. The software is a list in the
box of the computer, because software is not a part of a computer.

## Process view

The view shows one scenario: the persons and the modules, and the messages
between them from top to bottom.

## Requirements

A use case tells what people want. A requirement adds a criterion that a test can
verify. Obey these rules:

- **Black box.** Write each requirement for the system. Do not name a part or a
  program: *The machine shall hold at least 1.5 L of water*, not *the tank*.
- **One statement.** Each requirement has one statement, with a value and a unit.
  Use *shall*. Do not use *should*, *may*, *will* or *must*.
- **Condition first.** Use one of the patterns in the table below.
- **Title.** The title is a noun phrase for the property or the function:
  *Heat-up time*.
- **ID.** The ID shows the position: REQ-1.2 is the second requirement in REQ-1.
  Add a new requirement at the end of its level. Do not use an ID again.
- **Rationale.** Give the reason if it is not clear.
- **Open values.** If a value is not final, write it and mark it TBD, TBR or TBC
  (to be determined, resolved or confirmed).
- **Responsibility.** The system satisfies its requirements. Allocate each one to
  the part or module that is responsible for it. A requirement for a part is
  derived from a requirement for the system.
- **Formal part.** A requirement can also have a constraint, such as `capacity >=
  1.5 [L]`. The statement and the constraint must say the same. Change them
  together.

The patterns are from EARS, the Easy Approach to Requirements Syntax:

| Pattern | Template | Example |
|---|---|---|
| Ubiquitous | The *system* shall *response*. | The machine shall hold at least 1.5 L of water. |
| Event-driven | When *trigger*, the *system* shall *response*. | When an order is placed, the shop shall reserve its stock. |
| State-driven | While *state*, the *system* shall *response*. | While the brew group is under pressure, the machine shall keep it shut. |
| Optional feature | Where *feature is included*, the *system* shall *response*. | Where the machine has a milk system, the machine shall froth milk from the carton of the user. |
| Unwanted behavior | If *trigger*, then the *system* shall *response*. | If the radio link is lost for 5 s, then the drone shall return to its launch point. |
| Complex | While *state*, when *trigger*, the *system* shall *response*. | While the machine is in standby, when the user chooses an espresso, the machine shall deliver it within 60 s. |

## Names and text

Use formal and simple technical language, in all views:

- **Use the established term** of the field: *dry-run protection*, not *stop when
  the water is gone*.
- **Use one term for one thing.** Do not write *customer*, *client* and *user* for
  the same person. If a term is not clear, define it in a `doc`.
- **Name a function with a verb and a noun:** `regulateTemperature`. Use the verb
  of the field, such as `grindBeans`. If there is none, use a verb from the table
  below. Do not use *manage*, *handle*, *support* or *process*. Name the result:
  `reserveRoom`, not `manageBooking`.
- **Name all other elements with a noun phrase** of a maximum of three words. Name
  a part or module for its role: `TemperatureController`. Name a message as a
  request or a report: `startBrewing`, `waterLevelLow`.
- **Write a `doc` in one or two sentences** of a maximum of 25 words. Use the
  active voice and the present tense: *Stops the pump when no water flows.*

| The system | Verbs |
|---|---|
| exchanges something with its environment | receive, transmit, import, export |
| moves it | transport (material), transfer (data), distribute, position |
| changes it | convert, separate, mix, filter, amplify |
| controls it | start, stop, regulate, limit, stabilize, inhibit (an output), prevent (an event) |
| keeps it | store, supply, record, retrieve |
| finds something | detect (whether), measure (how much), monitor (continuously), identify (which) |
| calculates something | calculate, compare, validate |
| tells the user | display (data), indicate (a state), notify (an event) |

## References

- **Views:** Philippe Kruchten, "Architectural Blueprints — The 4+1 View Model of
  Software Architecture", *IEEE Software* 12 (6), 1995.
- **SysML v2:** [the specification](https://www.omg.org/spec/SysML/) and [the
  release](https://github.com/Systems-Modeling/SysML-v2-Release) from OMG. Section
  numbers (§) are from Part 1.
- **Use cases:** Alistair Cockburn, *Writing Effective Use Cases*.
- **Functions:** IDEF0 (FIPS 183), the *why* and *how* of FAST, and the FAS method
  of Lamm and Weilkiens.
- **Requirements:** Alistair Mavin and others, "Easy Approach to Requirements
  Syntax (EARS)", 2009,
  [doi:10.1109/RE.2009.9](https://doi.org/10.1109/RE.2009.9).
- **Names and text:** Simplified Technical English (ASD-STE100), and the functional
  basis of Stone and Wood for the verbs.
