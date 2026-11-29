// Use case view: what an operator and an analyst ask the system for.
package SystemUseCases {
    doc /* Map a ground area from the air: plan the mission, fly it, and turn what
         * the drone recorded into a layered 3D map. */
    private import StandardViewDefinitions::*;

    // The subject is the system as a black box: a part def of its own, naming
    // neither the drone, the ground station nor any computer. physical.sysml
    // opens it up.
    part def SurveyDroneSystem;
    part def Operator;
    part def Analyst;

    use case def MissionTask {
        subject system : SurveyDroneSystem;
        actor operator : Operator;
    }

    use case def MapTask {
        subject system : SurveyDroneSystem;
        actor analyst : Analyst;
    }

    use case mapArea : MissionTask {
        doc /* Mapping an area always means planning a mission, flying it, and
             * producing the map from what was recorded, which is the analyst's
             * part. */
        include planMission;
        include flyMission;
        include produceMap;
    }

    use case planMission : MissionTask {
        doc /* Define the area to map and set the mission's constraints: its
             * altitude, its ground resolution and the zones to keep out of. Also
             * on its own: tomorrow's mission, planned today. */
    }

    use case flyMission : MissionTask {
        doc /* The drone flies the mission on its own, recording its sensor data
             * and avoiding obstacles, while the operator follows it. */
    }

    use case produceMap : MapTask {
        doc /* Turn a mission's sensor data into a high-fidelity 3D map in layers,
             * with its trees, water, roads and buildings recognized. Also on its
             * own: a new map from an earlier mission's data. */
    }

    view 'Use case view — Survey Drone' : GeneralView {
        expose SystemUseCases;
    }
}
