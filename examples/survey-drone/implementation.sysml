// Implementation view: the software, as modules and their dependencies.
//
// A stack of four layers, each using only the one below it: the services the
// system is built for, on middleware they talk, store and compute through, on a
// hardware abstraction that hides the boards, the devices and the operating
// systems from the layers above, on the operating systems. Nothing here says
// which computer runs what: that is a deployment decision, in deployment.sysml.
// A module is written once, wherever it may come to run.

package Apis {
    doc /* What the modules offer each other, and what crosses. A module that
         * offers an API declares a port of that type; one that needs it declares
         * the same type conjugated, `~StorageApi`. The services publish and
         * subscribe through the message bus, so their APIs are topics, with a
         * publisher at one end and subscribers at the other. */
    private import ScalarValues::*;
    private import ISQ::*;

    // What crosses. process.sysml sends the same items.
    item def AreaPolygon;
    item def MissionConstraints;
    item def FlightLines;
    item def VehicleCommand;
    item def MissionProgress;
    item def ObstacleMap;
    item def PositionSetpoint;
    item def SensorReadings;
    item def RtcmCorrections;
    item def ActuatorOutputs;
    item def CameraTrigger;
    item def ImageFrame;
    item def LidarScan;
    item def GeoTag;
    item def SensorDataset;
    item def PointCloud;
    item def ClassifiedObjects;
    item def MapLayers;
    item def HealthReport;
    item def DeviceData;

    // --- topics, published and subscribed ----------------------------------
    // Planning: the area to cover, the lines that cover it, and the mission
    // checked against its constraints, with the commands that start it.
    port def AreaTopic {
        out item area : AreaPolygon;
        out item constraints : MissionConstraints;
    }

    port def FlightLinesTopic {
        out item lines : FlightLines;
    }

    port def MissionTopic {
        out item lines : FlightLines;
        out item constraints : MissionConstraints;
    }

    port def CommandTopic {
        out item command : VehicleCommand;
    }

    port def ProgressTopic {
        out item progress : MissionProgress;
    }

    port def ObstacleTopic {
        out item obstacles : ObstacleMap;
    }

    port def GeoTagTopic {
        out item tag : GeoTag;
    }

    port def HealthTopic {
        out item health : HealthReport;
    }

    // The flight control's: where the drone is, where it is to go next, and
    // whether it is about to leave its zones.
    port def StateTopic {
        out attribute attitude : AngularMeasureValue;
        out attribute altitude : LengthValue;
    }

    port def TargetTopic {
        out item setpoint : PositionSetpoint;
    }

    port def FenceTopic {
        out attribute breached : Boolean;
    }

    // A map's work, handed on from each stage to the next: the dataset to
    // reconstruct, its point cloud, the objects recognized in it, and the layers.
    port def MapJobTopic {
        out item dataset : SensorDataset;
        out item cloud : PointCloud;
        out item objects : ClassifiedObjects;
        out item layers : MapLayers;
    }

    // The devices, as topics: what each senses, and what it is told.
    port def SensorTopic {
        out item readings : SensorReadings;
    }

    port def CorrectionsTopic {
        out item corrections : RtcmCorrections;
    }

    port def ActuatorTopic {
        out item outputs : ActuatorOutputs;
    }

    port def CameraTopic {
        out item image : ImageFrame;
        in item trigger : CameraTrigger;
    }

    port def LidarTopic {
        out item scan : LidarScan;
        in attribute scanning : Boolean;
    }

    // --- what is stored, and read back -------------------------------------
    port def StorageApi {
        inout item dataset : SensorDataset;
        inout item cloud : PointCloud;
        inout item objects : ClassifiedObjects;
        inout item layers : MapLayers;
    }

    // --- computed on the GPU -----------------------------------------------
    port def ComputeApi {
        inout attribute network : String;
    }

    // --- hardware and operating systems ------------------------------------
    // Every driver offers the same interface, whatever its device.
    port def DeviceApi {
        out item reading : DeviceData;
        in item command : DeviceData;
    }

    port def GpuApi {
        inout attribute kernel : String;
    }

    port def OsApi {
        inout attribute call : String;
    }

    port def PosixApi {
        inout attribute call : String;
    }
}

