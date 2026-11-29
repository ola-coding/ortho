// Verification: how each requirement is shown to be met, and by which method.
package SystemVerification {
    doc /* Each verification case names the requirements it shows are met with
         * `verify`, in its objective, and its method with `VerificationMethod`:
         * inspection, analysis, demonstration or test. A test of a requirement
         * does not verify those nested in it, so each is named on its own. */
    private import VerificationCases::*;
    private import SystemRequirements::*;
    private import Hardware::SurveyDroneSystem;

    verification def 'Planning demonstration' {
        doc /* Plan a mission by marking an area on the map and setting its
             * altitude, ground resolution and a keep-out zone, start it, and watch
             * its progress on the ground station. */
        @VerificationMethod { kind = VerificationMethodKind::demo; }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Mission planning';
            verify 'Mission planning'.'Mission constraints';
            verify 'Progress display';
        }
    }

    verification def 'Image overlap analysis' {
        doc /* Work out the camera footprints of planned flight lines over areas of
             * several shapes, and the overlap between neighbouring lines. */
        @VerificationMethod { kind = VerificationMethodKind::analyze; }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Mission planning'.'Image overlap';
        }
    }

    verification def 'Mapping flight test' {
        doc /* Fly a full mission on one battery, in winds up to 10 m/s, with a
             * keep-out zone across the area, and compare the logged track with the
             * planned one. */
        @VerificationMethod { kind = VerificationMethodKind::test; }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Autonomous flight';
            verify 'Autonomous flight'.'Track accuracy';
            verify 'Autonomous flight'.'Keep-out zones';
            verify 'Endurance';
        }
    }

    verification def 'Failsafe test' {
        doc /* Fly a mission past a mast, switch off the ground radio, and fly on
             * until the battery reaches its return charge. */
        @VerificationMethod { kind = VerificationMethodKind::test; }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Safe flight';
            verify 'Safe flight'.'Obstacle avoidance';
            verify 'Safe flight'.'Lost link';
            verify 'Safe flight'.'Low battery';
        }
    }

    verification def 'Map accuracy test' {
        doc /* Map a site with surveyed check points, and compare their positions in
             * the map with their surveyed ones, layer by layer. */
        @VerificationMethod { kind = VerificationMethodKind::test; }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Layered 3D map';
            verify 'Layered 3D map'.'Map accuracy';
        }
    }

    verification def 'Object recognition test' {
        doc /* Map a reference site whose trees, water, roads and buildings have
             * been labelled by hand, and count what the map gets right. */
        @VerificationMethod { kind = VerificationMethodKind::test; }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Layered 3D map'.'Object recognition';
        }
    }

    verification def 'Link range test' {
        doc /* Fly the drone 2 km from the ground station, in line of sight, and log
             * the telemetry received. */
        @VerificationMethod { kind = VerificationMethodKind::test; }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Link range';
        }
    }

    verification def 'Link security analysis' {
        doc /* Review the link's protocol, then try to read and forge its traffic
             * with a radio in range. */
        @VerificationMethod { kind = (VerificationMethodKind::analyze, VerificationMethodKind::test); }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Link encryption';
        }
    }

    verification def 'Design inspection' {
        doc /* Check in the design that obstacle detection runs on the drone's own
             * computers, and that the flight record is kept on board. */
        @VerificationMethod { kind = VerificationMethodKind::inspect; }
        subject system : SurveyDroneSystem;
        objective {
            verify 'Safe flight'.'Obstacle avoidance'.'Onboard detection';
            verify 'Flight record';
        }
    }
}
