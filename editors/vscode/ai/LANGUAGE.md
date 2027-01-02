<!-- Copied from ortho's LANGUAGE.md by `cargo xtask vscode-grammar`. -->

# The SysML v2 that ortho reads

This page tells you what SysML v2 to write, and what ortho draws from it.
[VIEWS.md](VIEWS.md) tells you what belongs in each view.

Section numbers (§) are from **OMG SysML v2.0, Part 1, formal/2026-03-02**,
<https://www.omg.org/spec/SysML/2.0/>. This standard is the authority. ortho
reads all of its textual notation, and checks all names and units. It checks the
other rules of the standard only where a view draws.

## Rules for every file

**Packages and imports** (§7.5). Put the model in packages. All files see an
element that is not in a package. Each `import` must have a visibility (§7.5.3).
Usually, `private import` is correct. A `public import` also gives the names to
the packages that import this one. In a package, `protected` is the same as
`private`. The members of a package come before the names that it imports.

```sysml
package Hardware {
    private import ISQ::*;
    private import SI::*;

    part def Battery {
        attribute energy : EnergyValue = 222 ['W⋅h'];
    }
}
```

Import the library package of each type and unit: `ScalarValues` for `Real`,
`String`, `Integer` and `Boolean`, `ISQ` for quantities such as `MassValue`, and
`SI` for units such as `[g]` and `['°C']`.

**Definitions and usages** (§7.6). `part def Motor` defines a type of part, and
`part motor : Motor` uses it. A usage can have a multiplicity: `[4]`, `[1..3]` or
`[0..*]`. With `:>` or `specializes`, a definition inherits the parts, ports and
connections of a different definition.

```sysml
package Power {
    part def Battery;
    part def LiPoBattery :> Battery;

    part def Drone {
        part cells : LiPoBattery [1..2];
    }
}
```

**Feature chains** (§7.6.6). Use `::` between packages and `.` between features.
Start a chain at a usage: `Hardware::machine.controller`, not
`Hardware::CoffeeMachine::controller`. Thus, if other files refer to a whole,
declare one usage of it: `part sw { ... }`, `part machine : CoffeeMachine` or
`action beverage : MakeBeverage`.

**Names** (§8.2.2.1.2).

- A name in single quotes can contain all characters: `'Brew unit'`.
- A name without quotes cannot be one of the 128 reserved words of SysML v2, such
  as `frame`, `state`, `item`, `flow`, `message` and `out`.
- A short name, `part def <BU> 'Brew unit';`, and an `alias` are other names for
  the same element.
- Do not give a top-level package the name of a library package, such as
  `UseCases`, `Requirements` or `Views`. It hides the library package.

**Types** (§8.3). The type of a part or an actor is a part, item, interface,
connection or allocation definition. Other types, such as an action, attribute or
port definition, are errors. The type of a port, an action or a use case is a
definition of the same kind.

**Comments** (§8.2.2.4). `// ...` and `//* ... */` are notes that tools do not
keep. `doc /* ... */`, `/* ... */` and `comment about x /* ... */` are part of the
model. Write a `doc` in the body of an element to tell what it is.

## Views

A `view` (§7.26) is one diagram. Its type is a view definition from
`StandardViewDefinitions`, it exposes what to show, and its name is the heading.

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
| logical | `GeneralView` | the `action def` of each function tree |
| logical | `StateTransitionView` | a `state def`, or a state in one |
| implementation | `GeneralView` | the packages of software, one for each layer |
| physical | `InterconnectionView` | the `part` usage of the product |
| deployment | `GeneralView` | the package of allocations |
| process | `SequenceView` | the `occurrence def` of the scenario |
| requirements | `GridView` | the package of requirements |

ortho does not draw other types of view, and gives the reason. The line `render
asTreeDiagram;` (§7.26.2) is optional, and does not change the diagram. Name each
view `'<Kind> view — <Name>'`.

### Levels

If a view exposes a part of what a different view of the same kind draws, it is a
level below that view. The view above draws that part closed. The closed box has a
mark, `Drone ›`, which is a link to the level below. The mark is the `<Name>` of
that view. `expose X::**;` draws all levels open.

| View | Expose the level | The view above draws |
|---|---|---|
| logical | `expose MakeBeverage::prepareWater;` | one box for the branch or the state |
| physical | `expose system::drone;`, with `::` and not `.` | the box with a list of its parts. A line to a port in it ends on its border, with the path `radio.rf`. |
| implementation | `expose Middleware;`, or a package in it, `expose Applications::Ordering;` | the package with a list of its members |

