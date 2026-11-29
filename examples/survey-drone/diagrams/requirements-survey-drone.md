# Requirements — Survey Drone

<sub>Rendered by ortho from [requirements.sysml](../requirements.sysml). Edit the model, not this file.</sub>

What the survey drone system shall do for an operator mapping a ground area from the air, and an analyst turning what it recorded into a layered 3D map.

19 requirements, all satisfied, all verified. To be resolved: [REQ-2](#progress-display), [REQ-5.2](#lost-link), [REQ-6.1](#map-accuracy), [REQ-6.2](#object-recognition).

## Mission planning

| ID | Statement | Status |
|:---|:---|:---|
| REQ-1 | The system shall let the operator plan a mission by marking the area to map on a map. | — |

### Mission constraints

| ID | Statement | Status |
|:---|:---|:---|
| REQ-1.1 | The system shall let the operator set a mission's flight altitude, its ground resolution and the zones it keeps out of. | — |

### Image overlap

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-1.2 | The system shall plan flight lines whose camera footprints overlap by at least 70 % from one line to the next. | Reconstructing the ground in 3D needs every point seen from several lines. | — |

## Progress display

| ID | Statement | Status |
|:---|:---|:---|
| REQ-2 | While the drone flies a mission, the system shall show the operator its position, and how much of the area it has mapped, at least once a second. | TBR |

## Autonomous flight

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-3 | When the operator starts a mission, the drone shall fly it from take-off to landing on its own. | The operator stays responsible for where the drone flies, not for flying it. | — |

### Track accuracy

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-3.1 | While it flies a mission in winds up to 10 m/s, the drone shall keep within 2 m of its planned track. | Lines that drift apart leave gaps in the overlap the map needs. | — |

### Keep-out zones

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-3.2 | The drone shall stay out of every zone its mission keeps it out of. | Airports, private land and crowds are no place for a mapping flight. | — |

## Endurance

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-4 | The drone shall fly for at least 30 min on one battery, carrying its camera, its LiDAR and its computers. | A typical site is then mapped in one flight, with no seam in the map where a battery was changed. | — |

## Safe flight

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5 | If an obstacle blocks its route, its radio link is lost or its battery runs low, then the drone shall end its flight safely. | — |

### Obstacle avoidance

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-5.1 | If an obstacle is in its path, then the drone shall detect it at least 15 m ahead, fly round it and resume its flight line. | Power lines, cranes and trees are not on the operator's map. | — |

#### Onboard detection

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-5.1.1 | The drone shall detect obstacles with its own computers alone. | Detection on the ground would come too late, and stop when the link does. | — |

### Lost link

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5.2 | If the radio link has been lost for 5 s, then the drone shall return to its launch point and land. | TBR |

### Low battery

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5.3 | If its battery holds only the charge to reach its launch point, with 20 % in reserve, then the drone shall return there. | — |

## Layered 3D map

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-6 | When the analyst produces a map from a mission's sensor data, the system shall deliver a 3D map in layers: the terrain, what stands on it, an orthophoto, and the objects recognized. | Each layer answers a question of its own: the ground's shape, what stands on it, how it looks, and what it is. | — |

### Map accuracy

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-6.1 | The system shall place every point of the map within 5 cm of its true position. | A survey-grade map is measured from, not only looked at. | TBR |

### Object recognition

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-6.2 | The system shall recognize the trees, water, roads and buildings in the map, and classify at least 90 % of them correctly. | A layer of objects is only of use where it can be trusted. | TBR |

## Link range

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-7 | The system shall carry the telemetry between the drone and the ground station up to 2 km apart, in line of sight. | The operator can then stand at one edge of a site and reach its far side. | — |

## Link encryption

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-8 | The system shall encrypt and authenticate everything that crosses the radio link. | Commands to the drone must not be forgeable, nor its data readable, by anyone within radio range. | — |

## Flight record

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-9 | While it flies, the drone shall record its telemetry and health reports, to be read after landing. | An incident has to be traceable to its cause. | — |

## Traceability

| ID | Requirement | Satisfied by | Verified by |
|:---|:---|:---|:---|
| [REQ-1](#mission-planning) | Mission planning | [MissionPlanner](../implementation.sysml#L168) | [Planning demonstration](../verification.sysml#L11) (Demonstration) |
| [REQ-1.1](#mission-constraints) | &emsp;Mission constraints | [MissionPlanner](../implementation.sysml#L168) | [Planning demonstration](../verification.sysml#L11) (Demonstration) |
| [REQ-1.2](#image-overlap) | &emsp;Image overlap | [FlightLinePlanner](../implementation.sysml#L185), [CameraControl](../implementation.sysml#L288) | [Image overlap analysis](../verification.sysml#L24) (Analysis) |
| [REQ-2](#progress-display) | Progress display | [OperatorConsole](../implementation.sysml#L195) | [Planning demonstration](../verification.sysml#L11) (Demonstration) |
| [REQ-3](#autonomous-flight) | Autonomous flight | [MissionExecutor](../implementation.sysml#L214) | [Mapping flight test](../verification.sysml#L34) (Test) |
| [REQ-3.1](#track-accuracy) | &emsp;Track accuracy | [StateEstimator](../implementation.sysml#L239), [FlightControl](../implementation.sysml#L248), [RtkGnss](../physical.sysml#L153) | [Mapping flight test](../verification.sysml#L34) (Test) |
| [REQ-3.2](#keep-out-zones) | &emsp;Keep-out zones | [Geofence](../implementation.sysml#L258) | [Mapping flight test](../verification.sysml#L34) (Test) |
| [REQ-4](#endurance) | Endurance | [LiPoBattery](../physical.sysml#L90) | [Mapping flight test](../verification.sysml#L34) (Test) |
| [REQ-5](#safe-flight) | Safe flight | [SurveyDrone](../physical.sysml#L183) | [Failsafe test](../verification.sysml#L48) (Test) |
| [REQ-5.1](#obstacle-avoidance) | &emsp;Obstacle avoidance | [MissionExecutor](../implementation.sysml#L214), [ObstacleAvoidance](../implementation.sysml#L267) | [Failsafe test](../verification.sysml#L48) (Test) |
| [REQ-5.1.1](#onboard-detection) | &emsp;&emsp;Onboard detection | [CompanionComputer](../physical.sysml#L112) | [Design inspection](../verification.sysml#L102) (Inspection) |
| [REQ-5.2](#lost-link) | &emsp;Lost link | [MissionExecutor](../implementation.sysml#L214) | [Failsafe test](../verification.sysml#L48) (Test) |
| [REQ-5.3](#low-battery) | &emsp;Low battery | [MissionExecutor](../implementation.sysml#L214) | [Failsafe test](../verification.sysml#L48) (Test) |
| [REQ-6](#layered-3d-map) | Layered 3D map | [LayerBuilder](../implementation.sysml#L356) | [Map accuracy test](../verification.sysml#L61) (Test) |
| [REQ-6.1](#map-accuracy) | &emsp;Map accuracy | [Georeferencer](../implementation.sysml#L306), [SceneReconstruction](../implementation.sysml#L332), [RtkGnss](../physical.sysml#L153) | [Map accuracy test](../verification.sysml#L61) (Test) |
| [REQ-6.2](#object-recognition) | &emsp;Object recognition | [ObjectRecognition](../implementation.sysml#L344) | [Object recognition test](../verification.sysml#L72) (Test) |
| [REQ-7](#link-range) | Link range | [IpRadio](../physical.sysml#L173) | [Link range test](../verification.sysml#L82) (Test) |
| [REQ-8](#link-encryption) | Link encryption | [Zenoh](../implementation.sysml#L413) | [Link security analysis](../verification.sysml#L92) (Analysis, Test) |
| [REQ-9](#flight-record) | Flight record | [FlightRecorder](../implementation.sysml#L394) | [Design inspection](../verification.sysml#L102) (Inspection) |
