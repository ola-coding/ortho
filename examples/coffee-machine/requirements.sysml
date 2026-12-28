// Requirements: what the machine shall do, each stated once, with an ID.
package SystemRequirements {
    doc /* Stated of the machine as a black box, like the use cases: no part or
         * program is named here. A `satisfy` makes its part the requirement's
         * subject, so the machine satisfies these, and an `allocate` says which
         * part or module is responsible. A part satisfies only the requirements
         * derived for it, at the end. */
    private import ModelingMetadata::*;
    private import StandardViewDefinitions::*;
    private import ISQ::*;
    private import SI::*;
    private import SystemUseCases::CoffeeMachine;

    // A requirement's ID is its short name, and its statement its `doc`. The
    // requirements nested in one are its subrequirements: satisfying it
    // satisfies them too. An ID says where its requirement sits: REQ-1.2 is
    // the second in REQ-1.

    // A requirement's formal part says what a reviewer checks: its subject, the
    // machine as the use cases see it, the attributes it constrains, with their
    // units, and what it assumes and requires. A shape that recurs is a
    // requirement def, and each requirement defined by it gives its own limit.

    // The time something takes, at most its limit.
    requirement def TimeLimit {
        attribute actual : DurationValue;
        attribute limit : DurationValue;
        require constraint { actual <= limit }
    }

    // The power something draws, at most its limit.
    requirement def PowerLimit {
        attribute actual : PowerValue;
        attribute limit : PowerValue;
        require constraint { actual <= limit }
    }

    // --- making a beverage -------------------------------------------------
    requirement <'REQ-1'> 'Espresso time' : TimeLimit {
        doc /* While the machine is in standby, when the user chooses an espresso,
             * the machine shall deliver it within 60 s. */
        @Rationale { text = "A home machine is used in the rush before work; a minute is as long as its users will wait."; }
        subject machine : CoffeeMachine;
        attribute :>> limit = 60 [s];

        requirement <'REQ-1.1'> 'Heat-up time' : TimeLimit {
            doc /* The machine shall heat its brewing water from 20 °C to 92 °C within 30 s. */
            @StatusInfo { status = StatusKind::tbr; }
            subject machine : CoffeeMachine;
            attribute start : CelsiusTemperatureValue;
            assume constraint { start == 20 ['°C'] }
            attribute :>> limit = 30 [s];
        }
        requirement <'REQ-1.2'> 'Brew temperature' {
            doc /* While it extracts a shot, the machine shall hold the brewing
                 * water within 2 °C of 92 °C. */
            @Rationale { text = "Below about 90 °C an espresso tastes sour, and above 96 °C bitter."; }
            subject machine : CoffeeMachine;
            attribute temperature : CelsiusTemperatureValue;
            require constraint { temperature >= 90 ['°C'] and temperature <= 94 ['°C'] }
        }
        requirement <'REQ-1.3'> 'Brew pressure' {
            doc /* While it extracts a shot, the machine shall hold the pressure at
                 * the coffee bed at 9 bar, plus or minus 1 bar. */
            @Rationale { text = "Espresso is extracted at about 9 bar: much less leaves it thin, much more makes it bitter."; }
            subject machine : CoffeeMachine;
            // A bar is 1E5 Pa.
            attribute pressure : PressureValue;
            require constraint { pressure >= 8E5 [Pa] and pressure <= 10E5 [Pa] }
        }
    }

    requirement <'REQ-2'> 'Freshly ground coffee' {
        doc /* When it brews a shot, the machine shall first grind whole beans for
             * it. */
        @Rationale { text = "Ground coffee loses most of its aroma within a quarter of an hour."; }
        subject machine : CoffeeMachine;
    }

    requirement <'REQ-3'> 'Dose range' {
        doc /* The machine shall dose between 7 g and 16 g of ground coffee for a
             * shot, as the recipe sets. */
        subject machine : CoffeeMachine;
        attribute dose : MassValue;
        require constraint { dose >= 7 [g] and dose <= 16 [g] }
    }

    requirement <'REQ-4'> 'Milk from the carton' {
        doc /* The machine shall froth milk drawn straight from the user's own
             * carton. */
        @Rationale { text = "A milk container has to be emptied, cleaned and kept cold every day; a tube in the carton needs only a rinse."; }
        subject machine : CoffeeMachine;
    }

    // --- filling and choosing ----------------------------------------------
    requirement <'REQ-5'> 'Water capacity' {
        doc /* The machine shall hold at least 1.5 L of water. */
        @Rationale { text = "About a day's coffee for a household of four, so the tank needs filling once a day at most."; }
        subject machine : CoffeeMachine;
        attribute capacity : VolumeValue;
        require constraint { capacity >= 1.5 [L] }
    }

    requirement <'REQ-6'> 'Bean capacity' {
        doc /* The machine shall hold at least 250 g of coffee beans. */
        @Rationale { text = "The smallest common bag of beans then empties into it in one go."; }
        subject machine : CoffeeMachine;
        attribute capacity : MassValue;
        require constraint { capacity >= 250 [g] }
    }

    requirement <'REQ-7'> 'Choice of beverage' {
        doc /* The machine shall let the user choose an espresso or a cappuccino on a
             * touch display at least 100 mm in diagonal. */
        @StatusInfo { status = StatusKind::tbr; }
        subject machine : CoffeeMachine;
        attribute diagonal : LengthValue;
        require constraint { diagonal >= 100 [mm] }
    }

    // --- safety ------------------------------------------------------------
    requirement <'REQ-8'> 'Safety' {
        doc /* The machine shall protect its user, and itself, from hot water,
             * steam and overheating. */
        subject machine : CoffeeMachine;

        requirement <'REQ-8.1'> 'Brew group interlock' {
            doc /* While the brew group is under pressure, the machine shall keep it
                 * shut. */
            @Rationale { text = "Opened under pressure, it would spray scalding water and grounds."; }
        }
        requirement <'REQ-8.2'> 'Dry-run cut-off' : TimeLimit {
            doc /* If no water flows while it heats, then the machine shall stop
                 * heating within 2 s. */
            @Rationale { text = "Heated dry, the machine overheats within seconds and is damaged."; }
            subject machine : CoffeeMachine;
            attribute :>> limit = 2 [s];
        }
    }

    // --- in the kitchen ----------------------------------------------------
    requirement <'REQ-9'> 'Mains power' : PowerLimit {
        doc /* The machine shall run from a 230 V, 50 Hz household socket, drawing
             * at most 1.5 kW. */
        @Rationale { text = "With a 2 kW kettle beside it, both stay within a 16 A kitchen circuit."; }
        subject machine : CoffeeMachine;
        attribute :>> limit = 1.5 [kW];
    }

    requirement <'REQ-10'> 'Machine width' {
        doc /* The machine shall be at most 300 mm wide. */
        @Rationale { text = "It then fits the space of the narrowest standard kitchen cabinet."; }
        subject machine : CoffeeMachine;
        attribute width : LengthValue;
        require constraint { width <= 300 [mm] }
    }

    // --- one level down: the parts ------------------------------------------
    // A part's requirement is derived from the machine's, rather than nested in
    // it: it is how the part's designers meet their share of the machine's. Each
    // `#derivation connection` names the machine's requirement as its original,
    // and those derived from it. A part's requirement names its subject without
    // a type, since a requirement names no part.
    package 'Part requirements' {
        doc /* What each part shall do, derived from what the machine shall do. */
        private import RequirementDerivation::*;

        requirement <'PART-1'> 'Heater power' : PowerLimit {
            doc /* The thermoblock shall draw at most 1300 W. */
            subject thermoblock;
            attribute :>> limit = 1300 [W];
        }
        requirement <'PART-2'> 'Pump power' : PowerLimit {
            doc /* The pump shall draw at most 60 W. */
            subject pump;
            attribute :>> limit = 60 [W];
        }
        requirement <'PART-3'> 'Grind time' : TimeLimit {
            doc /* The grinder shall grind a 16 g dose within 15 s. */
            @StatusInfo { status = StatusKind::tbc; }
            subject grinder;
            attribute dose : MassValue;
            assume constraint { dose == 16 [g] }
            attribute :>> limit = 15 [s];
        }

        #derivation connection {
            end #original ::> 'Mains power';
            end #derive ::> 'Heater power';
            end #derive ::> 'Pump power';
        }
        #derivation connection {
            end #original ::> 'Espresso time';
            end #derive ::> 'Grind time';
        }
    }

    view 'Requirements — Coffee Machine' : GridView {
        doc /* What the coffee machine shall do for a household making espresso and
             * cappuccino at home. */
        expose SystemRequirements;
    }
}
