<!-- Copied from ortho's ai/MISTAKES.md by `cargo xtask vscode-grammar`. -->

# Mistakes to avoid

Mistakes agents make in SysML v2 models that ortho draws, each with the wrong
shape, what `ortho check` prints for it after the file and line, its code in
brackets, and the right shape. Where ortho prints
nothing, the model loads but says something other than what was meant: look
for these yourself. The rules behind them are on
[LANGUAGE.md](LANGUAGE.md) and [VIEWS.md](VIEWS.md). A test checks that
every wrong shape draws the message shown, and every right shape loads with no
error or warning.

## SysML v1 habits

### A block

SysML v2 has no blocks or stereotypes (§7.6): a kind of part is a `part def`.

```sysml wrong
package Hardware {
    block def Engine;
}
```

ortho prints: `Expected ';', '{' or '}' but found 'def'. [syntax]`

```sysml
package Hardware {
    part def Engine;
}
```

### A stereotype in a comment

A `«subsystem»` in a `doc` is text no tool can find the subsystems by. Say
what the element is with its definition, and describe it in the `doc`.

```sysml wrong
package Hardware {
    part def Engine {
        doc /* «subsystem» */
    }
}
```

ortho prints nothing.

```sysml
package Hardware {
    part def Subsystem;
    part def Engine :> Subsystem {
        doc /* Turns fuel into torque for the drivetrain. */
    }
}
```

## Names and imports

### A reserved word as a name

SysML v2 reserves 128 words, even those ortho does not draw (§8.2.2.1.2).

```sysml wrong
package Hardware {
    part def Frame;
    part def Drone {
        part frame : Frame;
    }
}
```

ortho prints: `Expected ';' or '{' but found 'frame'. [syntax]`

```sysml
package Hardware {
    part def Frame;
    part def Drone {
        part airframe : Frame;
    }
}
```

### An import with no visibility

An import states its visibility (§7.5.3).

```sysml wrong
package Hardware {
    import ScalarValues::*;
    part def Tank {
        attribute full : Boolean;
    }
}
```

ortho prints: `Expected a declaration or an expression but found 'import'. [syntax]`

```sysml
package Hardware {
    private import ScalarValues::*;
    part def Tank {
        attribute full : Boolean;
    }
}
```

### A library name with no import

`Real`, `VolumeValue`, `GeneralView` and units such as `L` are the standard
library's, and each needs its package imported.

```sysml wrong
package Hardware {
    part def Tank {
        attribute level : Real;
    }
}
```

ortho prints: `Could not resolve reference to Definition named 'Real'. The standard library has it: private import ScalarValues::*; [unresolved-name]`

```sysml
package Hardware {
    private import ScalarValues::*;
    part def Tank {
        attribute level : Real;
    }
}
```

### A package named after the standard library's

```sysml wrong
package Requirements {
    part def Drone;
}
```

ortho prints: `Package 'Requirements' has the name of a standard library package and hides it, and other tools may find the library's instead. Rename it. [library-package-name]`

```sysml
package DroneRequirements {
    part def Drone;
}
```

### A unit in a name

A unit in a name tells a reader what a value with its unit tells a tool.

```sysml wrong
package Hardware {
    private import ScalarValues::*;

    part def Tank {
        attribute capacity_l : Real = 1.9;
    }
}
```

ortho prints nothing.

```sysml
package Hardware {
    private import ISQ::*;
    private import SI::*;

    part def Tank {
        attribute capacity : VolumeValue = 1.9 [L];
    }
}
```

### A value with no unit

A number with no unit is of no dimension: a quantity's value needs a unit of
the quantity's dimension.

```sysml wrong
package Hardware {
    private import ISQ::*;
    private import SI::*;

    part def Tank {
        attribute capacity : VolumeValue = 1.9;
    }
}
```

ortho prints: `'capacity' is typed by VolumeValue, but 1.9 has no unit. Give it one typed by VolumeUnit, such as mL, L or m^3. [wrong-unit]`

