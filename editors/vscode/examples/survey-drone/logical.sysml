// Logical view: what the system does, independent of what does it.
package Functions {
    doc /* A capability tree. Every function appears exactly once and has exactly
         * one parent. No airframe, computer, sensor or program is named here. */
    private import StandardViewDefinitions::*;
    private import Views::*;
    private import ModelingMetadata::*;

    // Six capabilities, in the order a mapping job meets them: the mission is
    // planned, flown and sensed, the map is produced, and supervision and the
    // vehicle's energy serve them all.
    action def MapGroundArea {

        action planMission {
            action defineArea;
            action setConstraints;
            action planFlightLines;
            action checkMission;
        }

        // Control functions: the migratory ones. Each of these was a person's
        // job before it was software: a navigator with a chart, a pilot holding
        // the lines, a spotter watching for wires. The first four are guidance,
        // what makes the drone autonomous: it takes off, follows its waypoints,
        // returns and lands on its own. Navigation and control serve them.
        action flyMission {
            action takeOff;
            action followWaypoints;
            action returnToLaunch;
            action land;
            action navigate;
            action control;
            action avoidObstacles;
            action keepOutOfZones;
        }

        action acquireSensorData {
            action captureImages;
            action scanTerrain;
            action georeferenceData;
            action recordSensorData;
            action transferSensorData;
        }

        // What turns a mission's data into the map: reconstructing the ground in
        // 3D, knowing what stands on it, and laying both out in layers.
        action produceMap {
            action reconstructScene;
            action recognizeObjects;
            action buildMapLayers;
            action deliverMap;
        }

        action superviseMission {
            action presentProgress;
            action exchangeTelemetry;
            action monitorHealth;
            action recordFlight;
        }

        // Energy functions: medium-bound, and staying that way.
        action operateVehicle {
            action supplyPower;
            action produceThrust;
        }
    }

    // One performance of the tree. A `perform` chain has to start at a usage,
    // so the parts and modules that realize a function point into this one.
    action mapping : MapGroundArea;

    // What the operator and the analyst ask for, in more detail: the whole job by
    // the whole tree, and each use case it includes by the capabilities that
    // detail it.
    #refinement dependency MapGroundArea to SystemUseCases::mapArea;
    #refinement dependency MapGroundArea::planMission to SystemUseCases::planMission;
    #refinement dependency MapGroundArea::flyMission to SystemUseCases::flyMission;
    #refinement dependency MapGroundArea::acquireSensorData to SystemUseCases::flyMission;
    #refinement dependency MapGroundArea::superviseMission to SystemUseCases::flyMission;
    #refinement dependency MapGroundArea::operateVehicle to SystemUseCases::flyMission;
    #refinement dependency MapGroundArea::produceMap to SystemUseCases::produceMap;

    // The whole tree in one view: at six capabilities and some thirty functions it
    // fits its page, so it needs no levels.
    view 'Logical view — Survey Drone' : GeneralView {
        expose MapGroundArea;
        render asTreeDiagram;
    }
}
