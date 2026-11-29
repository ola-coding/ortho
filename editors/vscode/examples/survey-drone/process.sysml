// Process view: four scenarios, the mission started and flown, the scene
// reconstructed, and the map laid out in layers.
package MissionScenarios {
    doc /* The lifelines are the operator, the analyst and the modules of
         * implementation.sysml; each message is an item one of their APIs carries.
         * Four scenarios side by side, each about one thing, rather than one too
         * long to read. */

    private import Apis::*;
    private import StandardViewDefinitions::*;

    occurrence def MissionStart {
        doc /* The operator plans the mission, the flight lines are planned to
             * cover the area, and once started the mission goes to the flight
             * control with its keep-out zones, which arms and takes off. */
        part operator : SystemUseCases::Operator;
        part planner : Services::MissionServices::MissionPlanner;
        part linePlanner : Services::MissionServices::FlightLinePlanner;
        part geofence : Services::FlightServices::Geofence;
        part executor : Services::FlightServices::MissionExecutor;
        part console : Services::MissionServices::OperatorConsole;

        // Planning.
        message defineArea from operator to planner;
        then message setConstraints from operator to planner;
        then message missionRequest of AreaPolygon from planner to linePlanner;
        then message planLines from linePlanner to linePlanner;
        then message flightLines of FlightLines from linePlanner to planner;
        then message checkMission from planner to planner;
        then message startMission from operator to planner;

        // Over Zenoh, as topics, straight to the flight control: the mission,
        // and the zones it keeps out of.
        then message mission of FlightLines from planner to executor;
        then message keepOutZones of MissionConstraints from planner to geofence;

        // Arm, then start: two commands, as on any PX4 vehicle.
        then message arm of VehicleCommand from planner to executor;
        then message start of VehicleCommand from planner to executor;
        then message takeOff from executor to executor;
        then message missionStarted of MissionProgress from executor to console;
    }

    occurrence def MissionFlight {
        doc /* The mission executor flies the flight lines, round an obstacle on
             * the way, while progress goes to the operator; then it returns and
             * lands. */
        part avoidance : Services::FlightServices::ObstacleAvoidance;
        part executor : Services::FlightServices::MissionExecutor;
        part control : Services::FlightServices::FlightControl;
        part console : Services::MissionServices::OperatorConsole;

        message flyFlightLines from executor to executor;
        then message nextWaypoint of PositionSetpoint from executor to control;
        then message obstacleAhead of ObstacleMap from avoidance to executor;
        then message flyRoundObstacle from executor to executor;
        then message detour of PositionSetpoint from executor to control;
        then message progress of MissionProgress from executor to console;
        then message returnToLaunch from executor to executor;
        then message launchPoint of PositionSetpoint from executor to control;
        then message missionDone of MissionProgress from executor to console;
    }

    occurrence def MapReconstruction {
        doc /* Once the mission's sensor data is stored, the analyst asks for a map,
             * and the ground is reconstructed from the data as a point cloud, which
             * is handed on to have its objects recognized. */
        part analyst : SystemUseCases::Analyst;
        part mapServer : Services::MappingServices::MapServer;
        part reconstruction : Services::MappingServices::SceneReconstruction;
        part store : Middleware::ZenohStorage;
        part recognition : Services::MappingServices::ObjectRecognition;

        message requestMap from analyst to mapServer;
        then message reconstruct of SensorDataset from mapServer to reconstruction;
        then message readDataset of SensorDataset from reconstruction to store;
        then message dataset of SensorDataset from store to reconstruction;
        then message buildPointCloud from reconstruction to reconstruction;
        then message storeCloud of PointCloud from reconstruction to store;
        then message recognize of PointCloud from reconstruction to recognition;
    }

    occurrence def MapLayout {
        doc /* The point cloud's objects are recognized, the map is laid out in
             * layers, and the analyst reviews what was recognized. */
        part recognition : Services::MappingServices::ObjectRecognition;
        part store : Middleware::ZenohStorage;
        part layers : Services::MappingServices::LayerBuilder;
        part mapServer : Services::MappingServices::MapServer;
        part analyst : SystemUseCases::Analyst;

        message readCloud of PointCloud from recognition to store;
        then message cloud of PointCloud from store to recognition;
        then message classifyObjects from recognition to recognition;
        then message storeObjects of ClassifiedObjects from recognition to store;
        then message buildLayers of ClassifiedObjects from recognition to layers;
        then message layOutLayers from layers to layers;
        then message storeLayers of MapLayers from layers to store;
        then message mapReady of MapLayers from layers to mapServer;
        then message showMap of MapLayers from mapServer to analyst;
        then message reviewObjects from analyst to mapServer;
    }

    view 'Process view — Mission start' : SequenceView {
        expose MissionStart;
    }
    view 'Process view — Mission flight' : SequenceView {
        expose MissionFlight;
    }
    view 'Process view — Scene reconstruction' : SequenceView {
        expose MapReconstruction;
    }
    view 'Process view — Map layers' : SequenceView {
        expose MapLayout;
    }
}
