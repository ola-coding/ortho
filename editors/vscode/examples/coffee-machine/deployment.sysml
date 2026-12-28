// Deployment view: which processor runs which software, and which requirements the
// software is responsible for.
package Deployment {
    doc /* The mapping between the modules of implementation.sysml and the parts
         * of physical.sysml, so it is rendered together with both. */

    private import Hardware::*;
    private import SystemRequirements::*;
    private import StandardViewDefinitions::*;

    // The deployable software: for each processor, a part of its own holding a
    // usage of each module it runs, named after the module, from the operating
    // system up, for the allocations below to start from.
    part sw {
        part display {
            part embeddedLinux : OperatingSystems::EmbeddedLinux;
            part uiToolkit : Platform::UiToolkit;
            part serialLink : Platform::SerialLink;
            part uiApp : Application::UiApp;
        }
        part controller {
            part realTimeOs : OperatingSystems::RealTimeOs;
            part deviceDrivers : Platform::DeviceDrivers;
            part serialLink : Platform::SerialLink;
            part recipeEngine : Application::RecipeEngine;
            part temperatureController : Control::TemperatureController;
            part brewController : Control::BrewController;
            part milkController : Control::MilkController;
        }
    }

    // The panel runs its own UI, on embedded Linux, and reaches the board over the
    // serial line in its loom.
    allocate sw.display.embeddedLinux to machine.electronics.display;
    allocate sw.display.uiToolkit to machine.electronics.display;
    allocate sw.display.serialLink to machine.electronics.display;
    allocate sw.display.uiApp to machine.electronics.display;

    // One dual-core board carries the recipe and all three control programs, on a
    // real-time OS.
    allocate sw.controller.realTimeOs to machine.electronics.controller;
    allocate sw.controller.deviceDrivers to machine.electronics.controller;
    allocate sw.controller.serialLink to machine.electronics.controller;
    allocate sw.controller.recipeEngine to machine.electronics.controller;
    allocate sw.controller.temperatureController to machine.electronics.controller;
    allocate sw.controller.brewController to machine.electronics.controller;
    allocate sw.controller.milkController to machine.electronics.controller;

    // The machine's requirements a control program is responsible for, beside the
    // parts physical.sysml names. The table of requirements lists both; this
    // file's view does not draw them.
    allocate 'Espresso time'.'Brew temperature' to sw.controller.temperatureController;
    allocate 'Safety'.'Dry-run cut-off' to sw.controller.temperatureController;
    allocate 'Dose range' to sw.controller.brewController;

    view 'Deployment view — Coffee Machine' : GeneralView {
        expose Deployment;
    }
}