```sysml
package Hardware {
    private import ISQ::*;
    private import SI::*;

    part def Tank {
        attribute capacity : VolumeValue = 1.9 [L];
    }
}
```

## Typing and references

### A part typed by an action

What a part does is a function it performs, not its type (§8.3).

```sysml wrong
package Machine {
    action def Brew;

    part def CoffeeMachine {
        part controller : Brew;
    }
}
```

ortho prints: `'Brew' is an action definition. A part is typed by a part definition. [part-type]`

```sysml
package Machine {
    action def Brew;
    action brew : Brew;

    part def Board {
        perform brew;
    }

    part def CoffeeMachine {
        part controller : Board;
    }
}
```

### A chain through a definition

A feature chain starts at a usage and continues with dots (§7.6.6), so the
file that holds a tree declares one usage of it for others to start from.

```sysml wrong
package Functions {
    action def MakeBeverage {
        action prepareWater {
            action heatWater;
        }
    }
}

package Hardware {
    part def Thermoblock {
        perform Functions::MakeBeverage::prepareWater.heatWater;
    }
}
```

ortho prints: `'Functions::MakeBeverage::prepareWater' names a feature through its owner. Start at a usage and continue with dots. [feature-through-owner]`

```sysml
package Functions {
    action def MakeBeverage {
        action prepareWater {
            action heatWater;
        }
    }
    action beverage : MakeBeverage;
}

package Hardware {
    part def Thermoblock {
        perform Functions::beverage.prepareWater.heatWater;
    }
}
```

### Software allocated by its definition

`allocate` joins usages (§7.15): one usage of each module, in the tree of
deployable software, to the part that runs it.

```sysml wrong
package Application {
    part def RecipeEngine;
}

package Hardware {
    part def Board;
    part def Machine {
        part controller : Board;
    }
    part machine : Machine;
}

package Deployment {
    private import Application::*;
    private import Hardware::*;

    allocate RecipeEngine to machine.controller;
}
```

ortho prints: `Could not resolve reference to Feature named 'RecipeEngine'. [unresolved-name]`

```sysml
package Application {
    part def RecipeEngine;
}

package Hardware {
    part def Board;
    part def Machine {
        part controller : Board;
    }
    part machine : Machine;
}

package Deployment {
    private import Application::*;
    private import Hardware::*;

    part sw {
        part recipeEngine : RecipeEngine;
    }

    allocate sw.recipeEngine to machine.controller;
}
```

## Use cases

### Including a use case definition

`include` names a use case usage, never a definition (§7.25).

```sysml wrong
package SystemUseCases {
    part def CoffeeMachine;
    part def Operator;

    use case def OperateMachine {
        subject machine : CoffeeMachine;
        actor operator : Operator;
    }

    use case def MakeEspresso;

    use case makeCappuccino : OperateMachine {
        include MakeEspresso;
    }
}
```

ortho prints: `Could not resolve reference to Feature named 'MakeEspresso'. [unresolved-name]`

```sysml
package SystemUseCases {
    part def CoffeeMachine;
    part def Operator;

    use case def OperateMachine {
        subject machine : CoffeeMachine;
        actor operator : Operator;
    }

    use case makeEspresso : OperateMachine;

    use case makeCappuccino : OperateMachine {
        include makeEspresso;
    }
}
```

### An actor before the subject

The subject is a use case's first parameter (§7.25).

```sysml wrong
package SystemUseCases {
    part def CoffeeMachine;
    part def Operator;
    part def Technician;

    use case def OperateMachine {
        subject machine : CoffeeMachine;
        actor operator : Operator;
    }

    use case descale : OperateMachine {
        actor technician : Technician;
        subject machine;
    }
}
```

ortho prints: `Declare the subject of 'descale' before its actors: the subject is a use case's first parameter. [subject-first]`

