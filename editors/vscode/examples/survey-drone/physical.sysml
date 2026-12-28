// Physical view: the hardware, from the drone's motors to the cloud the map is
// produced in.
package Hardware {
    doc /* Topology only: what feeds and wires to what. No geometry, no frame, no
         * placement on it. */

    // A part performs the functions it does itself, and the computers perform
    // through the software deployed on them. The system satisfies its
    // requirements, and allocates each to the parts responsible.
    private import Functions::*;
    private import SystemRequirements::*;
    private import ScalarValues::*;
    private import ISQ::*;
    private import SI::*;
    private import StandardViewDefinitions::*;

    // What flows through the ports. A port def says which way its item goes;
    // the receiving end is the same port conjugated, `~PowerPort`.
    item def ElectricPower;
    item def PhaseCurrent;
    item def Throttle;
    item def GnssFix;
    item def Corrections;
    item def ImageStream;
    item def PointStream;
    item def Command;
    item def Data;

    port def PowerPort { out item power : ElectricPower; }
    port def DrivePort { out item current : PhaseCurrent; }
    port def ThrottlePort { out item throttle : Throttle; }
    port def GnssPort { out item fix : GnssFix; }
    port def CorrectionsPort { out item corrections : Corrections; }
    // A sensor streams what it senses, and takes its commands on the same line.
    port def CameraPort {
        out item images : ImageStream;
        in item command : Command;
    }
    port def LidarPort {
        out item points : PointStream;
        in item command : Command;
    }
    port def DataPort { inout item data : Data; }
    port def RfPort {
        inout item data : Data;
        attribute band : FrequencyValue = 2.4E9 [Hz];
    }

    // The contract the air-to-ground link satisfies at both ends.
    interface def RadioLink {
        end air : RfPort;
        end ground : RfPort;
    }

    // --- the levels of compute ---------------------------------------------
    // After LF Edge's continuum of edge computing, simplified. Every computer
    // specializes one of them, and deployment.sysml chooses its operating system
    // by its level.
    part def ConstrainedDevice {
        doc /* A 32-bit microcontroller: kilobytes of memory and a real-time
             * kernel. */
    }
    part def SmartDevice {
        doc /* An x86, Jetson or Raspberry Pi class computer: gigabytes of memory, a
             * full operating system, often an accelerator. */
    }
    part def CloudService {
        doc /* Compute bought from a third-party cloud vendor, in the vendor's data
             * centre. */
    }

    // --- propulsion --------------------------------------------------------
    part def PropulsionUnit {
        doc /* A brushless motor and its propeller. */
        perform mapping.operateVehicle.produceThrust;

        port phases : ~DrivePort;
    }

    part def FourInOneEsc {
        doc /* One board drives all four motors, as on most quadcopters. */
        perform mapping.operateVehicle.produceThrust;

        port powerIn : ~PowerPort;
        port signalIn : ~ThrottlePort;
        port phasesOut : DrivePort;
    }

    // --- power -------------------------------------------------------------
    part def LiPoBattery {
        doc /* Feeds every consumer that needs a supply rail of its own. */
        perform mapping.operateVehicle.supplyPower;

        attribute cells : Integer = 6;
        attribute energy : EnergyValue = 488 ['W⋅h'];
        port powerOut : PowerPort;
    }

    // --- computers ---------------------------------------------------------
    part def FlightController :> ConstrainedDevice {
        doc /* A Pixhawk-standard flight controller for PX4: an STM32H7, with its
             * inertial sensors on board. Drives the motors, and talks to the
             * computer beside it. */
        port powerIn : ~PowerPort;
        port gnssIn : ~GnssPort;
        port correctionsOut : CorrectionsPort;
        port motorOut : ThrottlePort;
        port companion : DataPort;
    }

    part def CompanionComputer :> SmartDevice {
        doc /* An NVIDIA Jetson Orin NX: an Arm computer with a GPU for neural
             * networks, for everything above flying. */

        port powerIn : ~PowerPort;
        port cameraIn : ~CameraPort;
        port lidarIn : ~LidarPort;
        port autopilot : DataPort;
        port ethernet : DataPort;
    }

    part def GroundControlStation :> SmartDevice {
        doc /* A ruggedized x86 laptop, with Wi-Fi to reach the internet wherever a
             * network is in reach. */
        port radioLink : DataPort;
        port correctionsIn : ~CorrectionsPort;
        port wifi : DataPort;
    }

    part def CloudCompute :> CloudService {
        doc /* GPU instances and storage in a third-party vendor's cloud region,
             * where the map is produced. */
        port internet : DataPort;
    }

    // --- sensors -----------------------------------------------------------
    part def Camera {
        doc /* A 45 MP mapping camera with a global shutter. */
        perform mapping.acquireSensorData.captureImages;

        port imagesOut : CameraPort;
    }

    part def Lidar {
        doc /* A mapping LiDAR: sees the ground between the trees. */
        perform mapping.acquireSensorData.scanTerrain;

        port pointsOut : LidarPort;
    }

    part def RtkGnss {
        doc /* A multi-band GNSS receiver with RTK: centimetre positions, from the
             * base station's corrections. */
        perform mapping.flyMission.navigate;
        perform mapping.acquireSensorData.georeferenceData;

        port fixOut : GnssPort;
        // A second serial port, for the corrections alone.
        port correctionsIn : ~CorrectionsPort;
    }

    part def RtkBase {
        doc /* A GNSS receiver on a surveyed point, sending the corrections that make
             * RTK exact. */
        port correctionsOut : CorrectionsPort;
    }

    // --- radio link --------------------------------------------------------
    part def IpRadio {
        doc /* An IP radio: the same unit is fitted at both ends of the link. */
        perform mapping.superviseMission.exchangeTelemetry;

        port ethernet : DataPort;
        port rf : RfPort;
    }

    // --- assemblies --------------------------------------------------------
    part def SurveyDrone {
        // What it draws on average, mapping in wind with all its sensors on: an
        // estimate, until it is measured. The charge kept in reserve is what the
        // mission executor returns with.
        attribute averagePower : PowerValue = 600 [W];
        attribute reserve : Real = 0.2;
        attribute flightTime : DurationValue = (1 - reserve) * battery.energy / averagePower;

        part motors : PropulsionUnit [4];
        part esc : FourInOneEsc;
        part battery : LiPoBattery;
        part fc : FlightController;
        part companion : CompanionComputer;
        part camera : Camera;
        part lidar : Lidar;
        part gnss : RtkGnss;
        part radio : IpRadio;

        connect esc.phasesOut to motors.phases;
        connect battery.powerOut to esc.powerIn;
        connect battery.powerOut to fc.powerIn;
        connect battery.powerOut to companion.powerIn;
        connect fc.motorOut to esc.signalIn;
        connect gnss.fixOut to fc.gnssIn;
        connect fc.correctionsOut to gnss.correctionsIn;
        connect fc.companion to companion.autopilot;
        connect camera.imagesOut to companion.cameraIn;
        connect lidar.pointsOut to companion.lidarIn;
        connect companion.ethernet to radio.ethernet;

        // What passes one way through those connections. Data goes both ways,
        // so its lines carry no arrowhead.
        flow of PhaseCurrent from esc.phasesOut.current to motors.phases.current;
        flow of ElectricPower from battery.powerOut.power to esc.powerIn.power;
        flow of ElectricPower from battery.powerOut.power to fc.powerIn.power;
        flow of ElectricPower from battery.powerOut.power to companion.powerIn.power;
        flow of Throttle from fc.motorOut.throttle to esc.signalIn.throttle;
        flow of GnssFix from gnss.fixOut.fix to fc.gnssIn.fix;
        flow of Corrections from fc.correctionsOut.corrections to gnss.correctionsIn.corrections;
        flow of ImageStream from camera.imagesOut.images to companion.cameraIn.images;
        flow of PointStream from lidar.pointsOut.points to companion.lidarIn.points;
    }

    part def GroundStation {
        part gcs : GroundControlStation;
        part base : RtkBase;
        part radio : IpRadio;

        connect gcs.radioLink to radio.ethernet;
        connect base.correctionsOut to gcs.correctionsIn;

        flow of Corrections from base.correctionsOut.corrections to gcs.correctionsIn.corrections;
    }

    // The system as built: the subject of every use case, opened up. The ground
    // station reaches the vendor's cloud over Wi-Fi, whenever a network is in
    // reach, and hands it the mission's sensor data.
    part def SurveyDroneSystem :> SystemUseCases::SurveyDroneSystem {
        part drone : SurveyDrone;
        part ground : GroundStation;
        part cloud : CloudCompute;

        satisfy 'Mission planning';
        satisfy 'Progress display';
        satisfy 'Autonomous flight';
        satisfy 'Endurance' { attribute :>> flightTime = drone.flightTime; }
        satisfy 'Safe flight' {
            requirement :>> 'Low battery' { attribute :>> reserve = drone.reserve; }
        }
        satisfy 'Layered 3D map';
        satisfy 'Link range';
        satisfy 'Link encryption';
        satisfy 'Flight record';

        // Which part is responsible for each; deployment.sysml says which software is.
        allocate 'Autonomous flight'.'Track accuracy' to drone.gnss;
        allocate 'Endurance' to drone.battery;
        allocate 'Safe flight'.'Obstacle avoidance'.'Onboard detection' to drone.companion;
        allocate 'Layered 3D map'.'Map accuracy' to drone.gnss;
        allocate 'Link range' to drone.radio;
        allocate 'Link range' to ground.radio;

        interface : RadioLink connect drone.radio.rf to ground.radio.rf;
        connect ground.gcs.wifi to cloud.internet;
    }

    // The system itself, named once so deployment.sysml can allocate to the
    // computers inside it: a reference into a definition has to start at a usage.
    part system : SurveyDroneSystem;

    // The system, the top level; the drone and the ground station are each
    // detailed one level down in a view of their own. The cloud is one part, with
    // nothing in it to detail.
    view 'Physical view — Survey Drone' : InterconnectionView {
        expose system;
    }
    view 'Physical view — Drone' : InterconnectionView {
        expose system::drone;
    }
    view 'Physical view — Ground station' : InterconnectionView {
        expose system::ground;
    }
}
