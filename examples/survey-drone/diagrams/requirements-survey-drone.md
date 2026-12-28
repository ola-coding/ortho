# Requirements — Survey Drone

<sub>Rendered by ortho from [requirements.sysml](../requirements.sysml). Edit the model, not this file.</sub>

What the survey drone system shall do for an operator mapping a ground area from the air, and an analyst turning what it recorded into a layered 3D map.

19 requirements, all satisfied, all verified. To be resolved: [REQ-2](#progress-display), [REQ-5.2](#lost-link), [REQ-6.1](#map-accuracy), [REQ-6.2](#object-recognition).

## Mission planning

| ID | Statement | Status |
|:---|:---|:---|
| REQ-1 | The system shall let the operator plan a mission by marking the area to map on a map. | — |

| Subject |
|:---|
| `system : SurveyDroneSystem` |

### Mission constraints

| ID | Statement | Status |
|:---|:---|:---|
| REQ-1.1 | The system shall let the operator set a mission's flight altitude, its ground resolution and the zones it keeps out of. | — |

### Image overlap

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-1.2 | The system shall plan flight lines whose images overlap by at least 70 % from one line to the next. | Reconstructing the ground in 3D needs every point seen from several lines. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `overlap : Real` | `overlap >= 0.7` |

## Progress display

| ID | Statement | Status |
|:---|:---|:---|
| REQ-2 | While the drone flies a mission, the system shall show the operator its position, and how much of the area it has mapped, at least once a second. | TBR |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `interval : DurationValue` | `interval <= 1 [s]` |

## Autonomous flight

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-3 | When the operator starts a mission, the system shall fly the drone through it, from take-off to landing, on its own. | The operator stays responsible for where the drone flies, not for flying it. | — |

| Subject |
|:---|
| `system : SurveyDroneSystem` |

### Track accuracy

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-3.1 | While the drone flies a mission in winds up to 10 m/s, the system shall keep it within 2 m of its planned track. | Lines that drift apart leave gaps in the overlap the map needs. | — |

| Subject | Attributes | Assume constraints | Require constraints |
|:---|:---|:---|:---|
| `system : SurveyDroneSystem` | `wind : SpeedValue`<br>`deviation : LengthValue` | `wind <= 10 [m / s]` | `deviation <= 2 [m]` |

### Keep-out zones

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-3.2 | The system shall keep the drone out of every zone its mission excludes. | Airports, private land and crowds are no place for a mapping flight. | — |

## Endurance

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-4 | The system shall map for at least 30 min in one flight, on one charge. | A typical site is then mapped in one flight, with no seam in the map where a battery was changed. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `flightTime : DurationValue` | `flightTime >= 30 [min]` |

## Safe flight

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5 | If an obstacle blocks its route, its radio link is lost or its battery runs low, then the system shall keep the drone from crashing, on its own. | — |

| Subject |
|:---|
| `system : SurveyDroneSystem` |

### Obstacle avoidance

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-5.1 | If an obstacle is in the drone's path, then the system shall detect it at least 15 m ahead, fly round it and resume the flight line. | Power lines, cranes and trees are not on the operator's map. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `detectionDistance : LengthValue` | `detectionDistance >= 15 [m]` |

#### Onboard detection

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-5.1.1 | The system shall detect obstacles on board the drone, with no help from the ground. | Detection on the ground would come too late, and stop when the link does. | — |

### Lost link

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5.2 | If the radio link has been lost for 5 s, then the system shall return the drone to its launch point and land it. | TBR |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `waited : DurationValue` | `waited == 5 [s]` |

### Low battery

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5.3 | If the battery holds only the charge to reach the launch point, with 20 % in reserve, then the system shall return the drone there. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `reserve : Real` | `reserve >= 0.2` |

## Layered 3D map

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-6 | When the analyst produces a map from a mission's sensor data, the system shall deliver a 3D map in layers: the terrain, what stands on it, an orthophoto, and the objects recognized. | Each layer answers a question of its own: the ground's shape, what stands on it, how it looks, and what it is. | — |

| Subject |
|:---|
| `system : SurveyDroneSystem` |

### Map accuracy

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-6.1 | The system shall place every point of the map within 5 cm of its true position. | A survey-grade map is measured from, not only looked at. | TBR |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `error : LengthValue` | `error <= 5 [cm]` |

### Object recognition

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-6.2 | The system shall recognize the trees, water, roads and buildings in the map, and classify at least 90 % of them correctly. | A layer of objects is only of use where it can be trusted. | TBR |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `correct : Real` | `correct >= 0.9` |

## Link range

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-7 | The system shall carry the telemetry between the drone and the ground station up to 2 km apart, in line of sight. | The operator can then stand at one edge of a site and reach its far side. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `system : SurveyDroneSystem` | `range : LengthValue` | `range >= 2 [km]` |

## Link encryption

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-8 | The system shall encrypt and authenticate everything that crosses the radio link. | Commands to the drone must not be forgeable, nor its data readable, by anyone within radio range. | — |

| Subject |
|:---|
| `system : SurveyDroneSystem` |

## Flight record

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-9 | While the drone flies, the system shall record its telemetry and health reports, to be read after landing. | An incident has to be traceable to its cause. | — |

| Subject |
|:---|
| `system : SurveyDroneSystem` |

## Traceability

| ID | Requirement | Allocated to | Satisfied by | Verified by |
|:---|:---|:---|:---|:---|
| [REQ-1](#mission-planning) | Mission planning | [MissionPlanner](../implementation.sysml#L167) | [SurveyDroneSystem](../physical.sysml#L235) | [Planning demonstration](../verification.sysml#L11) (Demonstration) |
| [REQ-1.1](#mission-constraints) | &emsp;Mission constraints | [MissionPlanner](../implementation.sysml#L167) | through [REQ-1](#mission-planning) | [Planning demonstration](../verification.sysml#L11) (Demonstration) |
| [REQ-1.2](#image-overlap) | &emsp;Image overlap | [FlightLinePlanner](../implementation.sysml#L182), [CameraControl](../implementation.sysml#L273) | through [REQ-1](#mission-planning): no value for overlap | [Image overlap analysis](../verification.sysml#L24) (Analysis) |
| [REQ-2](#progress-display) | Progress display | [OperatorConsole](../implementation.sysml#L191) | [SurveyDroneSystem](../physical.sysml#L235): no value for interval | [Planning demonstration](../verification.sysml#L11) (Demonstration) |
| [REQ-3](#autonomous-flight) | Autonomous flight | [MissionExecutor](../implementation.sysml#L208) | [SurveyDroneSystem](../physical.sysml#L235) | [Mapping flight test](../verification.sysml#L34) (Test) |
| [REQ-3.1](#track-accuracy) | &emsp;Track accuracy | [StateEstimator](../implementation.sysml#L229), [FlightControl](../implementation.sysml#L237), [RtkGnss](../physical.sysml#L151) | through [REQ-3](#autonomous-flight): no value for deviation | [Mapping flight test](../verification.sysml#L34) (Test) |
| [REQ-3.2](#keep-out-zones) | &emsp;Keep-out zones | [Geofence](../implementation.sysml#L246) | through [REQ-3](#autonomous-flight) | [Mapping flight test](../verification.sysml#L34) (Test) |
| [REQ-4](#endurance) | Endurance | [LiPoBattery](../physical.sysml#L90) | [SurveyDroneSystem](../physical.sysml#L235): met, 39.04 min ≥ 30 min | [Mapping flight test](../verification.sysml#L34) (Test) |
| [REQ-5](#safe-flight) | Safe flight | — | [SurveyDroneSystem](../physical.sysml#L235) | [Failsafe test](../verification.sysml#L48) (Test) |
| [REQ-5.1](#obstacle-avoidance) | &emsp;Obstacle avoidance | [ObstacleAvoidance](../implementation.sysml#L254), [MissionExecutor](../implementation.sysml#L208) | through [REQ-5](#safe-flight): no value for detectionDistance | [Failsafe test](../verification.sysml#L48) (Test) |
| [REQ-5.1.1](#onboard-detection) | &emsp;&emsp;Onboard detection | [CompanionComputer](../physical.sysml#L111) | through [REQ-5](#safe-flight) | [Design inspection](../verification.sysml#L102) (Inspection) |
| [REQ-5.2](#lost-link) | &emsp;Lost link | [MissionExecutor](../implementation.sysml#L208) | through [REQ-5](#safe-flight): no value for waited | [Failsafe test](../verification.sysml#L48) (Test) |
| [REQ-5.3](#low-battery) | &emsp;Low battery | [MissionExecutor](../implementation.sysml#L208) | through [REQ-5](#safe-flight): met, 0.2 ≥ 0.2 | [Failsafe test](../verification.sysml#L48) (Test) |
| [REQ-6](#layered-3d-map) | Layered 3D map | [LayerBuilder](../implementation.sysml#L336) | [SurveyDroneSystem](../physical.sysml#L235) | [Map accuracy test](../verification.sysml#L61) (Test) |
| [REQ-6.1](#map-accuracy) | &emsp;Map accuracy | [Georeferencer](../implementation.sysml#L290), [SceneReconstruction](../implementation.sysml#L314), [RtkGnss](../physical.sysml#L151) | through [REQ-6](#layered-3d-map): no value for error | [Map accuracy test](../verification.sysml#L61) (Test) |
| [REQ-6.2](#object-recognition) | &emsp;Object recognition | [ObjectRecognition](../implementation.sysml#L325) | through [REQ-6](#layered-3d-map): no value for correct | [Object recognition test](../verification.sysml#L72) (Test) |
| [REQ-7](#link-range) | Link range | [drone.radio](../physical.sysml#L194), [ground.radio](../physical.sysml#L224) | [SurveyDroneSystem](../physical.sysml#L235): no value for range | [Link range test](../verification.sysml#L82) (Test) |
| [REQ-8](#link-encryption) | Link encryption | [sw.companion.zenoh](../deployment.sysml#L36), [sw.gcs.zenoh](../deployment.sysml#L52) | [SurveyDroneSystem](../physical.sysml#L235) | [Link security analysis](../verification.sysml#L92) (Analysis, Test) |
| [REQ-9](#flight-record) | Flight record | [FlightRecorder](../implementation.sysml#L372) | [SurveyDroneSystem](../physical.sysml#L235) | [Design inspection](../verification.sysml#L102) (Inspection) |