```sysml
package SystemUseCases {
    part def CoffeeMachine;
    part def Operator;
    part def Technician;

    use case def OperateMachine {
        subject machine : CoffeeMachine;
        actor operator : Operator;
    }

    use case descale : OperateMachine {
        subject machine;
        actor technician : Technician;
    }
}
```

## Functions and their realization

### A function named after what performs it

A function named after a part or a program says how, and is wrong once the
design changes. Name it with a verb and what it acts on.

```sysml wrong
package Functions {
    action def MakeBeverage {
        action pumpController;
        action thermoblock;
    }
}
```

ortho prints nothing.

```sysml
package Functions {
    action def MakeBeverage {
        action pumpWater;
        action heatWater;
    }
}
```

### A function allocated instead of performed

A part or module realizes a function with `perform` (§7.17.6); `allocate`
maps software onto hardware.

```sysml wrong
package Functions {
    private import StandardViewDefinitions::*;

    action def MakeBeverage {
        action heatWater;
    }
    action beverage : MakeBeverage;

    view 'Logical view' : GeneralView {
        expose MakeBeverage;
    }
}

package Hardware {
    private import StandardViewDefinitions::*;

    part def Thermoblock;
    part def Machine {
        part thermoblock : Thermoblock;
    }
    part machine : Machine;

    view 'Physical view' : InterconnectionView {
        expose machine;
    }
}

package Deployment {
    private import Functions::*;
    private import Hardware::*;

    allocate beverage.heatWater to machine.thermoblock;
}
```

ortho prints: `No part or module of the implementation or physical view performs 'heatWater'. Perform it, or a function above it, in the one that realizes it. [unperformed-function]`

```sysml
package Functions {
    private import StandardViewDefinitions::*;

    action def MakeBeverage {
        action heatWater;
    }
    action beverage : MakeBeverage;

    view 'Logical view' : GeneralView {
        expose MakeBeverage;
    }
}

package Hardware {
    private import StandardViewDefinitions::*;
    private import Functions::*;

    part def Thermoblock {
        perform beverage.heatWater;
    }
    part def Machine {
        part thermoblock : Thermoblock;
    }
    part machine : Machine;

    view 'Physical view' : InterconnectionView {
        expose machine;
    }
}
```

## Requirements

### A requirement that names what meets it

A requirement is stated of the system as a black box; the part says what it
meets, with `satisfy`.

```sysml wrong
package SystemRequirements {
    requirement <'REQ-1'> 'Water capacity' {
        doc /* The water tank shall hold at least 1.5 L. */
    }
}
```

ortho prints nothing.

```sysml
package SystemRequirements {
    requirement <'REQ-1'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
    }
}
```

### A requirement named like code

A requirement's name is its title in the document: plain words, in single
quotes, starting with a capital.

```sysml wrong
package SystemRequirements {
    requirement <'REQ-1'> waterCapacity {
        doc /* The machine shall hold at least 1.5 L of water. */
    }
}
```

ortho prints nothing.

```sysml
package SystemRequirements {
    requirement <'REQ-1'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
    }
}
```

### A requirement with must or should

With *should* or *may* a requirement is a wish, and with *must* or *will* each
reader decides whether it binds: it says *shall*.

```sysml wrong
package SystemRequirements {
    requirement <'REQ-1'> 'Water capacity' {
        doc /* The machine must hold at least 1.5 L of water. */
    }
}
```

ortho prints nothing.

```sysml
package SystemRequirements {
    requirement <'REQ-1'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
    }
}
```

### A condition at the end

EARS puts what a requirement depends on first, *When*, *While*, *Where* or
*If … then*; at the end, a condition is easily missed or read as belonging to
only part of it.

```sysml wrong
package SystemRequirements {
    requirement <'REQ-1'> 'Dry-run cut-off' {
        doc /* The machine shall switch the heater off within 2 s when no water
             * flows through it. */
    }
}
```

ortho prints nothing.