```sysml
package Applications {
    private import Platform::*;

    part def OrderFunction :> Lambda {
        ref part mail : SES;
    }
    part def OrderTable :> DynamoDB;
}

package Platform {
    part def Lambda;
    part def DynamoDB;
    part def SES;
}

view 'Implementation view — Shop' : StandardViewDefinitions::GeneralView {
    expose Applications;
    expose Platform;
}
view 'Implementation view — Applications' : StandardViewDefinitions::GeneralView {
    expose Applications;
}
```

## Use case view

Use cases are in §7.25.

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
| `use case name : Def;` | a «use case» box, `name : Def`. A `use case def` has a box only if no usage has it as type. |
| `subject name : System;` | a «subject» box above each of its use cases |
| `actor name : Type;` | a stick figure: on the left if it is in the `use case def` (primary), on the right if one use case adds it (secondary) |
| `include name;` | an «include» arrow down to that use case usage |
| `include use case name : Def;` | the same arrow, to a use case that it declares |

The subject is the first parameter of a use case. Thus, if a use case adds an
actor, write its `subject` again before the actor, as `descale` does.

The type of the subject is a part def of its own: the system as a black box. The
part def of the product specializes it: `part def CoffeeMachine :>
SystemUseCases::CoffeeMachine`.

## Logical view

Function trees are actions in actions (§7.17). A dependency with the tag
`#refinement` tells which use case a tree or a branch refines (§7.3).

```sysml
package SystemUseCases {
    use case def OperateMachine;
}

package Functions {
    private import StandardViewDefinitions::*;
    private import ModelingMetadata::*;

    action def MakeBeverage {
        action prepareWater {
            action pumpWater;
            action heatWater;
        }
        action serveBeverage;
    }
    action beverage : MakeBeverage;

    #refinement dependency MakeBeverage to SystemUseCases::OperateMachine;

    view 'Logical view' : GeneralView {
        expose MakeBeverage;
        expose SystemUseCases::OperateMachine;
    }
}
```

| You write | The view draws |
|---|---|
| `action def Name { ... }` in a package | the root of a tree |
| `action name;` in an action | a box below its parent, with a filled diamond at the parent |
| `action name : Def;` in a package | nothing. A `perform` chain starts from this usage. |
| `expose SystemUseCases::Name;` in the view | the use case above the trees. This is optional. |
| `#refinement dependency Tree to SystemUseCases::Name;` | a dashed arrow up to the use case, if the view exposes it |

If a tree refines a use case definition, it refines all use cases of that type. An
included use case must have its own refinement.

**State machines** (§7.17, §8.2.3.18). Put the `state def` in the same package as
the trees. A state runs a function. A transition accepts a signal, and does not
tell who sends it. Name the view `'States — <Name>'`.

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
| `state name;` or `state name { ... }` | a «state» box. A state that contains states is open around them. |
| `entry; then name;` | a filled dot, with an arrow to the first state |
| `entry X;`, `do X;` or `exit X;` in a state | `do X` in the *state actions* compartment |
| `transition first a accept S if g do e then b;` | an arrow from `a` to `b` with the label `S[g] / e`. Each part is optional. `accept after 5 [s]` has the label `after 5 [s]`. |
| `accept S then b;` or `then b;` after a state | the same arrow, from that state |
| `then done;` | an arrow to a bullseye: the machine or the state is done |

## Implementation view

Each layer is a top-level package (§7.5, §7.11), and the view exposes each of them.

```sysml
package Functions {
    action def MakeBeverage {
        action extractShot;
        action sequenceRecipe;
    }
    action beverage : MakeBeverage;
}

package Apis {
    private import ScalarValues::*;
    private import ISQ::*;

    item def DoseSetting {
        attribute dose : MassValue;
    }

    port def BrewApi {
        in item dose : DoseSetting;
        out attribute shotPoured : Boolean;
    }
}

package Application {
    private import Control::*;

    part def RecipeEngine {
        perform Functions::beverage.sequenceRecipe;
        port brew : ~Apis::BrewApi;
    }
}

package Control {
    part def BrewController {
        perform Functions::beverage.extractShot;
        port brew : Apis::BrewApi;
    }
}

view 'Implementation view' : StandardViewDefinitions::GeneralView {
    expose Application;
    expose Control;
}
```

