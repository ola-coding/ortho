// Implementation view: the software that realizes the control functions.
//
// A stack of four layers, each a package of its own, and the APIs between them
// another: the application, the control it drives, the platform both stand on,
// and the operating systems under that. Which board runs what is
// deployment.sysml's business, not this file's.

package Apis {
    doc /* What the modules offer each other. A module that offers an API
         * declares a port of that type; a module that needs it declares the
         * same type conjugated, `~RecipeApi`, so the two ends mirror each other. */
    private import ScalarValues::*;
    private import ISQ::*;

    // What crosses the APIs. process.sysml sends the same items.
    item def BeverageRecipe {
        attribute beverage : String;
    }
    item def TempSetpoint {
        attribute temperature : CelsiusTemperatureValue;
    }
    item def DoseSetting {
        attribute dose : MassValue;
    }
    item def MilkSetting {
        attribute frothTime : DurationValue;
    }

    port def RecipeApi {
        in item recipe : BeverageRecipe;
        out attribute ready : Boolean;
    }

    port def TemperatureApi {
        in item setpoint : TempSetpoint;
        out attribute atSetpoint : Boolean;
    }

    port def BrewApi {
        in item dose : DoseSetting;
        out attribute shotPoured : Boolean;
    }

    port def MilkApi {
        in item milk : MilkSetting;
        out attribute frothed : Boolean;
    }

    // --- the platform and the operating systems ----------------------------
    port def ScreenApi {
        out attribute touched : String;
        in attribute screen : String;
    }

    port def DeviceApi {
        out attribute reading : Real;
        in attribute command : Real;
    }

    port def LinkApi {
        inout attribute packet : String;
    }

    port def PosixApi {
        inout attribute call : String;
    }
}

package Application {
    doc /* Decides what beverage to make. Depends on the layers below, never the
         * other way round: on the control, and on the platform for its screens and
         * its link, past the control. */
    private import Functions::*;
    private import SystemRequirements::*;
    private import Control;
    private import Platform;

    part def UiApp {
        doc /* The screens the user picks a beverage on, and the order it sends. */
        perform beverage.controlMachine.selectBeverage;
        satisfy 'Choice of beverage';

        port recipe : ~Apis::RecipeApi;
        port screen : ~Apis::ScreenApi;
        port link : ~Apis::LinkApi;
    }

    part def RecipeEngine {
        doc /* Offers one API and drives three: the whole of the machine's
             * control is this module calling those. */
        perform beverage.controlMachine.sequenceRecipe;
        satisfy 'Freshly ground coffee';

        port recipe : Apis::RecipeApi;
        port temperature : ~Apis::TemperatureApi;
        port brew : ~Apis::BrewApi;
        port milk : ~Apis::MilkApi;
        port link : ~Apis::LinkApi;
    }
}

package Control {
    doc /* Drives one device each, through its driver. */
    private import Functions::*;
    private import SystemRequirements::*;
    private import Platform;

    part def TemperatureController {
        perform beverage.controlMachine.regulateTemperature;
        satisfy 'Espresso time'.'Brew temperature';
        satisfy 'Safety'.'Dry-run cut-off';

        port temperature : Apis::TemperatureApi;
        port devices : ~Apis::DeviceApi;
    }

    part def BrewController {
        doc /* Doses, tamps and extracts, and keeps the brew group shut while it
             * is under pressure. */
        perform beverage.prepareCoffee.extractShot;
        satisfy 'Dose range';
        satisfy 'Safety'.'Brew group interlock';

        port brew : Apis::BrewApi;
        port devices : ~Apis::DeviceApi;
    }

    part def MilkController {
        perform beverage.prepareMilk.frothMilk;

        port milk : Apis::MilkApi;
        port devices : ~Apis::DeviceApi;
    }
}

package Platform {
    doc /* What the application and the control stand on: the screen, the
         * devices, and the line between two processors. */
    private import OperatingSystems;

    part def UiToolkit {
        doc /* Qt Quick: draws the screens, and reads the touches on them. */
        port screen : Apis::ScreenApi;
        port posix : ~Apis::PosixApi;
    }

    part def DeviceDrivers {
        doc /* The heater's, the pump's, the grinder's, the brew unit's and the
             * steam valve's drivers, and the temperature and flow sensors'. */
        port devices : Apis::DeviceApi;
        port posix : ~Apis::PosixApi;
    }

    part def SerialLink {
        doc /* Requests and replies over a serial line: carries the recipe API
             * between two programs, wherever each of them runs. */
        port link : Apis::LinkApi;
        port posix : ~Apis::PosixApi;
    }
}

package OperatingSystems {
    doc /* Every operating system the machine's processors need, in one place;
         * which one runs on which is chosen in deployment.sysml. Each offers
         * POSIX, for the platform to stand on. */

    part def RealTimeOs {
        doc /* Zephyr: a real-time OS for microcontrollers, with a POSIX layer. */
        port posix : Apis::PosixApi;
    }

    part def EmbeddedLinux {
        doc /* A Linux built with Yocto, with graphics and touch drivers. */
        port posix : Apis::PosixApi;
    }
}

// The stack, the top level; each layer is detailed one level down in a view of
// its own.
view 'Implementation view — Coffee Machine' : StandardViewDefinitions::GeneralView {
    expose Application;
    expose Control;
    expose Platform;
    expose OperatingSystems;
}
view 'Implementation view — Application' : StandardViewDefinitions::GeneralView {
    expose Application;
}
view 'Implementation view — Control' : StandardViewDefinitions::GeneralView {
    expose Control;
}
view 'Implementation view — Platform' : StandardViewDefinitions::GeneralView {
    expose Platform;
}
view 'Implementation view — Operating systems' : StandardViewDefinitions::GeneralView {
    expose OperatingSystems;
}
