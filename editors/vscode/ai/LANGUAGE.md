<!-- Copied from ortho's LANGUAGE.md by `cargo xtask vscode-grammar`. -->

# The SysML v2 that ortho reads

ortho reads the whole SysML v2 textual notation, draws six views from it and
writes its requirements as a specification. This page says, view by view,
what to write and what each view draws from it; [VIEWS.md](VIEWS.md) says
what each view is for. Section numbers (§) point into **OMG SysML v2.0, Part
1, formal/2026-03-02**, <https://www.omg.org/spec/SysML/2.0/>, which is the
authority. Where a view draws, ortho checks a model as SysML v2 does;
elsewhere, only its syntax ([how this is checked](#how-this-is-checked)).

## Rules for every file

**Packages and imports** (§7.5). A file holds one or more `package`s; what it
declares outside them belongs to the root namespace, which every file sees,
as the examples' implementation views do. An `import` states its visibility
(§7.5.3), and `private import` is almost always the right one; `public`
passes an import on to whoever imports this package, and `protected` acts
like `private` in a package. A package's own members come before what it
imports.

```sysml
package Hardware {
    private import ISQ::*;
    private import SI::*;

    part def Battery {
        attribute energy : EnergyValue = 222 ['W⋅h'];
    }
}
```

Import the library packages that attribute types and units come from, so
that ortho and other tools find them: `ScalarValues` for `Real`, `String`,
`Integer` and `Boolean`, `ISQ` for quantities such as `MassValue`, and `SI`
for units such as `[g]`, `[mm]` and `['°C']`. A value with its unit,
`capacity : VolumeValue = 1.9 [L]`, says more than a unit in the name, and
ortho checks the [unit](#the-standard-library) against the type.

**Definitions and usages** (§7.6). `part def Motor` defines a kind of part;
`part motor : Motor` uses one, optionally with a multiplicity: `[4]`,
`[1..3]`, `[0..*]`. A definition specializes another with `:>` or
`specializes`, and inherits its parts, ports and connections.

```sysml
package Power {
    part def Battery;
    part def LiPoBattery :> Battery;
    part def LiIonBattery specializes Battery;

    part def Drone {
        part cells : LiPoBattery [1..2];
    }
}
```

**Feature chains** (§7.6.6). `::` walks through packages and `.` through
features, and a chain starts at a usage: `Hardware::machine.controller`, not
`Hardware::CoffeeMachine::controller`. So a file that others refer to declares
one usage of each whole for them to start from: `part sw { ... }`,
`part machine : CoffeeMachine` or `action beverage : MakeBeverage`. A segment
that names nothing is an error, which names the closest feature there, `Did
you mean 'storeMrBeans'?`, or else lists them.

**Names** (§8.2.2.1.2). A name in single quotes may hold anything, `'Brew
unit'`, and is the same name without them. An unquoted name may not be one of
SysML v2's 128 reserved words, even those ortho does not draw, such as
`frame`, `state`, `item`, `flow`, `message` and `out`. A short name in angle
brackets, `part def <BU> 'Brew unit';`, names the element too, as does an
`alias`. ortho warns of a top-level package named after a standard library
package, such as `UseCases`, `Requirements` or `Views`, which hides the
library's from other tools.

**Typing** (§8.3). A part, and so an actor, is typed by a part definition,
or an interface, connection, allocation or item definition. A part
typed by behaviour or data, an action, use case, occurrence, enum or attribute
definition, or by a port definition, is an error. A port, an action and a use
case name only their own kind of definition.

**Comments** (§8.2.2.4). `// ...` and `//* ... */` are notes no tool keeps.
`doc /* ... */`, `/* ... */` and `comment about x /* ... */` are part of the
model, which other tools show, though no view draws them: say what an element
is with a `doc` in its body, and keep `//` for notes on how the model is
written.

```sysml
package Hardware {
    part def MilkTube {
        doc /* A tube the user drops into a milk carton. */
    }
}
```

## Views

A model declares its views (§7.26), and ortho draws each: a `view` typed by
one of the standard view definitions, exposing what the diagram shows,
written after the model, as OMG's models do. Its name is the diagram's
heading, in single quotes unless it is a plain name. The definitions are the
library's, so import `StandardViewDefinitions`. A view may also name how it is
rendered (§7.26.2), such as the library's `render asTreeDiagram;` from
`Views`, which ortho draws as a tree either way.

```sysml
package Functions {
    private import StandardViewDefinitions::*;
    private import Views::*;

    action def MakeBeverage {
        action heatWater;
    }

    view 'Logical view — Coffee Machine' : GeneralView {
        expose MakeBeverage;
        render asTreeDiagram;
    }
}
```

| View | Definition | Exposes |
|---|---|---|
| use case | `GeneralView` | the package of use cases |
| logical | `GeneralView` | the `action def` of each function tree, and the use cases they refine |
| logical | `StateTransitionView` | a `state def`, or a state in one |
| implementation | `GeneralView` | the packages of software, one per layer |
| physical | `InterconnectionView` | the product's `part` usage |
| deployment | `GeneralView` | the package of allocations |
| process | `SequenceView` | the scenario's `occurrence def` |
| requirements | `GridView` | the package of requirements |

A view draws only what it exposes, and a `GeneralView` draws whatever that is.
A `GridView` is written, not drawn, as a table of
[requirements](#requirements). ortho skips any other view, and says why; with
nothing left to draw, it fails. Name each view `'<Kind> view — <Name>'`, so
that a closed box names the view below by what differs, `<Name>`.

### A view per level

A view that exposes part of what another view of its kind draws is a level
below it, and the view above draws that part closed and linked to it, as
[VIEWS.md](VIEWS.md#levels-and-layers) shows. `expose X::**;` draws every
level open.

- **Logical:** a branch, `expose MakeBeverage::prepareWater;`.
- **Physical:** a subsystem, `expose system::drone;`. `expose` takes a
  qualified name, not a feature chain: `system.drone` does not parse.
- **Implementation:** a layer, `expose Middleware;`, beside the view of all
  of them, or a package inside one, `expose Applications::Ordering;`.

```sysml
package Applications {
    package Ordering {
        private import Platform::*;

        part def OrderFunction :> Lambda;
        part def OrderTable :> DynamoDB;
    }
}

package Platform {
    part def Lambda;
    part def DynamoDB;
}

view 'Implementation view — Shop' : StandardViewDefinitions::GeneralView {
    expose Applications;
    expose Platform;
}
view 'Implementation view — Applications' : StandardViewDefinitions::GeneralView {
    expose Applications;
}
view 'Implementation view — Ordering' : StandardViewDefinitions::GeneralView {
    expose Applications::Ordering;
}
```

The shop's view stacks the applications above the platform, the applications
naming `Ordering` and linked to their view, which draws `Ordering` closed and
linked to its own. The platform has no view below, so its band draws `Lambda`
and `DynamoDB` in full.

## Use case view

What people ask the system for, and who asks (§7.25).

```sysml
package SystemUseCases {
    part def CoffeeMachine;
    part def Operator;
    part def Technician;

    use case def OperateMachine {
        subject machine : CoffeeMachine;
        actor operator : Operator;
    }

    use case makeEspresso : OperateMachine;

    use case makeCappuccino : OperateMachine {
        include makeEspresso;
    }

    use case descale : OperateMachine {
        subject machine;
        actor technician : Technician;
    }
}
```

| You write | The view draws |
|---|---|
| `use case name : Def;` | a «use case» box, `name : Def`. A `use case def` is drawn itself only when no usage is typed by it. |
| `subject name : System;` in a use case (def) | a «subject» box above each use case it is the subject of |
| `actor name : Type;` | a stick figure beside each use case it takes part in: primary ones, on the `use case def`, to its left, secondary ones, added on one use case, to its right |
| `include name;` | a solid «include» arrow down to that use case usage, never a definition |
| `include use case name : Def;` | the same arrow, to a use case it declares, a second one beside any `use case name;` |

The subject is a use case's first parameter, so a use case that declares an
actor restates its `subject` first, as `descale` does, and keeps its type.
Type the subject by a part def of its own, the system as a black box, and let
the product's part def specialize it, `part def CoffeeMachine :>
SystemUseCases::CoffeeMachine`, so the product as built is the subject of
every use case.

## Logical view

What the system does, as a tree of functions (§7.17).

```sysml
package Functions {
    action def MakeBeverage {
        action prepareWater {
            action pumpWater;
            action heatWater;
        }
        action serveBeverage;
    }
}
```

| You write | The view draws |
|---|---|
| `action def Name { ... }` in a package | the root of a tree, an «action def» box |
| `action name;` or `action name { ... }` nested in another | an «action» box under its parent, a filled diamond at the parent's end |
| `action name : Def;` in a package | nothing. It is the usage a `perform` chain starts from. |
| `expose Tree::branch;` in the view | that branch alone, a level below the tree's view, which draws it as its box alone |
| `#refinement dependency Tree to SystemUseCases::Name;` in a package | a dashed arrow from the tree's root up to the use case, or its definition, when the view exposes both; from a closed branch, from its box |
| `expose SystemUseCases::Name;` in the view | the use case, above the trees that refine it |

**Refining a use case** (§7.3). A function tree, or a branch of one, says
which use case it details with a dependency tagged `#refinement` from the
standard library's `ModelingMetadata`. Its ends are checked. The examples
refine the use cases themselves and leave them off their logical views, which
draw the trees alone.

```sysml
package SystemUseCases {
    use case def OperateMachine;
}

package Functions {
    private import StandardViewDefinitions::*;
    private import ModelingMetadata::*;

    action def MakeBeverage {
        action heatWater;
    }

    #refinement dependency MakeBeverage to SystemUseCases::OperateMachine;

    view 'Logical view' : GeneralView {
        expose MakeBeverage;
        expose SystemUseCases::OperateMachine;
    }
}
```

Once a model declares a use case view and a logical view, ortho warns of each
use case the use case view draws that no function refines, wherever the
refinement is written; one of a use case definition refines every use case of
that kind, and an included use case needs its own. A logical view that shows
use cases also gets a warning for each tree on it that refines none; for a
view of one branch, its tree has to refine one.

**State machines** (§7.17, §8.2.3.18). The states the system can be in are a
`state def` beside the trees, which a `StateTransitionView` draws left to
right in the order declared; name its views `'States — <Name>'`. A state runs
a function of a tree, and a transition names the signal the system notices,
never who sends it.

```sysml
package Functions {
    private import StandardViewDefinitions::*;

    action def MakeBeverage {
        action heatWater;
    }
    action beverage : MakeBeverage;
    attribute def BeverageChosen;
    attribute def AtTemperature;

    state def MachineStates {
        entry; then standby;
        state standby;
        transition first standby accept BeverageChosen then heating;
        state heating {
            do beverage.heatWater;
        }
        transition first heating accept AtTemperature then standby;
    }

    view 'States' : StateTransitionView {
        expose MachineStates;
    }
}
```

| You write | The view draws |
|---|---|
| `state def Name { ... }` in a package | its states, at the top of the view |
| `state name;` or `state name { ... }` | a «state» box; one holding states is drawn open around them |
| `entry; then name;` | a filled dot, with an arrow to the state the machine starts in |
| `entry X;`, `do X;` or `exit X;` in a state | `do X`, by `X`'s last name, in the state's *state actions* compartment |
| `transition first a accept S if g do e then b;` | an arrow from `a` to `b` labelled `S[g] / e`, each part only if written; `accept after 5 [s]` is labelled `after 5 [s]` |
| `accept S then b;` or `then b;` after a state | the same, from that state |
| `then done;` | an arrow to a bullseye: the machine, or the state it is written in, is done |
| `expose MachineStates::name;` in the view | that state alone, open, a level below the machine's view, which draws it closed |

## Implementation view

The software, as packages of modules (§7.5, §7.11). Each layer is a package
of its own at the top of the model, importing from the layers below it, and
the view exposes each. A package around them all, `Software`, would only draw
a frame around the rest.

```sysml
package Application {
    private import Functions::*;
    private import Control::*;

    part def RecipeEngine {
        perform beverage.controlMachine.sequenceRecipe;
    }
}

package Control {
    private import Functions::*;

    part def BrewController {
        perform beverage.prepareCoffee.extractShot;
    }
}

view 'Implementation view' : StandardViewDefinitions::GeneralView {
    expose Application;
    expose Control;
}

package Functions {
    action def MakeBeverage {
        action prepareCoffee {
            action extractShot;
        }
        action controlMachine {
            action sequenceRecipe;
        }
    }
    action beverage : MakeBeverage;
}
```

| You write | The view draws |
|---|---|
| `package Name { ... }` that the view exposes | a package box, with the packages nested in it inside; as a layer of a stack, a band |
| `part def Name;` in a package | a module, a «part def» box, inside its package |
| `part def Name :> Base;` | the same, headed `Name :> Base` |
| `private import Pkg::*;` (or `Pkg::Element`, `Pkg::**`) | a dashed arrow to `Pkg`: «import»* (or «import», «import»**), drawn at the box of a closed package it is inside |
| `perform Functions::use.branch.leaf;` in a module | a line in its *perform actions* compartment |
| `port api : SomeApi;` in a module | a line in its *ports* compartment: an API it offers; `~SomeApi`, conjugated, one it needs |
| another implementation view exposing a package this one draws | that package by its members' names in its band, or closed with its members listed (see [Levels and layers](VIEWS.md#levels-and-layers)), and a mark naming that view, linked to it |
| `port def SomeApi { ... }`; a package-level `part sw { ... }`; a package holding no part, such as the function tree | nothing. They type ports, are allocated on the deployment view, or are not software. |

**APIs** (§7.12). An API is a port, as on any part. Its definition's features
say what crosses, with `in`, `out` or `inout`, and the module that needs it
declares the port conjugated with `~`, which reverses every direction
(§7.12.3). Where modules publish and subscribe, the port definition is the
topic. What crosses can be an `item` with a definition of its own, which the
process view's messages then carry (`message brew of DoseSetting`). Keep the
APIs in a package of their own, since they belong to no one layer.

```sysml
package Apis {
    private import ScalarValues::*;
    private import ISQ::*;

    item def DoseSetting {
        attribute dose : MassValue;
    }

    port def BrewApi {
        in item dose : DoseSetting;
        out attribute shotPoured : Boolean;
        inout attribute profile : String;
    }
}

package Control {
    part def BrewController {
        port brew : Apis::BrewApi;
    }
}

package Application {
    part def RecipeEngine {
        port brew : ~Apis::BrewApi;
    }
}
```

**On its own.** `perform` is optional, so an implementation view can stand
alone, as for a cloud solution built from a vendor's services. Declare the
services in a package of their own, the platform its modules are built on:
ortho knows the names in OMG's library, but no vendor's. What a module uses of
a layer below without being built on it is a reference, `ref part mail :
SES;`.

```sysml
package Platform {
    part def Lambda;
    part def DynamoDB;
    part def SES;
}

package Ordering {
    private import StandardViewDefinitions::*;
    private import Platform::*;

    part def OrderHandler :> Lambda {
        ref part mail : SES;
    }
    part def OrderTable :> DynamoDB;

    view 'Order solution' : GeneralView {
        expose Ordering;
        expose Platform;
    }
}
```

## Physical view

The product: parts nested in the parts that contain them, wired through their
ports, and what flows between them (§7.11–§7.14, §7.16).

```sysml
package Hardware {
    item def Water;
    item def Command;

    port def WaterPort { out item water : Water; }
    port def ControlPort { out item command : Command; }

    interface def ControlLink {
        end controller : ControlPort;
        end device : ~ControlPort;
    }

    part def Tank { port waterOut : WaterPort; }
    part def Pump {
        port waterIn : ~WaterPort;
        port ctrlIn : ~ControlPort;
    }
    part def Board { port pumpCtrl : ControlPort; }

    part def Machine {
        part tank : Tank;
        part pumps : Pump [2];
        part board : Board;

        connect tank.waterOut to pumps.waterIn;
        interface : ControlLink connect board.pumpCtrl to pumps.ctrlIn;

        flow of Water from tank.waterOut.water to pumps.waterIn.water;
    }

    part machine : Machine;
}
```

| You write | The view draws |
|---|---|
| `part name : Def [n];` | a «part» box, `name : Def [n]`, with the parts of `Def` nested inside |
| the `part` the view exposes | the top-level box |
| `port name : PortDef;` | a port on the box's edge; `~PortDef` is the receiving end of what the port def sends `out` |
| `connect a.p to b.q;` | a line between the two ports (or parts) |
| `interface : Def connect a.p to b.q;`, or a `connection` of a `connection def` | the same line, labelled `: Def` |
| `flow of Item from a.p.item to b.q.item;` between connected ports | a filled arrowhead on their line, pointing the way it flows, labelled `Item`, or the flow's name when it has no `of` |
| the same `flow` between ports no `connect` joins | a line of its own with a filled arrowhead, labelled `name of Item` |
| `of hot : Item` or `of :> items` in a `flow` or a `message` | the type, `Item`, or `:> items` where no type is given |
| `perform Functions::use.branch.leaf;` in a part or its definition | a line in its *perform actions* compartment |
| another physical view exposing a part this one draws nested, `expose system::drone;` | that part closed: its parts in a *parts* compartment, a line from outside to a port inside it ending on its border at `radio.rf`, and a mark naming that view, linked to it |
| `interface def`, `port def`, `attribute name : Type = value;` | nothing |

What a part inherits through `:>`, or performs through its definition, is
drawn as if declared. A port with nothing flowing through it, such as a
mount, may stay empty, `port def MountPort;`. A flow's ends name what flows
out of one port and into the other, `tank.waterOut.water` (§7.16.2), though
the ports alone, `tank.waterOut`, read the same; its ends and `of` are checked
as a connection's are. The product's part def specializes the use cases'
subject, `part def Machine :> SystemUseCases::Machine`.

## Deployment view

Which computer runs which software (§7.15). The file declares the deployable
software, `part sw`, one usage of each module, and allocates those to
hardware usages.

```sysml
package Application {
    part def RecipeEngine;
    part def UiApp;
}

package Hardware {
    part def Board;
    part def Display;
    part def Machine {
        part controller : Board;
        part display : Display;
    }
    part machine : Machine;
}

package Deployment {
    private import Application::*;
    private import Hardware::*;

    part sw {
        part recipeEngine : RecipeEngine;
        part uiApp : UiApp;
    }

    allocate sw.recipeEngine to machine.controller;
    allocation uiOnPanel allocate sw.uiApp to machine.display;
}
```

| You write | The view draws |
|---|---|
| `allocate sw.part to host;` | a «part» box for the host, listing `allocated sw::part` in its *relationships* compartment (§8.2.3.5), on every host it is allocated to |
| `allocation name allocate ... to ...;` | the same; the name is not drawn |

Name each software usage after its module, `part recipeEngine :
RecipeEngine`, since this view lists it by name alone; two usages of one module
need names of their own. Once a model declares an implementation view, ortho
warns of software that is not a usage of a module that view draws, and once
it declares a physical view, of a host that is not a part that view draws; a
port stands for its part. With a deployment view too, it warns of each usage
in `part sw` that nothing allocates. A module used inside another runs where
that one does.

## Process view

One scenario: who sends what to whom, in order (§7.9, §7.16).

```sysml
package Scenario {
    part def User;
    part def RecipeEngine;
    part def BrewController;

    item def DoseSetting;

    occurrence def Brew {
        part user : User;
        part recipeEngine : RecipeEngine;
        part brewController : BrewController;

        message order from user to recipeEngine;
        then message grind of DoseSetting from recipeEngine to brewController;
        then message extract from brewController to brewController;
        then message finished from brewController to recipeEngine;
    }
}
```

| You write | The view draws |
|---|---|
| `part name : Def;` in the `occurrence def`: a module, or a person typed by an actor's definition, or untyped, `part user;` | a lifeline headed by a «part» box, once a message names it, in order of first appearance |
| `message name from a to b;` | an arrow from `a` to `b`, labelled `name`, in document order; the ends are parts, or `event occurrence`s on them |
| `message name of Payload from a to b;` | the same, labelled `name of Payload`, best the item an API between them carries |
| `item def Payload;`, `then` | nothing |

## Realization

A component names the functions it realizes, in its own body, with `perform`
(§7.17.6), many to many. ortho uses `perform`, not `allocate`, because the
logical view holds functions rather than components; `allocate` joins
components, on the deployment view. A `perform` may name a use case too; one
that names structure, such as a part or a port, is an error.

```sysml
package Functions {
    action def MakeBeverage {
        action prepareWater { action heatWater; }
    }
    action beverage : MakeBeverage;
}

package Hardware {
    private import Functions::*;

    part def Thermoblock {
        perform beverage.prepareWater.heatWater;
    }
}
```

A part or module names the state machine it runs the same way, `exhibit state
machineStates : MachineStates;`, listed under *exhibit states*.

Once a model declares a logical view and an implementation or physical view,
ortho warns of each function at the bottom of a tree a logical view draws that
no module or part those views draw performs, itself or through a function
above it. Performing a typed action, `perform beverage;`, performs its whole
tree. In a model with a use case view, only a tree that refines a use case
needs a solution.

## Requirements

What the system shall do, each requirement stated once, with an ID (§7.21). A
`GridView` that exposes them (§9.2.20) is written as a specification in
Markdown, named after the view as a diagram is, with `.md`. How to word one
is in [VIEWS.md](VIEWS.md#requirements).

```sysml
package SystemRequirements {
    private import ModelingMetadata::*;
    private import StandardViewDefinitions::*;

    requirement <'REQ-1'> 'Espresso time' {
        doc /* While the machine is in standby, when the user chooses an espresso,
             * the machine shall deliver it within 60 s. */
        @Rationale { text = "A minute is as long as its users will wait."; }

        requirement <'REQ-1.1'> 'Heat-up time' {
            doc /* The machine shall heat its brewing water to 92 °C within 30 s. */
            @StatusInfo { status = StatusKind::tbr; }
        }
    }

    requirement <'REQ-2'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
    }

    view 'Requirements — Coffee Machine' : GridView {
        doc /* What the coffee machine shall do. */
        expose SystemRequirements;
    }
}

package Hardware {
    private import SystemRequirements::*;

    part def Thermoblock;
    part def WaterTank;
    part def CoffeeMachine {
        part thermoblock : Thermoblock;
        part tank : WaterTank;
        satisfy 'Espresso time';
        satisfy 'Water capacity';
        allocate 'Espresso time'.'Heat-up time' to thermoblock;
        allocate 'Water capacity' to tank;
    }
}

package SystemVerification {
    private import VerificationCases::*;
    private import SystemRequirements::*;

    verification def 'Espresso timing test' {
        @VerificationMethod { kind = VerificationMethodKind::test; }
        subject machine : Hardware::CoffeeMachine;
        objective {
            verify 'Espresso time';
            verify 'Espresso time'.'Heat-up time';
        }
    }
    verification def 'Capacity inspection' {
        @VerificationMethod { kind = VerificationMethodKind::inspect; }
        subject machine : Hardware::CoffeeMachine;
        objective { verify 'Water capacity'; }
    }
}
```

| You write | The table shows |
|---|---|
| `view 'Name' : GridView { doc /* ... */ expose Pkg; }` | a document headed `Name`, introduced by the `doc`, listing the requirements in `Pkg`, or one exposed itself, in the order declared |
| `requirement <'REQ-1'> 'Name' { ... }` | a heading, *Name*, over a box with the ID, the statement, the rationale and the status |
| `doc /* ... */` in the requirement | its statement, its `text`; a second `doc`, or an empty line in one, starts a paragraph |
| `@Rationale { text = "..."; }`, from `ModelingMetadata` | its rationale |
| `@StatusInfo { status = StatusKind::tbr; }`, from `ModelingMetadata` | its status, TBD, TBR or TBC in capitals, Open, Done or Closed as words, a dash where none is set; an open one is listed at the top |
| a `requirement` nested in another | a subrequirement, a heading level deeper |
| `satisfy name;` in a part def, or `satisfy name by part;` | the part def, or the `part`, under *Satisfied by*, linked to its line, and whether it meets the requirement's constraints |
| `allocate name to water.tank;`, a part by its path from there | its type, `WaterTank`, under *Allocated to*, linked, once a requirement in its table is allocated; its path, for two of one type |
| `verify name;` in the `objective` of a `verification def`, from `VerificationCases` | the case under *Verified by*, linked, once the model has a verification case |
| `@VerificationMethod { kind = VerificationMethodKind::test; }` in the case | its method after it: Inspection, Analysis, Demonstration or Test; a list of kinds gives several |
| a `package` nested in the one exposed | a section of its own, headed by its name and introduced by its `doc`, and a traceability table of its own, once the requirements are in more than one package |
| `#derivation connection { end #original ::> a; end #derive ::> b; }`, from `RequirementDerivation` | `a` under *Derived from* for `b`, linked, or by its ID where the view does not list it; no such column in a table with none derived |
| `subject machine : CoffeeMachine;` in the requirement | under *Subject*, in a second table under its box with a column for each of these it has |
| `attribute capacity : VolumeValue;`, or `attribute :>> limit = 30 [s];` | under *Attributes*, with its type and value |
| `assume constraint { ... }`, `require constraint { ... }` | under *Assume constraints* and *Require constraints*, each its expression |
| `requirement <'REQ-1'> 'Name' : Def { ... }`, `Def` a `requirement def` | `Def` under *Defined by*, linked, and what `Def` declares beside what the requirement adds, so the box holds the whole criterion |

**IDs.** A requirement's ID is its short name, its `reqId`, and its name its
title in single quotes, which a `satisfy` names: `satisfy 'Espresso
time'.'Heat-up time';`. Add a requirement at the end of its level, and never
give its ID to another: a document that cites `REQ-1.2` has to find the same
requirement next year. ortho warns of a requirement a table lists with no ID,
or with another's.

**Satisfying.** The system's part def names each of its requirements with
`satisfy`, and a part those derived for it. A `satisfy` makes what it is in the
requirement's subject (§8.4.17.3), and a requirement nested in another
without a subject of its own has the other's (§7.21.2): so a part that
satisfied a requirement of the machine would be that machine. Satisfying a
requirement satisfies those nested in it, *through* it. In a model of software
alone, define the system from its modules in a package of its own, which no
view exposes, as the web shop does. Once a model declares a `GridView` and an
implementation or physical view, ortho warns of each requirement listed that
nothing satisfies. A `satisfy` of anything but a requirement is an error.

**Checking the numbers.** Give a requirement's attributes their values where
it is satisfied, as §7.21.4 does, and ortho checks its constraints with them:

```sysml
package Kettles {
    private import ISQ::*;
    private import SI::*;

    requirement <'REQ-1'> 'Water capacity' {
        doc /* The kettle shall hold at least 1.5 L of water. */
        attribute capacity : VolumeValue;
        require constraint { capacity >= 1.5 [L] }
    }

    part def Tank {
        attribute volume : VolumeValue = 1.9 [L];
    }
    part def Kettle {
        part tank : Tank;
        satisfy 'Water capacity' { attribute :>> capacity = tank.volume; }
    }
}
```

The table then says *Kettle: met, 1.9 L ≥ 1.5 L*. Of one that the numbers do
not meet, it says *not met*, and ortho warns; of one it cannot tell, why:
*no value for capacity*. The values are the satisfying part's own, with what it
redefines. A constraint counts only if the requirement's `assume` constraints
hold. In the braces, a name the requirement has is the requirement's:
`capacity = capacity` gives it as itself, so name the part's by another name or
by its path. A value read through the subject, `machine.width`, is not
followed yet.

**Allocating.** `allocate 'Water capacity' to tank;` beside the system's
`satisfy` says which part is responsible for the requirement (§7.15). It does
not say that the part meets it: that is the `satisfy`. An `allocate` ends at a
usage, never a definition, so allocate to a module where its usage is, in the
deployment view's `part sw`. No diagram draws it.

**Status.** `@StatusInfo` marks a figure still assumed or waiting on someone:
`tbd`, `tbr` or `tbc`, or `open`, `done` and `closed`. A requirement without
one has no status recorded, which is not the same as open.

**Verifying.** A `verification def` names what it checks as its `subject`,
each requirement it verifies with `verify` in its `objective`, and how with
`@VerificationMethod`; keep the cases in a package and file of their own,
`verification.sysml`. Verifying a requirement does not verify those nested in
it, each needing its own `verify`. A `verify` makes the case's subject the
requirement's (§7.24.2), so for a requirement derived for a part, name the
part: `verify 'Heater power' { subject :>> thermoblock = machine.heater; }`.
Once a model has a verification case, ortho warns of each requirement listed
that none verifies. A `verify` of anything but a requirement is an error.

**Deriving.** A requirement derived from another, a part's budget from the
system's, is a `#derivation connection` whose end tagged `#original` names
the requirement it is derived from and whose ends tagged `#derive` name those
derived from it, as the library's `DerivationConnections` defines: one
original, one or more derived, the original not among them. Keep the derived
requirements in a package of their own nested in the one the table exposes,
`package 'Part requirements' { ... }`. A derived requirement is satisfied and
verified as any other, and nesting is not deriving.

```sysml
package Derivations {
    private import RequirementDerivation::*;

    requirement <'REQ-1'> 'Espresso time';
    requirement <'REQ-1.1'> 'Heat-up time';

    #derivation connection {
        end #original ::> 'Espresso time';
        end #derive ::> 'Heat-up time';
    }
}
```

**Formal part.** A requirement's `subject` is the use cases' subject, the
system as a black box (§7.21); its attributes are typed by quantities of
`ISQ`, their values given in units of `SI`; and its constraints are
expressions over them. A shape that recurs is a `requirement def`, and each
requirement defined by it redefines its limit.

```sysml
package SystemUseCases {
    part def CoffeeMachine;
}

package SystemRequirements {
    private import ISQ::*;
    private import SI::*;
    private import SystemUseCases::CoffeeMachine;

    // The time something takes, at most its limit.
    requirement def TimeLimit {
        attribute actual : DurationValue;
        attribute limit : DurationValue;
        require constraint { actual <= limit }
    }

    requirement <'REQ-1.1'> 'Heat-up time' : TimeLimit {
        doc /* The machine shall heat its brewing water from 20 °C to 92 °C within 30 s. */
        subject machine : CoffeeMachine;
        attribute start : CelsiusTemperatureValue;
        assume constraint { start == 20 ['°C'] }
        attribute :>> limit = 30 [s];
    }

    requirement <'REQ-2'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
        subject machine : CoffeeMachine;
        attribute capacity : VolumeValue;
        require constraint { capacity >= 1.5 [L] }
    }
}
```

## Parsed, not drawn

Every other definition and usage, from calculations to metadata, parses, but
no view draws it. ortho checks the names in it, as everywhere, and in values
and expressions (KerML §8.2.5.8), `mass = 1500 [kg]`; of these it works out
only the [units](#the-standard-library) and a satisfied requirement's
[constraints](#requirements).

## The standard library

A model names what the library declares by its path,
`ScalarValues::Real`, or by its name after importing its package, `private
import ScalarValues::*;` (§7.5.3), and every part, port or action has features
from it, as in `pump.ownedPorts`. ortho does not load the library but knows its
names, so a name that neither the model nor an imported package has is an
error, which says what to import where the library has it. What a library
element has of its own, such as a feature of `SpatialItems::SpatialItem`, ortho
mostly does not know, and passes over.

It knows the library's units too, those of `SI` and `USCustomaryUnits`, and
the dimension of each quantity of `ISQ`, so it reads `1.5 [kW]` as 1500 W
wherever an import makes `kW` visible. It warns of a unit of the wrong kind:
a value of another dimension than its feature's type, or than the type of
what the feature redefines or subsets, as `:>> limit` or `:> mass`; and a
comparison, sum or difference of two dimensions. A number with no unit is of
none. A unit that nothing names, such as `[l]` for `[L]`, or whose package is
not imported, is an error like any other unknown name.

A unit made of others needs no name of its own, `5 [N*m]` or `90 [km/h]`. The
library has few with a prefix, `kW` but no `kHz` or `ms`, so declare those you
need, as OMG's own models do, once, in a package the others import:

```sysml
package Radio {
    private import ISQ::*;
    private import SI::*;

    attribute <GHz> gigahertz : FrequencyUnit = giga*Hz;

    part def Transceiver {
        attribute band : FrequencyValue = 2.4 [GHz];
    }
}
```

## Problem codes

`ortho check` gives each problem a level and a code. An **error** is what
SysML v2 forbids; a **warning**, a model that is valid but not consistent or
finished, each linked to its rule; and a **note**, something about the
drawing, which passes. A code keeps its
meaning from release to release ([STABILITY.md](https://github.com/ola-coding/ortho/blob/main/STABILITY.md)), so a
pipeline or an agent can act on it without reading the message. Where the
rule is the standard's own, the table names it as OMG's pilot implementation
does, and the JSON gives it as `"rule"`.

| Code | Level | What it means | Standard's rule |
|---|---|---|---|
| `syntax` | error | The file does not parse as SysML v2. | |
| `unresolved-name` | error | A name resolves to nothing where it is written (KerML §8.2.3.5), be it a type, a feature, a unit or a name in an expression. Often its package is [not imported](#the-standard-library). | |
| `feature-through-owner` | error | A qualified name reaches a feature through its owner, `A::B::c`; start at a usage and continue with dots. | |
| `part-type` | error | A part or actor is typed by something other than a part definition. | `validatePartUsagePartDefinition` |
| `perform-target` | error | `perform` names something that is not an action. | `validatePerformActionUsageReference` |
| `satisfy-target` | error | `satisfy` names something that is not a requirement. | `validateSatisfyRequirementUsageReference` |
| `verify-target` | error | `verify` names something that is not a requirement. | |
| `subject-first` | error | A use case, or its definition, declares an actor before its subject. | `validateCaseDefinitionSubjectParameterPosition`, `validateCaseUsageSubjectParameterPosition` |
| `derivation-end-not-requirement` | error | An end of a derivation is not a requirement. | |
| `derivation-one-original` | error | A derivation has no original requirement, or more than one. | |
| `derivation-none-derived` | error | A derivation has no derived requirement. | |
| `derivation-original-derived` | error | A derivation's original requirement is derived in it too. | `originalNotDerived` |
| `view-file-taken` | error | Two views would be written to the same file. | |
| `library-package-name` | warning | A top-level package has the name of a [standard library](#the-standard-library) package, and hides it. | |
| `duplicate-requirement-id` | warning | Two requirements in the tables have the same [ID](VIEWS.md#requirements). | |
| `requirement-without-id` | warning | A requirement in a table has no [ID](VIEWS.md#requirements). | |
| `unrefined-use-case` | warning | No function [refines](VIEWS.md#logical-view) a use case. | |
| `unrefined-function-tree` | warning | A logical view draws a function tree beside use cases, and it [refines](VIEWS.md#logical-view) none. | |
| `unperformed-function` | warning | No part or module [performs](VIEWS.md#logical-view) a function. | |
| `unhosted-software` | warning | No deployment view [allocates](VIEWS.md#deployment-view) a module to a host. | |
| `allocated-module-not-drawn` | warning | A [deployment](VIEWS.md#deployment-view) allocates a module the implementation view does not draw. | |
| `allocated-part-not-drawn` | warning | A [deployment](VIEWS.md#deployment-view) allocates to a part the physical view does not draw. | |
| `unsatisfied-requirement` | warning | Nothing [satisfies](#requirements) a requirement. | |
| `unverified-requirement` | warning | No verification case [verifies](VIEWS.md#requirements) a requirement. | |
| `satisfier-not-subject` | warning | A part or module [satisfies](#requirements) a requirement whose subject it is not, such as one whose subject is the machine. | |
| `wrong-unit` | warning | A value's [unit](#the-standard-library) is of another dimension than its type, `capacity : VolumeValue = 1.9 [kg]`, or a comparison, sum or difference has sides of two dimensions. | |
| `requirement-not-met` | warning | A `satisfy` gives a requirement values that do not meet its [constraints](#requirements). | |
| `view-too-big` | note | A view is too big to read on landscape A4: [split it into levels](VIEWS.md#levels-and-layers). | |
| `view-kind-not-drawn` | note | A view is of a kind ortho does not [draw](#views). | |

## How this is checked

Tests keep this page honest: every `sysml` block above parses on its own, with
no errors or warnings, and another test loads all 252 of OMG's example,
training and validation models. CI checks the example models and this page's
blocks with OMG's pilot implementation, release 2026-09.1, too, and fails on
any error or warning but one: the pilot warns of every `satisfy` of a nested
requirement in a part, *Duplicate of inherited member name 'this' from
ownedPerformances, subperformances*. That is a defect in the standard
library, which gives such a `satisfy` two features named `this`; OMG fixed
the same collision for views, but not for this
([reported](https://github.com/Systems-Modeling/SysML-v2-Pilot-Implementation/issues/832)).
