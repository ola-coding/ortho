<!-- Copied from ortho's ai/MISTAKES.md by `cargo xtask vscode-grammar`. -->

# Mistakes to avoid

This page shows mistakes that `ortho check` does not report, or whose message
does not show the correction. Each has the wrong text, what ortho prints, and
the correct text. If ortho prints nothing, look for the mistake yourself. The
rules are in [LANGUAGE.md](LANGUAGE.md) and [VIEWS.md](VIEWS.md).

## Syntax and names

### A block

SysML v2 has no blocks. Use a `part def`.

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

### A reserved word as a name

SysML v2 reserves 128 words, such as `frame`. Use a different name.

```sysml wrong
package Hardware {
    part def Drone {
        part frame;
    }
}
```

ortho prints: `Expected ';' or '{' but found 'frame'. [syntax]`

```sysml
package Hardware {
    part def Drone {
        part airframe;
    }
}
```

### An import with no visibility

```sysml wrong
package Hardware {
    import ScalarValues::*;
}
```

ortho prints: `Expected a declaration or an expression but found 'import'. [syntax]`

```sysml
package Hardware {
    private import ScalarValues::*;
}
```

### A definition where a usage is necessary

`allocate`, `perform` and `include` refer to usages, not to definitions.
Declare a usage, and refer to it.

```sysml wrong
package Deployment {
    part def RecipeEngine;
    part def Board;
    part controller : Board;

    allocate RecipeEngine to controller;
}
```

ortho prints: `Could not resolve reference to Feature named 'RecipeEngine'. [unresolved-name]`

```sysml
package Deployment {
    part def RecipeEngine;
    part def Board;
    part controller : Board;
    part sw {
        part recipeEngine : RecipeEngine;
    }

    allocate sw.recipeEngine to controller;
}
```

### A stereotype in a comment

No tool can find the subsystems from a comment. Use a definition.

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
    part def Engine :> Subsystem;
}
```

### A unit in a name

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

## Use cases and functions

### A step as a use case, and equipment as an actor

To charge the hearing aid is a step, and the charger wants no result.

```sysml wrong
package SystemUseCases {
    part def HearingAid;
    part def Wearer;
    part def Charger;

    use case def WearTask {
        subject aid : HearingAid;
        actor wearer : Wearer;
    }

    use case useHearingAid : WearTask {
        include chargeAid;
        include switchOnAid;
    }
    use case chargeAid : WearTask {
        subject aid;
        actor charger : Charger;
    }
    use case switchOnAid : WearTask;
}
```

ortho prints nothing.

```sysml
package SystemUseCases {
    part def HearingAid;
    part def Wearer;

    use case def WearTask {
        subject aid : HearingAid;
        actor wearer : Wearer;
    }

    use case followConversation : WearTask {
        doc /* The wearer understands speech in background noise. */
    }
}
```

### Functions that tell the design

Here the branches are technologies, and one function is the name of a part.

```sysml wrong
package Functions {
    action def CompensateHearingLoss {
        action software {
            action reduceNoise;
            action calculateGain;
        }
        action electronics {
            action microphone;
            action amplifySound;
        }
    }
}
```

ortho prints nothing.

```sysml
package Functions {
    action def CompensateHearingLoss {
        action acquireSound {
            action captureSound;
            action reduceNoise;
        }
        action reproduceSound {
            action calculateGain;
            action amplifySound;
        }
    }
}
```

### One function in two trees

Make one tree for all use cases. Each function has one place in it.

```sysml wrong
package Functions {
    action def FollowConversation {
        action captureSound;
        action amplifySound;
    }
    action def FitToWearer {
        action measureHearingThreshold;
        action amplifySound;
    }
}
```

ortho prints nothing.

```sysml
package SystemUseCases {
    use case def FollowConversation;
    use case def FitToWearer;
}

package Functions {
    private import ModelingMetadata::*;

    action def CompensateHearingLoss {
        action adjustGain {
            action measureHearingThreshold;
            action calculateGain;
        }
        action reproduceSound {
            action captureSound;
            action amplifySound;
        }
    }

    #refinement dependency CompensateHearingLoss to SystemUseCases::FollowConversation;
    #refinement dependency CompensateHearingLoss::adjustGain to SystemUseCases::FitToWearer;
}
```

### Everyday words, and two terms for one thing

*Sound* and *audio* are one thing here. The other names are not technical terms.

```sysml wrong
package Functions {
    action def CompensateHearingLoss {
        action pickUpSound;
        action cleanAudio;
        action tellWearer;
    }
}
```

ortho prints nothing.

```sysml
package Functions {
    action def CompensateHearingLoss {
        action captureSound;
        action filterSound;
        action indicateStatus;
    }
}
```

## Requirements

### Incorrect text in a requirement

These requirements name a part, use *must*, have the condition last, or have a
name that looks like code.

```sysml wrong
package SystemRequirements {
    requirement <'REQ-1'> waterCapacity {
        doc /* The water tank must hold at least 1.5 L. */
    }
    requirement <'REQ-2'> 'Dry-run protection' {
        doc /* The machine shall stop the pump within 2 s if no water flows. */
    }
}
```

ortho prints nothing.

```sysml
package SystemRequirements {
    requirement <'REQ-1'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
    }
    requirement <'REQ-2'> 'Dry-run protection' {
        doc /* If no water flows, then the machine shall stop the pump within 2 s. */
    }
}
```

### A value that refers to itself

In the braces of a `satisfy`, `width` is the attribute of the requirement. Thus,
`width = width` checks nothing. Use a different name or a path, `tank.volume`.

```sysml wrong
package Cabinet {
    private import ISQ::*;
    private import SI::*;

    requirement <'REQ-10'> 'Machine width' {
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

The layers cannot stack in a `Software` package. Expose each layer.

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

### A layer that imports from the layer above

The lower layer offers an API, and the upper layer needs it.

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
    part def RecipeEngine {
        port brew : ~Apis::BrewApi;
    }
}

package Control {
    part def BrewController {
        port brew : Apis::BrewApi;
    }
}
```

### A level with a feature chain

`expose` takes a qualified name (§7.26.2). Use `::`, not a dot.

```sysml wrong
package Hardware {
    part def Drone;
    part def SurveySystem {
        part drone : Drone;
    }
    part system : SurveySystem;

    view 'Physical view — Drone' : StandardViewDefinitions::InterconnectionView {
        expose system.drone;
    }
}
```

ortho prints: `Expected ';' or '{' but found '.'. [syntax]`

```sysml
package Hardware {
    part def Drone;
    part def SurveySystem {
        part drone : Drone;
    }
    part system : SurveySystem;

    view 'Physical view — Drone' : StandardViewDefinitions::InterconnectionView {
        expose system::drone;
    }
}
```

### A level from a second usage

The second usage is a different drone. Thus, the view is not a level of the
system. Expose the drone in the system.

```sysml wrong
package Hardware {
    part def Drone;
    part def SurveySystem {
        part drone : Drone;
    }
    part system : SurveySystem;
    part drone : Drone;

    view 'Physical view — Survey System' : StandardViewDefinitions::InterconnectionView {
        expose system;
    }
    view 'Physical view — Drone' : StandardViewDefinitions::InterconnectionView {
        expose drone;
    }
}
```

ortho prints nothing.

```sysml
package Hardware {
    part def Drone;
    part def SurveySystem {
        part drone : Drone;
    }
    part system : SurveySystem;

    view 'Physical view — Survey System' : StandardViewDefinitions::InterconnectionView {
        expose system;
    }
    view 'Physical view — Drone' : StandardViewDefinitions::InterconnectionView {
        expose system::drone;
    }
}
```