```sysml
package SystemRequirements {
    requirement <'REQ-1'> 'Dry-run cut-off' {
        doc /* If no water flows through the heater, then the machine shall
             * switch the heater off within 2 s. */
    }
}
```

### An ID in the statement

A requirement's ID is its short name, in angle brackets (§7.21); in its
statement or its name it is only text.

```sysml wrong
package SystemRequirements {
    private import StandardViewDefinitions::*;

    requirement 'Water capacity' {
        doc /* REQ-1: The machine shall hold at least 1.5 L of water. */
    }

    view 'Requirements' : GridView {
        expose SystemRequirements;
    }
}
```

ortho prints: `'Water capacity' has no ID for the table of requirements to list it by. Give it one as its short name, as in requirement <'REQ-1'> 'Water capacity'. [requirement-without-id]`

```sysml
package SystemRequirements {
    private import StandardViewDefinitions::*;

    requirement <'REQ-1'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
    }

    view 'Requirements' : GridView {
        expose SystemRequirements;
    }
}
```

### A function satisfied instead of performed

A part performs a function, what the system does, and satisfies a
requirement, what it shall do, and how well.

```sysml wrong
package Functions {
    action def MakeBeverage {
        action heatWater;
    }
    action beverage : MakeBeverage;
}

package Hardware {
    private import Functions::*;

    part def Thermoblock {
        satisfy beverage.heatWater;
    }
}
```

ortho prints: `'beverage.heatWater' is not a requirement, so it cannot be satisfied. [satisfy-target]`

```sysml
package Functions {
    action def MakeBeverage {
        action heatWater;
    }
    action beverage : MakeBeverage;
}

package Hardware {
    private import Functions::*;

    part def Thermoblock {
        perform beverage.heatWater;
    }
}
```

### A part satisfying the machine's requirement

A `satisfy` makes its part the requirement's subject, so a requirement whose
subject is the machine is satisfied by the machine. A part meets its share
through a requirement derived for it.

```sysml wrong
package SystemUseCases {
    part def CoffeeMachine;
}

package SystemRequirements {
    private import SystemUseCases::CoffeeMachine;

    requirement <'REQ-5'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
        subject machine : CoffeeMachine;
    }
}

package Hardware {
    private import SystemRequirements::*;

    part def WaterTank {
        satisfy 'Water capacity';
    }
    part def CoffeeMachine :> SystemUseCases::CoffeeMachine {
        part tank : WaterTank;
    }
}
```

ortho prints: `'WaterTank' satisfies 'Water capacity', whose subject is a CoffeeMachine, which 'WaterTank' is not: a satisfy makes its satisfier the requirement's subject. Satisfy it in CoffeeMachine, or in what specializes it, and give 'WaterTank' a requirement derived from it to satisfy. [satisfier-not-subject]`

```sysml
package SystemUseCases {
    part def CoffeeMachine;
}

package SystemRequirements {
    private import SystemUseCases::CoffeeMachine;

    requirement <'REQ-5'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
        subject machine : CoffeeMachine;
    }
}

package Hardware {
    private import SystemRequirements::*;

    part def WaterTank;
    part def CoffeeMachine :> SystemUseCases::CoffeeMachine {
        part tank : WaterTank;
        satisfy 'Water capacity';
    }
}
```

### A requirement's value given as itself

In a `satisfy`'s braces, a name the requirement has is the requirement's own, so
`width = width` gives its width as itself, and nothing is checked. Name the
part's attribute by another name, or by its path, `tank.volume`.

```sysml wrong
package Cabinet {
    private import ISQ::*;
    private import SI::*;

    requirement <'REQ-10'> 'Machine width' {
        doc /* The machine shall be at most 300 mm wide. */
        attribute width : LengthValue;
        require constraint { width <= 300 [mm] }
    }
    part def Machine {
        attribute width : LengthValue = 280 [mm];
        satisfy 'Machine width' { attribute :>> width = width; }
    }
}
```