package Services {
    doc /* What the system is built for, one package for each capability it
         * serves. */

    package MissionServices {
        doc /* Planning a mission with the operator, and following it. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Middleware;

        part def MissionPlanner {
            doc /* Takes the area to map and the mission's constraints from the
                 * operator, has flight lines planned over it, checks the plan
                 * against them, and starts the mission when the operator says
                 * so. */
            perform mapping.planMission.defineArea;
            perform mapping.planMission.setConstraints;
            perform mapping.planMission.checkMission;
            satisfy 'Mission planning';
            satisfy 'Mission planning'.'Mission constraints';

            port area : Apis::AreaTopic;
            port lines : ~Apis::FlightLinesTopic;
            port mission : Apis::MissionTopic;
            port command : Apis::CommandTopic;
        }

        part def FlightLinePlanner {
            doc /* Covers the area with flight lines, overlapping as the
                 * reconstruction needs. */
            perform mapping.planMission.planFlightLines;
            satisfy 'Mission planning'.'Image overlap';

            port area : ~Apis::AreaTopic;
            port lines : Apis::FlightLinesTopic;
        }

        part def OperatorConsole {
            doc /* Shows the operator where the drone is, and how much of the
                 * area it has mapped. */
            perform mapping.superviseMission.presentProgress;
            satisfy 'Progress display';

            port progress : ~Apis::ProgressTopic;
            port health : ~Apis::HealthTopic;
        }
    }

    package FlightServices {
        doc /* Flying the mission. The flight control is PX4; each comment names
             * the PX4 modules a module here stands for. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Middleware;

        // navigator, commander
        part def MissionExecutor {
            doc /* Flies the mission on its own: takes off, follows the waypoints,
                 * flies round an obstacle in its way, and returns and lands when
                 * the mission is done, it nears a keep-out zone, the link is lost
                 * or the battery runs low. */
            perform mapping.flyMission.takeOff;
            perform mapping.flyMission.followWaypoints;
            perform mapping.flyMission.returnToLaunch;
            perform mapping.flyMission.land;
            satisfy 'Autonomous flight';
            satisfy 'Safe flight'.'Obstacle avoidance';
            satisfy 'Safe flight'.'Lost link';
            satisfy 'Safe flight'.'Low battery';

            port mission : ~Apis::MissionTopic;
            port command : ~Apis::CommandTopic;
            port obstacles : ~Apis::ObstacleTopic;
            port target : Apis::TargetTopic;
            port progress : Apis::ProgressTopic;
            port vehicleState : ~Apis::StateTopic;
            port fence : ~Apis::FenceTopic;
            port health : ~Apis::HealthTopic;
        }

        // ekf2
        part def StateEstimator {
            perform mapping.flyMission.navigate;
            satisfy 'Autonomous flight'.'Track accuracy';

            port vehicleState : Apis::StateTopic;
            port sensors : ~Apis::SensorTopic;
        }

        // mc_pos_control, mc_att_control, mc_rate_control, control_allocator
        part def FlightControl {
            perform mapping.flyMission.control;
            satisfy 'Autonomous flight'.'Track accuracy';

            port target : ~Apis::TargetTopic;
            port vehicleState : ~Apis::StateTopic;
            port outputs : Apis::ActuatorTopic;
        }

        // navigator's geofence
        part def Geofence {
            perform mapping.flyMission.keepOutOfZones;
            satisfy 'Autonomous flight'.'Keep-out zones';

            port mission : ~Apis::MissionTopic;
            port vehicleState : ~Apis::StateTopic;
            port fence : Apis::FenceTopic;
        }

        part def ObstacleAvoidance {
            doc /* Detects obstacles in the camera's images and the LiDAR's scans
                 * with a neural network, and tells the mission executor where they
                 * are. */
            perform mapping.flyMission.avoidObstacles;
            satisfy 'Safe flight'.'Obstacle avoidance';

            port camera : ~Apis::CameraTopic;
            port lidar : ~Apis::LidarTopic;
            port obstacles : Apis::ObstacleTopic;
            port compute : ~Apis::ComputeApi;
        }
    }

    package SensingServices {
        doc /* Running the camera and the LiDAR, and recording what they see, each
             * sample where it was taken. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Middleware;

        part def CameraControl {
            doc /* Triggers the camera every few metres along a flight line, as
                 * often as the overlap calls for. */
            perform mapping.acquireSensorData.captureImages;
            satisfy 'Mission planning'.'Image overlap';

            port sensors : ~Apis::SensorTopic;
            port camera : ~Apis::CameraTopic;
        }

        part def LidarControl {
            doc /* Runs the LiDAR while the drone is on a flight line. */
            perform mapping.acquireSensorData.scanTerrain;

            port progress : ~Apis::ProgressTopic;
            port lidar : ~Apis::LidarTopic;
        }

        part def Georeferencer {
            doc /* Tags every image and scan with the position and attitude it was
                 * taken at, from the RTK fix. */
            perform mapping.acquireSensorData.georeferenceData;
            satisfy 'Layered 3D map'.'Map accuracy';

            port sensors : ~Apis::SensorTopic;
            port tag : Apis::GeoTagTopic;
        }

        part def DataRecorder {
            perform mapping.acquireSensorData.recordSensorData;

            port camera : ~Apis::CameraTopic;
            port lidar : ~Apis::LidarTopic;
            port tag : ~Apis::GeoTagTopic;
            port storage : ~Apis::StorageApi;
        }
    }

    package MappingServices {
        doc /* Turning a mission's sensor data into the layered 3D map. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Middleware;

        part def SceneReconstruction {
            doc /* Photogrammetry and LiDAR fused into one georeferenced point cloud,
                 * and a mesh over it. */
            perform mapping.produceMap.reconstructScene;
            satisfy 'Layered 3D map'.'Map accuracy';

            port job : ~Apis::MapJobTopic;
            port next : Apis::MapJobTopic;
            port storage : ~Apis::StorageApi;
            port compute : ~Apis::ComputeApi;
        }

        part def ObjectRecognition {
            doc /* Classifies the point cloud and the images: trees, water, roads and
                 * buildings. */
            perform mapping.produceMap.recognizeObjects;
            satisfy 'Layered 3D map'.'Object recognition';

            port job : ~Apis::MapJobTopic;
            port next : Apis::MapJobTopic;
            port storage : ~Apis::StorageApi;
            port compute : ~Apis::ComputeApi;
        }

        part def LayerBuilder {
            doc /* Lays the map out in layers: terrain, surface, orthophoto and
                 * objects. */
            perform mapping.produceMap.buildMapLayers;
            satisfy 'Layered 3D map';

            port job : ~Apis::MapJobTopic;
            port next : Apis::MapJobTopic;
            port storage : ~Apis::StorageApi;
        }

        part def MapServer {
            doc /* Has a map made from a mission's dataset when the analyst asks for
                 * one, and serves it, layer by layer, to the analyst and to GIS
                 * tools. */
            perform mapping.produceMap.deliverMap;

            port job : Apis::MapJobTopic;
            port result : ~Apis::MapJobTopic;
            port storage : ~Apis::StorageApi;
        }
    }

    package SupervisionServices {
        doc /* Keeping watch over the system, and keeping its record. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Middleware;

        part def HealthMonitor {
            doc /* Watches the battery, the sensors and the link to the ground, and
                 * reports when one fails or runs low. */
            perform mapping.superviseMission.monitorHealth;

            port sensors : ~Apis::SensorTopic;
            port health : Apis::HealthTopic;
        }

        part def FlightRecorder {
            perform mapping.superviseMission.recordFlight;
            satisfy 'Flight record';

            port health : ~Apis::HealthTopic;
            port progress : ~Apis::ProgressTopic;
            port storage : ~Apis::StorageApi;
        }
    }
}