| You write | The view draws |
|---|---|
| `package Name { ... }` that the view exposes | a box, with its packages in it |
| `part def Name;` in a package | a module in its package |
| `part def Name :> Base;` | a module with the heading `Name :> Base` |
| `private import Pkg::*;` | a dashed «import» arrow to `Pkg` |
| `perform Functions::use.branch.leaf;` in a module | a line in its *perform actions* compartment |
| `port api : SomeApi;` in a module | a line in its *ports* compartment: an API that it offers. `~SomeApi` is an API that it needs. |
| `port def`, a package-level `part`, or a package without parts | nothing |

**Stacks.** If the packages are a stack of layers, ortho draws them as bands, in the
sequence of their imports. An import to the next layer goes straight down. An import
that goes past a layer is on the right side, and an import back up is on the left
side. Packages that do not make a stack are boxes in rows.

**APIs** (§7.12). An API is a port. Its definition tells what goes `in`, `out` or
`inout`. The module that needs the API declares the port with `~`, which reverses
the directions (§7.12.3). If modules publish and subscribe, the port definition is
the topic. Keep the APIs in their own package. If an `item def` goes through an
API, a message in the process view can carry it.

**Services from a vendor.** Declare them in a package, as `Platform` does in
[Levels](#levels), because ortho does not know them. Use `:>` for a module that is
built on a service, and `ref part` for a service that it only uses.

## Physical view

The product is parts in parts, with ports, connections and flows (§7.11–§7.14,
§7.16).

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
| `part name : Def [n];` | a box, `name : Def [n]`, with the parts of `Def` in it |
| `port name : PortDef;` | a port on the edge of the box. `~PortDef` receives what `PortDef` sends. |
| `connect a.p to b.q;` | a line between the two ports or parts |
| `interface : Def connect a.p to b.q;`, or a `connection` with a type | the same line, with the label `: Def` |
| `flow of Item from a.p.item to b.q.item;` | an arrowhead on the line between the ports, with the label `Item`. If there is no `of`, the label is the name of the flow. If no `connect` joins the ports, the flow has its own line. |
| `of hot : Item` or `of :> items` in a `flow` or a `message` | the type `Item`, or `:> items` if there is no type |
| `perform Functions::use.branch.leaf;` in a part or its definition | a line in its *perform actions* compartment |
| `interface def`, `port def`, `attribute name : Type = value;` | nothing |

ortho also draws what a part inherits. The ends of a flow name what flows,
`tank.waterOut.water` (§7.16.2), or only the ports, `tank.waterOut`. A port without
a flow can be empty: `port def MountPort;`.

## Deployment view

Declare one usage of each module in `part sw`, and allocate it to a hardware usage
(§7.15).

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

Each `allocate` draws the host as a box, with `allocated sw::recipeEngine` in its
*relationships* compartment (§8.2.3.5). The name of an `allocation` is not drawn.
The view shows only the name of the software usage. Thus, give it the name of its
module. A module that a different module contains runs on the same host.

## Process view

One scenario is an `occurrence def` with messages (§7.9, §7.16).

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
| `part name : Def;` or `part name;` | a lifeline, if a message names it, in the sequence of the messages |
| `message name from a to b;` | an arrow from `a` to `b`. The ends are parts, or `event occurrence`s on them. |
| `message name of Payload from a to b;` | the same arrow, with the label `name of Payload` |
| `item def Payload;`, `then` | nothing |

## Realization

A module or a part names the functions that it does, with `perform` (§7.17.6), in
its own body. The chain starts at the usage of the tree: `perform
beverage.prepareWater.heatWater;`. If it performs a function, it also performs the
functions below. Use `allocate` only for software on hardware and for requirements.

`exhibit state machineStates : MachineStates;` names the state machine that a part
or a module runs.

If the model has a use case view, only a tree that refines a use case must be
performed.

## Requirements

ortho writes a `GridView` of requirements as a Markdown table, not as a diagram
(§7.21, §9.2.20).

```sysml
package SystemRequirements {
    private import ModelingMetadata::*;
    private import StandardViewDefinitions::*;
    private import ISQ::*;
    private import SI::*;

    requirement def TimeLimit {
        attribute actual : DurationValue;
        attribute limit : DurationValue;
        require constraint { actual <= limit }
    }

    requirement <'REQ-1'> 'Espresso time' {
        doc /* While the machine is in standby, when the user chooses an espresso,
             * the machine shall deliver it within 60 s. */
        @Rationale { text = "Users do not wait longer than one minute."; }

        requirement <'REQ-1.1'> 'Heat-up time' : TimeLimit {
            doc /* The machine shall heat its water from 20 °C to 92 °C within 30 s. */
            @StatusInfo { status = StatusKind::tbr; }
            attribute start : CelsiusTemperatureValue;
            assume constraint { start == 20 ['°C'] }
            attribute :>> limit = 30 [s];
        }
    }

    requirement <'REQ-2'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
        attribute capacity : VolumeValue;
        require constraint { capacity >= 1.5 [L] }
    }

    view 'Requirements — Coffee Machine' : GridView {
        doc /* What the coffee machine shall do. */
        expose SystemRequirements;
    }
}

package Hardware {
    private import SystemRequirements::*;
    private import ISQ::*;
    private import SI::*;

    part def Thermoblock;
    part def WaterTank {
        attribute volume : VolumeValue = 1.9 [L];
    }
    part def CoffeeMachine {
        part thermoblock : Thermoblock;
        part tank : WaterTank;
        satisfy 'Espresso time';
        satisfy 'Water capacity' { attribute :>> capacity = tank.volume; }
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
| `view 'Name' : GridView { doc /* ... */ expose Pkg; }` | the heading, the introduction, and the requirements in `Pkg` |
| `requirement <'REQ-1'> 'Name' { ... }` | a heading and a box, with the ID, the statement, the rationale and the status |
| `doc /* ... */` | the statement. A second `doc` or an empty line starts a paragraph. |
| `@Rationale { text = "..."; }` | the rationale |
| `@StatusInfo { status = StatusKind::tbr; }` | the status: `tbd`, `tbr`, `tbc`, `open`, `done` or `closed`. The open ones are also in a list at the top. |
| a `requirement` in a `requirement` | a heading one level below |
| a `package` in the exposed package | a section, with its `doc` and its own traceability table |
| `satisfy name;` in a part def, or `satisfy name by part;` | *Satisfied by*, and if the values meet the constraints |
| `allocate name to water.tank;` | *Allocated to*, with the type of the part |
| `verify name;` in the `objective` of a `verification def` | *Verified by*, with the `@VerificationMethod` |
| `#derivation connection { ... }` | *Derived from* |
| `subject`, `attribute`, `assume constraint`, `require constraint` | a second table, with a column for each |
| `requirement <'REQ-1'> 'Name' : Def { ... }` | *Defined by*, with what `Def` declares |

`Rationale` and `StatusInfo` are from `ModelingMetadata`. `verification def` and its
methods (`inspect`, `analyze`, `demo` and `test`) are from `VerificationCases`. A
case can have a list of methods.

**Satisfy.** The part def of the system satisfies the requirements of the system. A
part satisfies only requirements that are derived for it, because `satisfy` makes
the part the subject of the requirement (§8.4.17.3). A `satisfy` also satisfies the
requirements in that requirement, which have the same subject if they declare none
(§7.21.2). In a model of software only, define the system in
its own package, which no view exposes, as the web shop example does.

**Check the values.** Give the attributes of the requirement their values in the
braces of the `satisfy` (§7.21.4). ortho then calculates the constraints. The table
shows *met, 1.9 L ≥ 1.5 L*, or *not met*, or the value that is missing. A constraint
applies only if the `assume` constraints are true. In the braces, a name that the
requirement has is the name in the requirement. ortho does not follow a value
through the subject, `machine.width`.

**Allocate.** An `allocate` tells which part or module is responsible for a
requirement (§7.15). It does not tell that the part satisfies the requirement. For
a module, allocate to its usage in `part sw`.

**Verify.** Put the cases in their own package. A `verify` does not verify the
requirements in that requirement. It makes the subject of the case the subject of
the requirement (§7.24.2). Thus, for a requirement of a part, name the part: `verify
'Heater power' { subject :>> thermoblock = machine.heater; }`.

**Derive.** A derivation has one original requirement and one or more derived ones.
Put the derived requirements in a package in the exposed package.

```sysml
package Derivations {
    private import RequirementDerivation::*;

    requirement <'REQ-1'> 'Espresso time';
    requirement <'PART-1'> 'Heater power';

    #derivation connection {
        end #original ::> 'Espresso time';
        end #derive ::> 'Heater power';
    }
}
```

## Parsed, not drawn

All other definitions and usages, such as calculations and metadata, load, but no
view draws them. ortho checks their names and units.

## The standard library

ortho knows the names in the library, but does not load it. If you use a name from
a package that you did not import, the error tells you what to import. ortho does
not report a feature that it does not know in an element of the library, such as
`SpatialItems::SpatialItem`.

**Units.** ortho knows the units in `SI` and `USCustomaryUnits`, and the dimension
of each quantity in `ISQ`. It gives a warning if the unit of a value has the wrong
dimension. It also gives one if you compare, add or subtract values of two
dimensions. A number without a unit has no dimension.

You can write a unit that is made of other units: `5 [N*m]` or `90 [km/h]`. The
library has only some units with a prefix: it has `kW`, but not `kHz` or `ms`.
Declare the others one time, in a package that the other packages import:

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

`ortho check` gives each problem a level and a code:

- **error:** SysML v2 does not permit it. ortho draws nothing.
- **warning:** the model is correct SysML v2, but it is not complete, or two views
  do not agree. ortho gives a warning about two views only if the model has both.
- **note:** a remark about a diagram. The check passes.

Use the code in scripts, not the message. The last column has the name of the rule
in OMG's pilot implementation, which `--format json` gives as `"rule"`.

| Code | Level | What it means | Standard's rule |
|---|---|---|---|
| `syntax` | error | The text is not correct SysML v2. | |
| `unresolved-name` | error | ortho cannot find a name (KerML §8.2.3.5). Frequently, its package is [not imported](#the-standard-library). | |
| `feature-through-owner` | error | A name goes to a feature through a definition, `A::B::c`. Start at a [usage](#rules-for-every-file) and use dots. | |
| `part-type` | error | The type of a part or an actor is not a part definition. | `validatePartUsagePartDefinition` |
| `perform-target` | error | `perform` names something that is not an action. | `validatePerformActionUsageReference` |
| `satisfy-target` | error | `satisfy` names something that is not a requirement. | `validateSatisfyRequirementUsageReference` |
| `verify-target` | error | `verify` names something that is not a requirement. | |
| `subject-first` | error | A use case declares an actor before its [subject](#use-case-view). | `validateCaseDefinitionSubjectParameterPosition`, `validateCaseUsageSubjectParameterPosition` |
| `derivation-end-not-requirement` | error | An end of a derivation is not a requirement. | |
| `derivation-one-original` | error | A derivation does not have exactly one original requirement. | |
| `derivation-none-derived` | error | A derivation has no derived requirement. | |
| `derivation-original-derived` | error | The original requirement of a derivation is also a derived one. | `originalNotDerived` |
| `view-file-taken` | error | Two views have the same file name. | |
| `library-package-name` | warning | A top-level package has the name of a library package, and hides it. | |
| `duplicate-requirement-id` | warning | Two requirements in the tables have the same [ID](VIEWS.md#requirements). | |
| `requirement-without-id` | warning | A requirement in a table has no [ID](VIEWS.md#requirements). | |
| `unrefined-use-case` | warning | No function [refines](#logical-view) a use case. | |
| `unrefined-function-tree` | warning | A logical view shows use cases, and a tree that [refines](#logical-view) none. | |
| `unperformed-function` | warning | No part or module [performs](#realization) a function at the bottom of a tree. | |
| `unhosted-software` | warning | No deployment view [allocates](#deployment-view) a usage in `part sw`. | |
| `allocated-module-not-drawn` | warning | A [deployment](#deployment-view) allocates software that is not a module in the implementation view. | |
| `allocated-part-not-drawn` | warning | A [deployment](#deployment-view) allocates to a host that is not in the physical view. | |
| `unsatisfied-requirement` | warning | Nothing [satisfies](#requirements) a requirement. | |
| `unverified-requirement` | warning | The model has verification cases, but none [verifies](#requirements) a requirement. | |
| `satisfier-not-subject` | warning | A part [satisfies](#requirements) a requirement that has a different subject, such as the system. | |
| `wrong-unit` | warning | A value has a [unit](#the-standard-library) of the wrong dimension or no unit, or an expression mixes two dimensions. | |
| `requirement-not-met` | warning | The values in a `satisfy` do not meet the [constraints](#requirements). | |
| `view-too-big` | note | The names in a view are too small to read on landscape A4. [Divide it](VIEWS.md#levels-and-layers). | |
| `view-kind-not-drawn` | note | ortho does not draw this type of [view](#views). | |
