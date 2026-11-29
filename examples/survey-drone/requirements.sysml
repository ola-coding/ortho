// Requirements: what the system shall do, each stated once, with an ID.
package SystemRequirements {
    doc /* Stated of the system as a black box, like the use cases: no computer,
         * sensor or program is named here. Each part or module that meets a
         * requirement says so where it is declared, with `satisfy`, beside its
         * `perform`. */
    private import ModelingMetadata::*;
    private import StandardViewDefinitions::*;

    // A requirement's ID is its short name, and its statement its `doc`. The
    // requirements nested in one are its subrequirements: satisfying it
    // satisfies them too. An ID says where its requirement sits: REQ-1.2 is
    // the second in REQ-1. A figure nobody has confirmed yet is marked TBR.

    // --- planning a mission ------------------------------------------------
    requirement <'REQ-1'> 'Mission planning' {
        doc /* The system shall let the operator plan a mission by marking the area
             * to map on a map. */

        requirement <'REQ-1.1'> 'Mission constraints' {
            doc /* The system shall let the operator set a mission's flight altitude,
                 * its ground resolution and the zones it keeps out of. */
        }

        requirement <'REQ-1.2'> 'Image overlap' {
            doc /* The system shall plan flight lines whose camera footprints overlap
                 * by at least 70 % from one line to the next. */
            @Rationale { text = "Reconstructing the ground in 3D needs every point seen from several lines."; }
        }
    }

    requirement <'REQ-2'> 'Progress display' {
        doc /* While the drone flies a mission, the system shall show the operator
             * its position, and how much of the area it has mapped, at least once a
             * second. */
        @StatusInfo { status = StatusKind::tbr; }
    }

    // --- flying it ---------------------------------------------------------
    requirement <'REQ-3'> 'Autonomous flight' {
        doc /* When the operator starts a mission, the drone shall fly it from
             * take-off to landing on its own. */
        @Rationale { text = "The operator stays responsible for where the drone flies, not for flying it."; }

        requirement <'REQ-3.1'> 'Track accuracy' {
            doc /* While it flies a mission in winds up to 10 m/s, the drone shall
                 * keep within 2 m of its planned track. */
            @Rationale { text = "Lines that drift apart leave gaps in the overlap the map needs."; }
        }

        requirement <'REQ-3.2'> 'Keep-out zones' {
            doc /* The drone shall stay out of every zone its mission keeps it out
                 * of. */
            @Rationale { text = "Airports, private land and crowds are no place for a mapping flight."; }
        }
    }

    requirement <'REQ-4'> 'Endurance' {
        doc /* The drone shall fly for at least 30 min on one battery, carrying its
             * camera, its LiDAR and its computers. */
        @Rationale { text = "A typical site is then mapped in one flight, with no seam in the map where a battery was changed."; }
    }

    // --- when something goes wrong -----------------------------------------
    requirement <'REQ-5'> 'Safe flight' {
        doc /* If an obstacle blocks its route, its radio link is lost or its
             * battery runs low, then the drone shall end its flight safely. */

        requirement <'REQ-5.1'> 'Obstacle avoidance' {
            doc /* If an obstacle is in its path, then the drone shall detect it at
                 * least 15 m ahead, fly round it and resume its flight line. */
            @Rationale { text = "Power lines, cranes and trees are not on the operator's map."; }

            requirement <'REQ-5.1.1'> 'Onboard detection' {
                doc /* The drone shall detect obstacles with its own computers
                     * alone. */
                @Rationale { text = "Detection on the ground would come too late, and stop when the link does."; }
            }
        }
        requirement <'REQ-5.2'> 'Lost link' {
            doc /* If the radio link has been lost for 5 s, then the drone shall
                 * return to its launch point and land. */
            @StatusInfo { status = StatusKind::tbr; }
        }
        requirement <'REQ-5.3'> 'Low battery' {
            doc /* If its battery holds only the charge to reach its launch point,
                 * with 20 % in reserve, then the drone shall return there. */
        }
    }

    // --- producing the map -------------------------------------------------
    requirement <'REQ-6'> 'Layered 3D map' {
        doc /* When the analyst produces a map from a mission's sensor data, the
             * system shall deliver a 3D map in layers: the terrain, what stands on
             * it, an orthophoto, and the objects recognized. */
        @Rationale { text = "Each layer answers a question of its own: the ground's shape, what stands on it, how it looks, and what it is."; }

        requirement <'REQ-6.1'> 'Map accuracy' {
            doc /* The system shall place every point of the map within 5 cm of its
                 * true position. */
            @Rationale { text = "A survey-grade map is measured from, not only looked at."; }
            @StatusInfo { status = StatusKind::tbr; }
        }

        requirement <'REQ-6.2'> 'Object recognition' {
            doc /* The system shall recognize the trees, water, roads and buildings in
                 * the map, and classify at least 90 % of them correctly. */
            @Rationale { text = "A layer of objects is only of use where it can be trusted."; }
            @StatusInfo { status = StatusKind::tbr; }
        }
    }

    // --- the link and the record -------------------------------------------
    requirement <'REQ-7'> 'Link range' {
        doc /* The system shall carry the telemetry between the drone and the ground
             * station up to 2 km apart, in line of sight. */
        @Rationale { text = "The operator can then stand at one edge of a site and reach its far side."; }
    }

    requirement <'REQ-8'> 'Link encryption' {
        doc /* The system shall encrypt and authenticate everything that crosses the
             * radio link. */
        @Rationale { text = "Commands to the drone must not be forgeable, nor its data readable, by anyone within radio range."; }
    }

    requirement <'REQ-9'> 'Flight record' {
        doc /* While it flies, the drone shall record its telemetry and health
             * reports, to be read after landing. */
        @Rationale { text = "An incident has to be traceable to its cause."; }
    }

    view 'Requirements — Survey Drone' : GridView {
        doc /* What the survey drone system shall do for an operator mapping a
             * ground area from the air, and an analyst turning what it recorded into
             * a layered 3D map. */
        expose SystemRequirements;
    }
}
