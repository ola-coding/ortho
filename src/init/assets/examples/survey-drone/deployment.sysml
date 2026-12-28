// Deployment view: which computer runs which software, on which operating system,
// and which requirements the software is responsible for.
package Deployment {
    doc /* The mapping between the modules of implementation.sysml and the computers
         * of physical.sysml, so it is rendered together with both. Each computer
         * runs the operating system its level of compute calls for, and on it
         * the same stack as implementation.sysml's, from the operating system up. */

    private import Hardware::*;
    private import SystemRequirements::*;
    private import StandardViewDefinitions::*;

    // The deployable software, for the allocations below to start from: for each
    // computer, a part of its own holding a usage of each module it runs, named
    // after the module, layer by layer from the operating system up. A module that
    // runs on several computers has a usage on each. Every module appears
    // somewhere: one missing would be a program with nowhere to run.
    part sw {
        part fc {
            part realTimeOs : OperatingSystems::RealTimeOs;
            part osAbstraction : HardwareAbstraction::OsAbstraction;
            part flightDrivers : HardwareAbstraction::FlightDrivers;
            part zenoh : Middleware::Zenoh;
            part deviceBridge : Middleware::DeviceBridge;
            part missionExecutor : Services::FlightServices::MissionExecutor;
            part stateEstimator : Services::FlightServices::StateEstimator;
            part flightControl : Services::FlightServices::FlightControl;
            part geofence : Services::FlightServices::Geofence;
        }
        part companion {
            part embeddedLinux : OperatingSystems::EmbeddedLinux;
            part osAbstraction : HardwareAbstraction::OsAbstraction;
            part cameraDriver : HardwareAbstraction::CameraDriver;
            part lidarDriver : HardwareAbstraction::LidarDriver;
            part gpuDriver : HardwareAbstraction::GpuDriver;
            part zenoh : Middleware::Zenoh;
            part zenohStorage : Middleware::ZenohStorage;
            part deviceBridge : Middleware::DeviceBridge;
            part gpuCompute : Middleware::GpuCompute;
            part obstacleAvoidance : Services::FlightServices::ObstacleAvoidance;
            part cameraControl : Services::SensingServices::CameraControl;
            part lidarControl : Services::SensingServices::LidarControl;
            part georeferencer : Services::SensingServices::Georeferencer;
            part dataRecorder : Services::SensingServices::DataRecorder;
            part healthMonitor : Services::SupervisionServices::HealthMonitor;
            part flightRecorder : Services::SupervisionServices::FlightRecorder;
        }
        part gcs {
            part desktopLinux : OperatingSystems::DesktopLinux;
            part osAbstraction : HardwareAbstraction::OsAbstraction;
            part rtkBaseDriver : HardwareAbstraction::RtkBaseDriver;
            part zenoh : Middleware::Zenoh;
            part zenohStorage : Middleware::ZenohStorage;
            part deviceBridge : Middleware::DeviceBridge;
            part missionPlanner : Services::MissionServices::MissionPlanner;
            part flightLinePlanner : Services::MissionServices::FlightLinePlanner;
            part operatorConsole : Services::MissionServices::OperatorConsole;
        }
        part cloud {
            part serverLinux : OperatingSystems::ServerLinux;
            part osAbstraction : HardwareAbstraction::OsAbstraction;
            part gpuDriver : HardwareAbstraction::GpuDriver;
            part zenoh : Middleware::Zenoh;
            part zenohStorage : Middleware::ZenohStorage;
            part gpuCompute : Middleware::GpuCompute;
            part sceneReconstruction : Services::MappingServices::SceneReconstruction;
            part objectRecognition : Services::MappingServices::ObjectRecognition;
            part layerBuilder : Services::MappingServices::LayerBuilder;
            part mapServer : Services::MappingServices::MapServer;
        }
    }

    package Flight {
        doc /* The drone and its ground station, which every mission flies with. */

        // The flight controller, a constrained device: PX4 on NuttX, with the
        // computer to itself.
        allocate sw.fc.realTimeOs to system.drone.fc;
        allocate sw.fc.osAbstraction to system.drone.fc;
        allocate sw.fc.flightDrivers to system.drone.fc;
        allocate sw.fc.zenoh to system.drone.fc;
        allocate sw.fc.deviceBridge to system.drone.fc;
        allocate sw.fc.missionExecutor to system.drone.fc;
        allocate sw.fc.stateEstimator to system.drone.fc;
        allocate sw.fc.flightControl to system.drone.fc;
        allocate sw.fc.geofence to system.drone.fc;

        // The companion computer, a smart device: embedded Linux, and everything
        // that senses, records and avoids, close to the sensors and the GPU.
        allocate sw.companion.embeddedLinux to system.drone.companion;
        allocate sw.companion.osAbstraction to system.drone.companion;
        allocate sw.companion.cameraDriver to system.drone.companion;
        allocate sw.companion.lidarDriver to system.drone.companion;
        allocate sw.companion.gpuDriver to system.drone.companion;
        allocate sw.companion.zenoh to system.drone.companion;
        allocate sw.companion.zenohStorage to system.drone.companion;
        allocate sw.companion.deviceBridge to system.drone.companion;
        allocate sw.companion.gpuCompute to system.drone.companion;
        allocate sw.companion.obstacleAvoidance to system.drone.companion;
        allocate sw.companion.cameraControl to system.drone.companion;
        allocate sw.companion.lidarControl to system.drone.companion;
        allocate sw.companion.georeferencer to system.drone.companion;
        allocate sw.companion.dataRecorder to system.drone.companion;
        allocate sw.companion.healthMonitor to system.drone.companion;
        allocate sw.companion.flightRecorder to system.drone.companion;

        // The ground control station, a smart device too, on desktop Linux: the
        // operator plans and follows the mission on it, it passes the RTK base's
        // corrections on to the drone, and it holds the mission's data until a
        // network reaches the cloud.
        allocate sw.gcs.desktopLinux to system.ground.gcs;
        allocate sw.gcs.osAbstraction to system.ground.gcs;
        allocate sw.gcs.rtkBaseDriver to system.ground.gcs;
        allocate sw.gcs.zenoh to system.ground.gcs;
        allocate sw.gcs.zenohStorage to system.ground.gcs;
        allocate sw.gcs.deviceBridge to system.ground.gcs;
        allocate sw.gcs.missionPlanner to system.ground.gcs;
        allocate sw.gcs.flightLinePlanner to system.ground.gcs;
        allocate sw.gcs.operatorConsole to system.ground.gcs;
    }

    package MapProduction {
        doc /* The vendor's cloud, on server Linux: the map is produced there, from
             * the data the ground station hands it. */
        allocate sw.cloud.serverLinux to system.cloud;
        allocate sw.cloud.osAbstraction to system.cloud;
        allocate sw.cloud.gpuDriver to system.cloud;
        allocate sw.cloud.zenoh to system.cloud;
        allocate sw.cloud.zenohStorage to system.cloud;
        allocate sw.cloud.gpuCompute to system.cloud;
        allocate sw.cloud.sceneReconstruction to system.cloud;
        allocate sw.cloud.objectRecognition to system.cloud;
        allocate sw.cloud.layerBuilder to system.cloud;
        allocate sw.cloud.mapServer to system.cloud;
    }

    // The requirements a program is responsible for, beside the parts
    // physical.sysml names. The table of requirements lists both; this file's
    // view does not draw them.
    allocate 'Mission planning' to sw.gcs.missionPlanner;
    allocate 'Mission planning'.'Mission constraints' to sw.gcs.missionPlanner;
    allocate 'Mission planning'.'Image overlap' to sw.gcs.flightLinePlanner;
    allocate 'Mission planning'.'Image overlap' to sw.companion.cameraControl;
    allocate 'Progress display' to sw.gcs.operatorConsole;
    allocate 'Autonomous flight' to sw.fc.missionExecutor;
    allocate 'Autonomous flight'.'Track accuracy' to sw.fc.stateEstimator;
    allocate 'Autonomous flight'.'Track accuracy' to sw.fc.flightControl;
    allocate 'Autonomous flight'.'Keep-out zones' to sw.fc.geofence;
    allocate 'Safe flight'.'Obstacle avoidance' to sw.companion.obstacleAvoidance;
    allocate 'Safe flight'.'Obstacle avoidance' to sw.fc.missionExecutor;
    allocate 'Safe flight'.'Lost link' to sw.fc.missionExecutor;
    allocate 'Safe flight'.'Low battery' to sw.fc.missionExecutor;
    allocate 'Layered 3D map' to sw.cloud.layerBuilder;
    allocate 'Layered 3D map'.'Map accuracy' to sw.companion.georeferencer;
    allocate 'Layered 3D map'.'Map accuracy' to sw.cloud.sceneReconstruction;
    allocate 'Layered 3D map'.'Object recognition' to sw.cloud.objectRecognition;
    allocate 'Link encryption' to sw.companion.zenoh;
    allocate 'Link encryption' to sw.gcs.zenoh;
    allocate 'Flight record' to sw.companion.flightRecorder;

    view 'Deployment view — Survey Drone' : GeneralView {
        expose Flight;
        expose MapProduction;
    }
}
