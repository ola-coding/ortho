<!-- Copied from ortho's LANGUAGE.md by `cargo xtask vscode-grammar`. -->

# The SysML v2 that ortho reads

ortho reads the whole SysML v2 textual notation, draws six views from it and
writes its requirements as a specification. This page says, view by view, what
each view draws from a model. Section
numbers (§) point into **OMG SysML v2.0, Part 1, formal/2026-03-02**,
<https://www.omg.org/spec/SysML/2.0/>, which is the authority.

Where a view draws, ortho checks a model as SysML v2 does; elsewhere, only
its syntax ([how this is checked](#how-this-is-checked)). What each view is
for is in [VIEWS.md](VIEWS.md).

## Rules for every file

**Packages and imports** (§7.5). A file holds one or more `package`s. What it
declares outside them belongs to the root namespace, which every file sees:
the examples' implementation view stands there, beside the packages it
exposes, since no package holds them all. An `import` states its visibility
(§7.5.3), and `private import` is almost always the right one.

```sysml
package Hardware {
    private import ISQ::*;
    private import SI::*;

    part def Battery {
        attribute energy : EnergyValue = 222 ['W⋅h'];
    }
}
```

`public` passes an import on to whoever imports this package; `protected`
acts like `private` in a package.

```sysml
package Units {
    public import ScalarValues::Real;
    protected import ScalarValues::String;
}
```

- **Imports make names visible.** After `private import Deployment::*;`,
  `sw.videoStreamer` is `Deployment::sw.videoStreamer`. A package's own members
  come before what it imports.
- **Attribute types are not resolved.** Import the library packages they come
  from anyway, so that other tools find them: `ScalarValues` for `Real`,
  `String`, `Integer` and `Boolean`, `ISQ` for quantities such as `MassValue`
  and `LengthValue`, and `SI` for their units, such as `[g]`, `[mm]` and
  `['°C']`. A value with its unit, `capacity : VolumeValue = 1.9 [L]`, says
  more than a unit in the name, `capacity_l : Real = 1.9`.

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
`part machine : CoffeeMachine` or `action beverage : MakeBeverage`. A
segment after the first that names nothing is an error, which says what the
segment before has: the name closest to the one written, `Did you mean
'storeMrBeans'?`, or else its features by name.

**Names** (§8.2.2.1.2). A name in single quotes may hold anything, as in
`'Brew unit'`, and is the same name without them. An unquoted name may not be
one of SysML v2's 128 reserved words, even those ortho does not use, such as
`frame`, `state`, `item`, `flow` and `out`. A short name in angle brackets,
`part def <BU> 'Brew unit';`, names the element too, as does an `alias`. Name
no top-level package after a standard library package, such as `UseCases`,
`Requirements` or `Views`: it hides the library's, and other tools may find the
library's instead. ortho warns of one, and renders anyway.

**Typing** (§8.3). A part is typed by a part definition, and so is an actor,
which is a part: `part controller : Board`, not `part controller : Brew`
where `Brew` is an `action def`. An interface, connection or allocation
definition is one kind of part definition, and an item definition, which a
part definition specializes, is accepted too. A part typed by behaviour or
data, an action, use case, occurrence, enum or attribute definition, or by a
port definition, is an error. A port, an action and a use case can only name
their own kind of definition at all.

**Comments** (§8.2.2.4). `// ...` and `//* ... */` are notes, which no tool
keeps. `/* ... */`, `doc /* ... */` and `comment about x /* ... */` are part of
the model; no view draws them. So say what an element is with a `doc` in its
body, which other tools show, and keep `//` for notes on how the model is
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
one of the standard view definitions, exposing what the diagram shows. Write it
after the model, as OMG's models do. Its name is the diagram's heading
(§7.26.5), in single quotes unless it is a plain name: the frame's tab reads
«view» and the name (§8.2.3.26). ortho matches the definition by name, so import
`StandardViewDefinitions` for other tools.

A view may also name how it is rendered (§7.26.2). The logical view says
`render asTreeDiagram;`, the standard library's tree rendering, imported from
`Views`. ortho draws a function tree as a tree either way; the line asks other
tools to do the same.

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
| implementation | `GeneralView` | the packages of software, one per layer or stack |
| physical | `InterconnectionView` | the product's `part` usage |
| deployment | `GeneralView` | the package of allocations |
| process | `SequenceView` | the scenario's `occurrence def` |
| requirements | `GridView` | the package of requirements |

A view draws only what it exposes, and a `GeneralView` draws whatever that is.
A `GridView` is not drawn but written, as a table of
[requirements](#requirements). ortho skips any other view a model declares, and
says why; with nothing left to draw, it fails.

### Keeping a view on one page

ortho draws for landscape A4 and warns of a view whose names would print
smaller than 6 pt once it is shrunk to fit. ortho already sets out what it can
in rows: use cases, packages that import nothing from each other, and packages
that all import the same one. What it cannot shorten is a view that simply
holds too much. A real model outgrows one page, and that is as it should be:
split it into views, each about one concern and one level of the system's
breakdown, the way MBSE practice divides a model. More views, each about one
thing, read better than one crowded one:

- **Logical view:** expose one branch of a big tree, `expose MakeBeverage::prepareWater;`,
  in a view of its own. The whole tree's view then draws the branch closed,
  as one box linked to the branch's view. A tree's lowest level is listed in
  columns, so it fits while about seven columns stand side by side, even at
  thirty functions; a branch whose children have children of their own sets
  them out in a row, and the tree widens fast.
- **Use case view:** one view for each actor, or each kind of use case,
  exposing a package of its own.
- **Implementation view:** a view for each layer or stack, `expose Middleware;`,
  beside the view of all of them, which then draws each such layer as a band,
  its modules by name in a row, linked to the layer's view, where the layers
  stack by their imports; otherwise closed, its modules listed. A layer whose
  modules show nothing but their names needs no view: in a stack it is a band
  all the same, its modules drawn in full.
- **Physical view:** a view for each subsystem, `expose system::drone;`,
  beside the product's. The product's view then draws the subsystem closed,
  its parts listed, linked to the subsystem's view.
- **Process view:** one scenario per view; a scenario with more than about
  eight lifelines is two scenarios.
- **Deployment view:** one view for each host, or each kind of host, side by
  side, each exposing a package of its allocations; the deployment view has no
  levels.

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
| `use case name : Def;` | a «use case» box, `name : Def`. A `use case def` is drawn itself, as a «use case def» box, only when no usage is typed by it. |
| `subject name : System;` in a use case (def) | a «subject» box above each use case it is the subject of, joined to it by a line |
| `actor name : Type;` | a stick figure, `name : Type`, beside each use case it takes part in: primary ones, on a `use case def`, to its left, and secondary ones, added on a single use case, to its right |
| `include name;` | a solid «include» arrow down to that use case, below it. The target is a use case usage, never a definition. |
| `include use case name : Def;` | the same arrow, to a «use case» box of its own. This declares a use case rather than naming one, so next to a `use case name;` it is a second one. |

The subject is a use case's first parameter, so a use case that declares an
actor states its `subject` first, as `descale` does. Restated, it keeps its
type: `descale`'s `machine` is the same `machine : CoffeeMachine`. Type the
subject by a part def of its own, the system as a black box, as OMG's models
do, and let the product's part def on the physical view specialize it,
`part def CoffeeMachine :> SystemUseCases::CoffeeMachine`, so the product as
built is the subject of every use case.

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
| `action name;` or `action name { ... }` nested in another | an «action» box under its parent, which owns it: a filled diamond at the parent's end |
| `action name : Def;` in a package | nothing. It is the usage a `perform` chain starts from. |
| `expose Tree::branch;` in the view, naming a nested `action` | that branch alone, the function at its root: a tree too big for one page, split |
| another logical view exposing a branch, `expose Tree::branch;`, that this one draws under another function | that branch closed: its box alone, without the functions under it, and a mark naming that view, linked to it |
| `expose Tree::**;` in the view | every level drawn open, a branch with a view of its own still marked |
| `#refinement dependency Tree to SystemUseCases::Name;` in a package | a dashed arrow from the tree's root up to the use case, when the view exposes both. `Name` may be a use case or its definition; the examples refine the use cases themselves, `makeEspresso`, and leave them off their logical views, which draw the trees alone; the use case view draws the use cases. |
| `expose SystemUseCases::Name;` in the view | the use case, above the trees that refine it. One nothing refines stands alone. |

**Refining a use case** (§7.3). A function tree says which use case it details
with a dependency, tagged from the standard library's `ModelingMetadata`, whose
source is "a more precise and/or accurate representation" than its target. It
is optional, but its ends are checked: once it names a use case, that use case
has to be loaded. A logical view that shows use cases is there to tie its trees
to them, though, so ortho warns of a tree it draws that refines no use case,
and renders anyway. For a view of a single branch, the tree the branch belongs
to has to refine one, at its root or in one of its branches.

The other way round, ortho checks the whole model, not one view. Once a model
declares both a use case view and a logical view, ortho warns of each use case
the use case view draws that no function refines, wherever the refinement is
written and whether or not a logical view draws the use case. A refinement may
start at a tree's root or at one of its branches, and one of a use case
definition refines every use case of that kind. An `include` does not pass a
refinement on: an included use case is a use case of its own and needs its own.
A model with only one of the two views gets no warning, since the other half is
missing, not wrong.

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

## Implementation view

The software, as packages of modules (§7.5, §7.11). Each layer or stack is a
package of its own, and the view exposes them. A package around them all,
called `Software`, would say nothing, since everything this view draws is
software; it would only draw a frame around the rest.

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
| `package Name { ... }` that the view exposes | a package box, or one nested inside its parent package |
| `part def Name;` in a package | a module, a «part def» box, inside its package |
| `part def Name :> Base;` | the same, headed `Name :> Base` |
| `private import Pkg::*;` (or `Pkg::Element`, `Pkg::**`) | a dashed arrow to `Pkg`: «import»* (or «import», «import»**) |
| a narrower implementation view exposing a package this one exposes too, `expose Middleware;` | that package as a band where the view's top packages stack, each importing from the one below: its modules and packages by name alone, in a row, all such bands equally wide, its imports kept, and a mark naming that view, linked to it. Where they stand side by side, or inside a package drawn open, it is closed instead, its modules listed by name in a *members* compartment |
| `part sw { part x : Module; ... }`, in the deployment's package | nothing here. The deployment view allocates from it. |
| `perform Functions::use.branch.leaf;` in a module | a line in its *perform actions* compartment |
| `port api : SomeApi;` in a module | a line in its *ports* compartment: an API it offers |
| `port api : ~SomeApi;` in a module | the same, conjugated: an API it needs |
| `port def SomeApi { ... }` | nothing. It types ports. |
| a package holding no part, such as the function tree | nothing |

**APIs** (§7.12). An API is a port, as on any part. The port definition's
features say what crosses with `in`, `out` or `inout`, and the module that
needs the API declares the port conjugated with `~`, which reverses every
direction (§7.12.3). Where modules publish and subscribe, the port definition
is the topic.

What crosses can be an `item`, with a definition of its own, and the process
view's messages can then carry the same item (`message brew of DoseSetting`).
Keep the APIs in a package of their own, since they belong to no one layer.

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
services in a package of their own: ortho knows the names in OMG's library, but
no vendor's. To show which service talks to which, use them as parts in an
`InterconnectionView`, as on the physical view.

```sysml
package Aws {
    part def Lambda;
    part def DynamoDB;
}

package OrderSolution {
    private import StandardViewDefinitions::*;
    private import Aws::*;

    part def OrderHandler :> Lambda;
    part def OrderTable :> DynamoDB;

    view 'Order solution' : GeneralView {
        expose OrderSolution;
        expose Aws;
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
| `port name : PortDef;` | a port on the box's edge. `~PortDef` conjugates it: the receiving end of what the port def sends `out`. |
| `connect a.p to b.q;` | a line between the two ports (or parts) |
| `interface : Def connect a.p to b.q;` (optionally named), or a `connection` of a `connection def` | the same line, labelled as declared: `: Def` |
| `flow of Item from a.p.item to b.q.item;` between connected ports | a filled arrowhead on their line, pointing the way it flows, labelled `Item`, or with the flow's name when it has no `of` |
| the same `flow` between ports no `connect` joins | a line of its own ending in a filled arrowhead, labelled `name of Item` |
| `interface def` with its `end`s, `port def` | nothing. They type interfaces and ports. |
| `attribute name : Type = value;` | nothing |
| `perform Functions::use.branch.leaf;` in a part or its definition | a line in its *perform actions* compartment |
| another physical view, `expose system::drone;`, exposing a part this one draws nested | that part closed: its parts in a *parts* compartment, a connection from outside to a port inside it ending on its border at a port named by the path, `radio.rf`, and a mark naming that view, linked to it |
| `expose system::**;` in the view | every level drawn open, a part with a view of its own still marked |

What a part inherits through `:>`, or performs through its definition, is
drawn as if declared.

A port definition says which way its item goes, `out item water : Water`, and
the port that receives it is conjugated, `~WaterPort`, as an API is on the
implementation view. A port with nothing flowing through it, such as a mount,
may stay empty, `port def MountPort;`.

A flow's ends name what flows out of one port and into the other,
`tank.waterOut.water`, as §7.16.2 writes them; naming the ports alone,
`tank.waterOut`, is read the same. A flow is checked as a connection is: a
misspelt end gets *Did you mean*, and `of` must name a definition. Draw a flow
where what passes, and which way, matters to the reader, such as water, steam
and power; data that goes both ways over one cable needs none. The product's part def specializes the
use cases' subject, `part def Machine :> SystemUseCases::Machine`, so the
product as built is what the use cases are about.

## Deployment view

Which computer runs which software (§7.15). The file declares the deployable
software, `part sw`, one usage of each module, and maps those onto hardware
usages.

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
| `allocate sw.part to host;` | a «part» box for the host, listing `allocated sw::part` in its *relationships* compartment, which takes a qualified name (§8.2.3.5) |
| `allocation name allocate ... to ...;` | the same; the name is not drawn |

Software allocated to two hosts is listed on both. Name each software usage
after its module, `part recipeEngine : RecipeEngine`: this view lists it by name
alone, and the implementation view draws the module. Two usages of one module
need names of their own.

The view draws nothing of its own: it maps what the other views draw onto each
other. Once a model declares an implementation view, ortho warns of software
that is not a usage of a module that view draws; once it declares a physical
view, of a host that is not a part that view draws. A port stands for the part
it is on.

Every program runs somewhere. Once a model declares a deployment view and an
implementation view, ortho warns of a usage of a module in the tree of
deployable parts, `part sw { part recipeEngine : RecipeEngine; }`, that no
deployment view allocates to a host. A module used inside another module runs
where that one does, and needs no allocation of its own.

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
| `part name : Def;` in the scenario's `occurrence def`: a module, or a person typed by the use cases' actor, `part user : User;`. An untyped `part user;` works too. | a lifeline headed by a «part» box, once a message names it, in order of first appearance |
| `message name from a to b;` | an arrow from `a` to `b`, labelled `name`, in document order. The ends are parts, or `event occurrence`s on them. |
| `message name of Payload from a to b;` | the same arrow, labelled `name of Payload` |
| `item def Payload;` | nothing. It types a payload, best the item an API carries. |
| `then` before a message | nothing. Document order already gives the order. |

## Realization

A component names the functions it realizes, in its own body, with `perform`
(§7.17.6): the function is "defined in a different context than that of the
performer". ortho uses `perform`, not `allocate`, because the logical view
holds functions rather than components; `allocate` joins components, on the
deployment view.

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

It is many to many: a program and a device may realize one function together,
and a part may realize several.

Once a model declares a logical view and an implementation or physical view,
every function has to have a solution. ortho warns of each function at the
bottom of a tree a logical view draws that no module of the implementation
view, and no part of the physical view, performs, either itself or through a
function above it, and renders anyway. A `perform` in a part that no view
draws does not count. Performing a typed action, `perform beverage;`, performs
its definition's whole tree. In a model with a use case view, only a tree that
refines a use case, at its root or in a branch, needs a solution, so a catalogue of functions can sit beside
the product's until a use case asks for one. A model with no implementation or
physical view gets no warning, since `perform` is optional.

A `perform` may also name a use case, listed the same way. One that names
structure, such as a part or a port, is an error.

```sysml
package Operations {
    part def Pilot;

    use case def Fly {
        subject Aircraft;
        actor pilot : Pilot;
    }

    use case fly : Fly;

    part def Crew {
        perform fly;
    }
}
```

## Requirements

What the system shall do, each requirement stated once, with an ID (§7.21). A
`GridView` that exposes them (§9.2.20) is not drawn: ortho writes it as a
specification in Markdown, named after the view as a diagram is, with `.md`:
a heading and a box for each requirement, then a table of what satisfies each,
and what verifies each once the model has a verification case.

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

    part def Thermoblock {
        satisfy 'Espresso time'.'Heat-up time';
    }
    part def WaterTank {
        satisfy 'Water capacity';
    }
    part def CoffeeMachine {
        part thermoblock : Thermoblock;
        part tank : WaterTank;
        satisfy 'Espresso time';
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
| `view 'Name' : GridView { doc /* ... */ expose Pkg; }` | a document headed `Name`, its introduction the `doc`, listing the requirements in `Pkg` in the order declared. The view may expose a requirement itself instead. |
| `requirement <'REQ-1'> 'Name' { ... }` | a heading, *Name*, over a box with the ID, `REQ-1`, the statement, the rationale and the status |
| `doc /* ... */` in the requirement | its statement, which SysML v2 calls its `text`. A second `doc`, or an empty line in one, starts a paragraph. |
| `@Rationale { text = "..."; }` in the requirement, from the standard library's `ModelingMetadata` | its rationale, in a column of its own where there is one |
| `@StatusInfo { status = StatusKind::tbr; }` in the requirement, from `ModelingMetadata` | its status in the box's last column, always there: TBD, TBR or TBC in capitals, Open, Done or Closed as words, and — where none is set. A requirement still TBD, TBR or TBC is listed at the top of the table. |
| a `requirement` nested in another | a subrequirement, under a heading one level deeper |
| `satisfy name;` in a part def, or `satisfy name by part;` | the part def, or the `part`, under *Satisfied by*, linked to the line that declares it |
| `verify name;` in the `objective` of a `verification def`, from the standard library's `VerificationCases` | the verification case under *Verified by*, linked to its line, a column the table has once the model has a verification case |
| `@VerificationMethod { kind = VerificationMethodKind::test; }` in the verification case | its method, in brackets after it: Inspection, Analysis, Demonstration or Test. `kind = (VerificationMethodKind::analyze, VerificationMethodKind::test)` gives two. |
| a `package` nested in the one the view exposes | a section of its own, headed with the package's name and introduced by its `doc`, once the table has requirements in more than one package. The exposed package's own requirements are a section too, and each requirement's heading goes one level deeper. |
| `#derivation connection { end #original ::> a; end #derive ::> b; }`, from the standard library's `RequirementDerivation` | `a` under *Derived from* for `b`, linked, a column the table has once the model has a derivation. An original the table does not list is named by its ID, unlinked. |
| `requirement def Name { ... }`, a requirement's `subject`, attributes and constraints | nothing. They load. |

**IDs and names.** A requirement's ID is its short name, which SysML v2 calls
its `reqId`, and says where the requirement sits, as in OMG's own examples:
`<'REQ-1.2'>` is the second requirement in `REQ-1`. Its name is its title, in
plain words and single quotes, `'Heat-up time'`, and a `satisfy` names it so:
`satisfy 'Espresso time'.'Heat-up time';`. Add a requirement at the end of its
level, and never give its ID to another: a document that cites `REQ-1.2` has
to find the same requirement next year. ortho warns of a requirement a table
lists that has no ID, or the ID of another, and renders anyway. How to word a
requirement, after the patterns of EARS, is in [VIEWS.md](VIEWS.md#requirements).

**Satisfying a requirement.** A part or module says which requirements it
meets with `satisfy`, in its own body, beside the functions it `perform`s.
`satisfy x;` there means its owner satisfies `x`; `satisfy x by y;` names the
one that does. Satisfying a requirement satisfies those nested in it, which the
table shows as satisfied *through* it. A `satisfy` of anything but a
requirement is an error.

Once a model declares a `GridView` of requirements and an implementation or
physical view, ortho warns of each requirement a table lists that nothing
satisfies, itself or through a requirement it is in, and renders anyway. A
model with no implementation or physical view gets no warning, since nothing
could satisfy it yet.

**Status.** A figure that is still assumed, or waits on someone, gets a status
from the standard library's `StatusInfo`: `tbd`, to be determined, `tbr`, to be
resolved, or `tbc`, to be confirmed; `open`, `done` and `closed` are the
others. A requirement without one has no status recorded, which is not the
same as open.

**Verifying a requirement.** A verification case, `verification def`, says how
requirements are shown to be met: its `subject` is what is checked, its
`objective` names each requirement it verifies with `verify`, and its
`@VerificationMethod` says how. One case may verify several requirements.
Keep the cases in a package and file of their own, `verification.sysml`, as
OMG's examples do. Unlike satisfying, verifying a requirement does not verify
those nested in it: each states a figure of its own to show, so each needs its
own `verify`. A `verify` of anything but a requirement is an error, and one
that names nothing gets *did you mean*. Once a model has a verification case,
ortho warns of each requirement a table lists that none verifies; a model
without one gets no warning, since its verification is not planned yet.

**Deriving a requirement.** A requirement derived from another, a part's
budget from the system's, is written as the standard library's
`RequirementDerivation` has it: a `#derivation connection` whose end tagged
`#original` names the requirement it is derived from, and whose ends tagged
`#derive` name those derived from it.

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

As the library's `DerivationConnections` defines a derivation, each end names
a requirement, there is one original and one or more derived, and the original
is not derived in its own derivation. Anything else is an error, and an end
that names nothing gets *did you mean*. A derivation typed by a
`#derivation connection def` of the model has that def's ends, which carry the
tags, so only what its own ends name is checked.

A derived requirement sits a level below its original, so keep it in a
package of its own nested in the one the table exposes, `package 'Part
requirements' { ... }`: the table gives that package a section, and says
under *Derived from* which requirement each was derived from. A derived
requirement is satisfied and verified as any other; satisfying its original
does not satisfy it, nor the other way round. Nesting is not deriving: a
requirement nested in another is part of it, on its level.

## Parsed, not drawn

Every other definition and usage, from items to states, calculations and
metadata, parses, but no view draws it, and what it names is kept as written
rather than checked.

**Values and expressions** (KerML §8.2.5.8): a value, `capacity : Real = 1.9`,
a quantity with its unit, `mass = 1500 [kg]`, a calculation, or a
constraint's condition. No view evaluates them.

## The standard library

ortho does not load the standard library, so importing one of its packages,
such as `ScalarValues`, imports nothing. It knows the library's names, though: a
view may name a library element, such as a part typed
`SpatialItems::SpatialItem`, and shows it as written. A name the library does
not have is an error, as anywhere else.

## How this is checked

Tests keep this page honest: every `sysml` block above parses on its own, with
no errors or warnings. Another loads all 252 of OMG's own example, training and
validation models.

The example models and the blocks on this page passed the OMG pilot
implementation, release 0.63.1, on 2026-10-31, with no errors or warnings.
The examples have been reworked or added since, and that check has not yet
been repeated on them. It is a one-off check, not part of CI;
[DEVELOPMENT.md](https://github.com/ola-coding/ortho/blob/main/DEVELOPMENT.md) describes how to repeat it.
