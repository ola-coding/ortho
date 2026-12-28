// Physical view: the product itself, mechanics, electronics and cabling.
package Hardware {
    doc /* Topology only: which part connects, feeds or wires to which; never
         * where a part sits or how big it is. */

    // A part performs the functions it does itself, and satisfies the
    // requirements derived for it. The machine satisfies its own, since a
    // `satisfy` makes its part the requirement's subject, and allocates each to
    // the parts responsible. The control board performs through the software
    // deployed on it.
    private import Functions::*;
    private import SystemRequirements::*;
    private import ScalarValues::*;
    private import ISQ::*;
    private import SI::*;
    private import StandardViewDefinitions::*;

    // What flows through the ports. A port def says which way its item goes;
    // the receiving end is the same port conjugated, `~WaterPort`.
    item def Water;
    item def HotWater :> Water;
    item def Steam;
    item def CoffeeBeans;
    item def GroundCoffee;
    item def Milk;
    item def Beverage;
    item def ElectricPower;
    item def Command;
    item def Status;

    port def WaterPort { out item water : Water; }
    port def HotWaterPort { out item hotWater : HotWater; }
    port def SteamPort { out item steam : Steam; }
    port def BeansPort { out item beans : CoffeeBeans; }
    port def GroundsPort { out item grounds : GroundCoffee; }
    port def MilkPort { out item milk : Milk; }
    port def BeveragePort { out item beverage : Beverage; }
    port def PowerPort { out item power : ElectricPower; }
    port def ControlPort {
        out item command : Command;
        in item status : Status;
    }

    // A cable is a connection, so every control loom is an `interface` usage
    // typed by the contract it carries.
    interface def ControlLink {
        end controller : ControlPort;
        end device : ~ControlPort;
    }

    enum def BurrKind {
        conicalCeramic;
        flatSteel;
    }

    // --- water path --------------------------------------------------------
    part def WaterTank {
        perform beverage.prepareWater.storeWater;

        attribute capacity : VolumeValue = 1.9 [L];
        port waterOut : WaterPort;
    }

    part def WaterPump {
        perform beverage.prepareWater.pumpWater;
        satisfy 'Part requirements'::'Pump power';

        attribute maxPressure : PressureValue = 1.5E6 [Pa];
        port waterIn : ~WaterPort;
        port waterOut : WaterPort;
        port ctrlIn : ~ControlPort;
    }

    part def Thermoblock {
        perform beverage.prepareWater.heatWater;
        satisfy 'Part requirements'::'Heater power';

        attribute targetTemperature : CelsiusTemperatureValue = 92 ['°C'];
        port waterIn : ~WaterPort;
        port hotWaterOut : HotWaterPort;
        port steamOut : SteamPort;
        port ctrlIn : ~ControlPort;
    }

    // --- coffee path -------------------------------------------------------
    part def BeanHopper {
        perform beverage.prepareCoffee.storeBeans;

        attribute capacity : MassValue = 280 [g];
        port beansOut : BeansPort;
    }

    part def Grinder {
        perform beverage.prepareCoffee.grindBeans;
        satisfy 'Part requirements'::'Grind time';

        attribute burrs : BurrKind = BurrKind::conicalCeramic;
        port beansIn : ~BeansPort;
        port groundsOut : GroundsPort;
        port ctrlIn : ~ControlPort;
    }

    part def BrewUnit {
        doc /* The coffee leaves the machine here. */
        perform beverage.prepareCoffee.extractShot;

        attribute maxDose : MassValue = 16 [g];
        port waterIn : ~HotWaterPort;
        port groundsIn : ~GroundsPort;
        port coffeeOut : BeveragePort;
        port ctrlIn : ~ControlPort;
    }

    // --- milk --------------------------------------------------------------
    part def MilkTube {
        doc /* A tube the user drops into a milk carton. The carton is not part of
             * the machine, so the pickup end connects to nothing here: it is where
             * the product meets whatever the kitchen provides. */
        perform beverage.prepareMilk.drawMilk;

        port pickup : ~MilkPort;
        port milkOut : MilkPort;
    }

    part def SteamWand {
        doc /* Steam through the wand pulls milk up the tube; nothing pumps it.
             * The milk leaves the machine here. */
        perform beverage.prepareMilk.frothMilk;

        port steamIn : ~SteamPort;
        port milkIn : ~MilkPort;
        port milkOut : BeveragePort;
        port ctrlIn : ~ControlPort;
    }

    // --- electronics -------------------------------------------------------
    part def ControlBoard {
        doc /* A board with a dual-core microcontroller: drives the devices over
             * their looms, and talks to the touch panel over its own. */
        attribute mcuCores : Integer = 2;
        port powerIn : ~PowerPort;
        port uiLink : ControlPort;
        port waterCtrl : ControlPort;
        port coffeeCtrl : ControlPort;
        port milkCtrl : ControlPort;
    }

    part def TouchDisplay {
        doc /* A touch panel with a processor of its own, for the user interface. */
        perform beverage.controlMachine.selectBeverage;

        attribute diagonal : LengthValue = 109 [mm];
        port ctrlIn : ~ControlPort;
    }

    part def MainsSupply {
        perform beverage.supplyPower;

        port powerOut : PowerPort;
    }

    // --- subsystems --------------------------------------------------------
    // The machine in four: what makes hot water and steam, what grinds and brews,
    // what froths milk, and what powers and runs the rest. Each is opened up one
    // level down, in a view of its own.
    part def WaterSystem {
        part tank : WaterTank;
        part pump : WaterPump;
        part heater : Thermoblock;

        connect tank.waterOut to pump.waterIn;
        connect pump.waterOut to heater.waterIn;

        flow of Water from tank.waterOut.water to pump.waterIn.water;
        flow of Water from pump.waterOut.water to heater.waterIn.water;
    }

    part def CoffeeSystem {
        part hopper : BeanHopper;
        part grinder : Grinder;
        part brewUnit : BrewUnit;

        connect hopper.beansOut to grinder.beansIn;
        connect grinder.groundsOut to brewUnit.groundsIn;

        flow of CoffeeBeans from hopper.beansOut.beans to grinder.beansIn.beans;
        flow of GroundCoffee from grinder.groundsOut.grounds to brewUnit.groundsIn.grounds;
    }

    part def MilkSystem {
        part milkTube : MilkTube;
        part wand : SteamWand;

        connect milkTube.milkOut to wand.milkIn;

        flow of Milk from milkTube.milkOut.milk to wand.milkIn.milk;
    }

    part def Electronics {
        part psu : MainsSupply;
        part controller : ControlBoard;
        part display : TouchDisplay;

        connect psu.powerOut to controller.powerIn;
        interface : ControlLink connect controller.uiLink to display.ctrlIn;

        flow of ElectricPower from psu.powerOut.power to controller.powerIn.power;
    }

    // --- the machine -------------------------------------------------------
    // The machine as built: the subject of every use case, opened up.
    part def CoffeeMachine :> SystemUseCases::CoffeeMachine {
        // The machine's requirements, and with each those nested in it.
        satisfy 'Espresso time';
        satisfy 'Freshly ground coffee';
        satisfy 'Dose range';
        satisfy 'Milk from the carton';
        satisfy 'Water capacity' { attribute :>> capacity = water.tank.capacity; }
        satisfy 'Bean capacity' { attribute :>> capacity = coffee.hopper.capacity; }
        satisfy 'Choice of beverage' { attribute :>> diagonal = electronics.display.diagonal; }
        satisfy 'Safety';
        satisfy 'Mains power';
        satisfy 'Machine width' { attribute :>> width = bodyWidth; }

        // Which part is responsible for each of them; deployment.sysml says which
        // software is.
        allocate 'Espresso time'.'Heat-up time' to water.heater;
        allocate 'Espresso time'.'Brew pressure' to water.pump;
        allocate 'Freshly ground coffee' to coffee.grinder;
        allocate 'Dose range' to coffee.brewUnit;
        allocate 'Milk from the carton' to milk.milkTube;
        allocate 'Milk from the carton' to milk.wand;
        allocate 'Water capacity' to water.tank;
        allocate 'Bean capacity' to coffee.hopper;
        allocate 'Choice of beverage' to electronics.display;
        allocate 'Mains power' to electronics.psu;

        attribute bodyWidth : LengthValue = 280 [mm];
        exhibit state machineStates : MachineStates;

        part water : WaterSystem;
        part coffee : CoffeeSystem;
        part milk : MilkSystem;
        part electronics : Electronics;

        // Hot water to the brew unit, and steam to the wand
        connect water.heater.hotWaterOut to coffee.brewUnit.waterIn;
        connect water.heater.steamOut to milk.wand.steamIn;

        flow of HotWater from water.heater.hotWaterOut.hotWater to coffee.brewUnit.waterIn.hotWater;
        flow of Steam from water.heater.steamOut.steam to milk.wand.steamIn.steam;

        // Control looms from the board, each carrying the same contract
        interface : ControlLink connect electronics.controller.waterCtrl to water.pump.ctrlIn;
        interface : ControlLink connect electronics.controller.waterCtrl to water.heater.ctrlIn;
        interface : ControlLink connect electronics.controller.coffeeCtrl to coffee.grinder.ctrlIn;
        interface : ControlLink connect electronics.controller.coffeeCtrl to coffee.brewUnit.ctrlIn;
        interface : ControlLink connect electronics.controller.milkCtrl to milk.wand.ctrlIn;
    }

    // The machine itself, named once so deployment.sysml can allocate to the
    // boards inside it: a reference into a definition has to start at a usage.
    part machine : CoffeeMachine;

    // The machine, the top level; each subsystem is detailed one level down in a
    // view of its own.
    view 'Physical view — Coffee Machine' : InterconnectionView {
        expose machine;
    }
    view 'Physical view — Water system' : InterconnectionView {
        expose machine::water;
    }
    view 'Physical view — Coffee system' : InterconnectionView {
        expose machine::coffee;
    }
    view 'Physical view — Milk system' : InterconnectionView {
        expose machine::milk;
    }
    view 'Physical view — Electronics' : InterconnectionView {
        expose machine::electronics;
    }
}
