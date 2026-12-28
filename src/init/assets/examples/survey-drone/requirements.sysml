// Requirements: what the system shall do, each stated once, with an ID.
package SystemRequirements {
    doc /* Stated of the system as a black box, like the use cases: no computer,
         * sensor or program is named here. A `satisfy` makes its part the
         * requirement's subject, so the system satisfies these, and an
         * `allocate` says which part or module is responsible. */
    private import ModelingMetadata::*;
    private import StandardViewDefinitions::*;
    private import ScalarValues::*;
    private import ISQ::*;
    private import SI::*;
    private import SystemUseCases::SurveyDroneSystem;

    // A requirement's ID is its short name, and its statement its `doc`. The
    // requirements nested in one are its subrequirements: satisfying it
    // satisfies them too. An ID says where its requirement sits: REQ-1.2 is
    // the second in REQ-1. A figure nobody has confirmed yet is marked TBR.

    // --- planning a mission ------------------------------------------------
    requirement <'REQ-1'> 'Mission planning' {
        doc /* The system shall let the operator plan a mission by marking the area
             * to map on a map. */
        subject system : SurveyDroneSystem;

        requirement <'REQ-1.1'> 'Mission constraints' {
            doc /* The system shall let the operator set a mission's flight altitude,
                 * its ground resolution and the zones it keeps out of. */
        }

        requirement <'REQ-1.2'> 'Image overlap' {
            doc /* The system shall plan flight lines whose images overlap by at
                 * least 70 % from one line to the next. */
            @Rationale { text = "Reconstructing the ground in 3D needs every point seen from several lines."; }
            subject system : SurveyDroneSystem;
            attribute overlap : Real;
            require constraint { overlap >= 0.7 }
        }
    }

    requirement <'REQ-2'> 'Progress display' {
        doc /* While the drone flies a mission, the system shall show the operator
             * its position, and how much of the area it has mapped, at least once a
             * second. */
        @StatusInfo { status = StatusKind::tbr; }
        subject system : SurveyDroneSystem;
        attribute interval : DurationValue;
        require constraint { interval <= 1 [s] }
    }

    // --- flying it ---------------------------------------------------------
    requirement <'REQ-3'> 'Autonomous flight' {
        doc /* When the operator starts a mission, the system shall fly the drone
             * through it, from take-off to landing, on its own. */
        @Rationale { text = "The operator stays responsible for where the drone flies, not for flying it."; }
        subject system : SurveyDroneSystem;

        requirement <'REQ-3.1'> 'Track accuracy' {
            doc /* While the drone flies a mission in winds up to 10 m/s, the system
                 * shall keep it within 2 m of its planned track. */
            @Rationale { text = "Lines that drift apart leave gaps in the overlap the map needs."; }
            subject system : SurveyDroneSystem;
            attribute wind : SpeedValue;
            assume constraint { wind <= 10 [m/s] }
            attribute deviation : LengthValue;
            require constraint { deviation <= 2 [m] }
        }

        requirement <'REQ-3.2'> 'Keep-out zones' {
            doc /* The system shall keep the drone out of every zone its mission
                 * excludes. */
            @Rationale { text = "Airports, private land and crowds are no place for a mapping flight."; }
        }
    }

    requirement <'REQ-4'> 'Endurance' {
        doc /* The system shall map for at least 30 min in one flight, on one
             * charge. */
        @Rationale { text = "A typical site is then mapped in one flight, with no seam in the map where a battery was changed."; }
        subject system : SurveyDroneSystem;
        attribute flightTime : DurationValue;
        require constraint { flightTime >= 30 [min] }
    }

    // --- when something goes wrong -----------------------------------------
    requirement <'REQ-5'> 'Safe flight' {
        doc /* If an obstacle blocks its route, its radio link is lost or its
             * battery runs low, then the system shall keep the drone from
             * crashing, on its own. */
        subject system : SurveyDroneSystem;

        requirement <'REQ-5.1'> 'Obstacle avoidance' {
            doc /* If an obstacle is in the drone's path, then the system shall detect
                 * it at least 15 m ahead, fly round it and resume the flight
                 * line. */
            @Rationale { text = "Power lines, cranes and trees are not on the operator's map."; }
            subject system : SurveyDroneSystem;
            attribute detectionDistance : LengthValue;
            require constraint { detectionDistance >= 15 [m] }

            requirement <'REQ-5.1.1'> 'Onboard detection' {
                doc /* The system shall detect obstacles on board the drone, with no
                     * help from the ground. */
                @Rationale { text = "Detection on the ground would come too late, and stop when the link does."; }
            }
        }
        requirement <'REQ-5.2'> 'Lost link' {
            doc /* If the radio link has been lost for 5 s, then the system shall
                 * return the drone to its launch point and land it. */
            @StatusInfo { status = StatusKind::tbr; }
            subject system : SurveyDroneSystem;
            attribute waited : DurationValue;
            require constraint { waited == 5 [s] }
        }
        requirement <'REQ-5.3'> 'Low battery' {
            doc /* If the battery holds only the charge to reach the launch point,
                 * with 20 % in reserve, then the system shall return the drone
                 * there. */
            subject system : SurveyDroneSystem;
            attribute reserve : Real;
            require constraint { reserve >= 0.2 }
        }
    }

    // --- producing the map -------------------------------------------------
    requirement <'REQ-6'> 'Layered 3D map' {
        doc /* When the analyst produces a map from a mission's sensor data, the
             * system shall deliver a 3D map in layers: the terrain, what stands on
             * it, an orthophoto, and the objects recognized. */
        @Rationale { text = "Each layer answers a question of its own: the ground's shape, what stands on it, how it looks, and what it is."; }
        subject system : SurveyDroneSystem;

        requirement <'REQ-6.1'> 'Map accuracy' {
            doc /* The system shall place every point of the map within 5 cm of its
                 * true position. */
            @Rationale { text = "A survey-grade map is measured from, not only looked at."; }
            @StatusInfo { status = StatusKind::tbr; }
            subject system : SurveyDroneSystem;
            attribute error : LengthValue;
            require constraint { error <= 5 [cm] }
        }

        requirement <'REQ-6.2'> 'Object recognition' {
            doc /* The system shall recognize the trees, water, roads and buildings in
                 * the map, and classify at least 90 % of them correctly. */
            @Rationale { text = "A layer of objects is only of use where it can be trusted."; }
            @StatusInfo { status = StatusKind::tbr; }
            subject system : SurveyDroneSystem;
            attribute correct : Real;
            require constraint { correct >= 0.9 }
        }
    }

    // --- the link and the record -------------------------------------------
    requirement <'REQ-7'> 'Link range' {
        doc /* The system shall carry the telemetry between the drone and the ground
             * station up to 2 km apart, in line of sight. */
        @Rationale { text = "The operator can then stand at one edge of a site and reach its far side."; }
        subject system : SurveyDroneSystem;
        attribute range : LengthValue;
        require constraint { range >= 2 [km] }
    }

    requirement <'REQ-8'> 'Link encryption' {
        doc /* The system shall encrypt and authenticate everything that crosses the
             * radio link. */
        @Rationale { text = "Commands to the drone must not be forgeable, nor its data readable, by anyone within radio range."; }
        subject system : SurveyDroneSystem;
    }

    requirement <'REQ-9'> 'Flight record' {
        doc /* While the drone flies, the system shall record its telemetry and
             * health reports, to be read after landing. */
        @Rationale { text = "An incident has to be traceable to its cause."; }
        subject system : SurveyDroneSystem;
    }

    view 'Requirements — Survey Drone' : GridView {
        doc /* What the survey drone system shall do for an operator mapping a
             * ground area from the air, and an analyst turning what it recorded into
             * a layered 3D map. */
        expose SystemRequirements;
    }
}