package Middleware {
    doc /* What the services talk, store and compute through, wherever each of
         * them runs. No service reaches below it: a device is a topic, and the
         * GPU a runtime, here. */
    private import Functions::*;
    private import SystemRequirements::*;
    private import HardwareAbstraction;

    part def Zenoh {
        doc /* The middleware ROS 2 runs on with rmw_zenoh, and zenoh-pico for
             * microcontrollers, as PX4 bridges its topics with: carries every
             * topic between the services, across computers as within one. TLS
             * encrypts and authenticates whatever a radio or a public network
             * carries. */
        perform mapping.superviseMission.exchangeTelemetry;
        satisfy 'Link encryption';

        port os : ~Apis::OsApi;
    }

    part def ZenohStorage {
        doc /* Zenoh's storage, on a file system: keeps the sensor data and the
             * maps put under a mission's keys, and aligns with the storages on
             * other computers whenever a network reaches them, so a mission's
             * data finds its way to the map. */
        perform mapping.acquireSensorData.transferSensorData;

        port storage : Apis::StorageApi;
        port os : ~Apis::OsApi;
    }

    part def DeviceBridge {
        doc /* Puts the devices on the bus: what each driver reads becomes a topic,
             * and what a topic tells a device reaches its driver. The RTK base's
             * corrections, published as a topic, reach the drone's GNSS so. */
        port sensors : Apis::SensorTopic;
        port corrections : Apis::CorrectionsTopic;
        port correctionsIn : ~Apis::CorrectionsTopic;
        port outputs : ~Apis::ActuatorTopic;
        port camera : Apis::CameraTopic;
        port lidar : Apis::LidarTopic;
        port devices : ~Apis::DeviceApi;
    }

    part def GpuCompute {
        doc /* TensorRT and CUDA's libraries: run the services' neural networks and
             * point cloud processing on whatever GPU there is. */
        port compute : Apis::ComputeApi;
        port gpu : ~Apis::GpuApi;
    }
}