ortho prints nothing.

```sysml
package Cabinet {
    private import ISQ::*;
    private import SI::*;

    requirement <'REQ-10'> 'Machine width' {
        doc /* The machine shall be at most 300 mm wide. */
        attribute width : LengthValue;
        require constraint { width <= 300 [mm] }
    }
    part def Machine {
        attribute bodyWidth : LengthValue = 280 [mm];
        satisfy 'Machine width' { attribute :>> width = bodyWidth; }
    }
}
```

## Levels and layers

### One package around all the software

Everything the implementation view draws is software, so a `Software`
package only draws a frame around the layers, which then cannot stack. Make
each layer a package of its own, and expose each.

```sysml wrong
package Software {
    package Application {
        part def RecipeEngine;
    }
    package Control {
        part def BrewController;
    }
}

view 'Implementation view' : StandardViewDefinitions::GeneralView {
    expose Software;
}
```

ortho prints nothing.

```sysml
package Application {
    part def RecipeEngine;
}

package Control {
    part def BrewController;
}

view 'Implementation view' : StandardViewDefinitions::GeneralView {
    expose Application;
    expose Control;
}
```

### A layer that imports from the one above

Layers depend downwards. A lower layer that also imports from the one above
ties the two into one; it offers an API that the upper one needs instead.

```sysml wrong
package Application {
    private import Control::*;

    part def RecipeEngine {
        ref part controller : BrewController;
    }
}

package Control {
    private import Application::*;

    part def BrewController {
        ref part engine : RecipeEngine;
    }
}
```

ortho prints nothing.

```sysml
package Apis {
    port def BrewApi;
}

package Application {
    private import Control::*;

    part def RecipeEngine {
        ref part controller : BrewController;
        port brew : ~Apis::BrewApi;
    }
}

package Control {
    part def BrewController {
        port brew : Apis::BrewApi;
    }
}
```

### A level exposed through a feature chain

`expose` takes a qualified name (§7.26.2), so a part one level down is
exposed by its path through `::`, not through dots.

```sysml wrong
package Hardware {
    private import StandardViewDefinitions::*;

    part def Drone;
    part def SurveySystem {
        part drone : Drone;
    }
    part system : SurveySystem;

    view 'Physical view — Survey System' : InterconnectionView {
        expose system;
    }
    view 'Physical view — Drone' : InterconnectionView {
        expose system.drone;
    }
}
```

ortho prints: `Expected ';' or '{' but found '.'. [syntax]`

```sysml
package Hardware {
    private import StandardViewDefinitions::*;

    part def Drone;
    part def SurveySystem {
        part drone : Drone;
    }
    part system : SurveySystem;

    view 'Physical view — Survey System' : InterconnectionView {
        expose system;
    }
    view 'Physical view — Drone' : InterconnectionView {
        expose system::drone;
    }
}
```

### A level drawn from a second usage

A second usage is another drone: the system's view draws its own drone open,
and the drone's view one no other view holds, so neither is a level of the
other. Expose the part the system holds.

```sysml wrong
package Hardware {
    private import StandardViewDefinitions::*;

    part def Radio;
    part def Drone {
        part radio : Radio;
    }
    part def SurveySystem {
        part drone : Drone;
    }
    part system : SurveySystem;
    part drone : Drone;

    view 'Physical view — Survey System' : InterconnectionView {
        expose system;
    }
    view 'Physical view — Drone' : InterconnectionView {
        expose drone;
    }
}
```

ortho prints nothing.

```sysml
package Hardware {
    private import StandardViewDefinitions::*;

    part def Radio;
    part def Drone {
        part radio : Radio;
    }
    part def SurveySystem {
        part drone : Drone;
    }
    part system : SurveySystem;

    view 'Physical view — Survey System' : InterconnectionView {
        expose system;
    }
    view 'Physical view — Drone' : InterconnectionView {
        expose system::drone;
    }
}
```