package HardwareAbstraction {
    doc /* What lets the layers above run on other boards, devices and operating
         * systems than those chosen today. */
    private import OperatingSystems;

    part def OsAbstraction {
        doc /* One interface to threads, timers, files and sockets, whichever
             * operating system is below: as PX4's platform layer gives. */
        port os : Apis::OsApi;
        port posix : ~Apis::PosixApi;
    }

    part def FlightDrivers {
        doc /* PX4's drivers: the inertial sensors, barometer, compass and GNSS,
             * the RTK corrections passed on to the GNSS, and the motor outputs. */
        port devices : Apis::DeviceApi;
        port os : ~Apis::OsApi;
    }

    part def CameraDriver {
        doc /* The mapping camera's SDK: triggers it, and reads its images. */
        port devices : Apis::DeviceApi;
        port os : ~Apis::OsApi;
    }

    part def LidarDriver {
        doc /* The LiDAR vendor's SDK: starts and stops its scans, and reads its
             * points. */
        port devices : Apis::DeviceApi;
        port os : ~Apis::OsApi;
    }

    part def RtkBaseDriver {
        doc /* Reads the RTK base's corrections, in RTCM, from its serial port. */
        port devices : Apis::DeviceApi;
        port os : ~Apis::OsApi;
    }

    part def GpuDriver {
        doc /* CUDA's driver: the one interface to every NVIDIA GPU. */
        port gpu : Apis::GpuApi;
        port os : ~Apis::OsApi;
    }
}

package OperatingSystems {
    doc /* Every operating system the system's computers need, in one place; which
         * one runs on which computer is chosen in deployment.sysml. Each offers
         * POSIX, for the abstraction above to stand on. */

    part def RealTimeOs {
        doc /* NuttX: a real-time OS for 32-bit microcontrollers, the one PX4 runs
             * on. */
        port posix : Apis::PosixApi;
    }

    part def EmbeddedLinux {
        doc /* A Linux made for its board, such as NVIDIA's Jetson Linux, with the
             * board's GPU and camera drivers. */
        port posix : Apis::PosixApi;
    }

    part def DesktopLinux {
        doc /* Ubuntu Desktop, on long-term support: for a computer a person works
             * at. */
        port posix : Apis::PosixApi;
    }

    part def ServerLinux {
        doc /* Ubuntu Server, on long-term support: for a computer nobody sits at. */
        port posix : Apis::PosixApi;
    }
}

// The stack, the top level; each layer is detailed one level down in a view of
// its own, and each package of services one level further.
view 'Implementation view — Survey Drone' : StandardViewDefinitions::GeneralView {
    expose Services;
    expose Middleware;
    expose HardwareAbstraction;
    expose OperatingSystems;
}
view 'Implementation view — Services' : StandardViewDefinitions::GeneralView {
    expose Services;
}
view 'Implementation view — Middleware' : StandardViewDefinitions::GeneralView {
    expose Middleware;
}
view 'Implementation view — Hardware abstraction' : StandardViewDefinitions::GeneralView {
    expose HardwareAbstraction;
}
view 'Implementation view — Operating systems' : StandardViewDefinitions::GeneralView {
    expose OperatingSystems;
}
view 'Implementation view — Mission services' : StandardViewDefinitions::GeneralView {
    expose Services::MissionServices;
}
view 'Implementation view — Flight services' : StandardViewDefinitions::GeneralView {
    expose Services::FlightServices;
}
view 'Implementation view — Sensing services' : StandardViewDefinitions::GeneralView {
    expose Services::SensingServices;
}
view 'Implementation view — Mapping services' : StandardViewDefinitions::GeneralView {
    expose Services::MappingServices;
}
view 'Implementation view — Supervision services' : StandardViewDefinitions::GeneralView {
    expose Services::SupervisionServices;
}
