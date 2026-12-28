# Requirements — Coffee Machine

<sub>Rendered by ortho from [requirements.sysml](../requirements.sysml). Edit the model, not this file.</sub>

What the coffee machine shall do for a household making espresso and cappuccino at home.

18 requirements, all satisfied, all verified. To be resolved: [REQ-1.1](#heat-up-time), [REQ-7](#choice-of-beverage). To be confirmed: [PART-3](#grind-time).

## SystemRequirements

Stated of the machine as a black box, like the use cases: no part or program is named here. A \`satisfy\` makes its part the requirement's subject, so the machine satisfies these, and an \`allocate\` says which part or module is responsible. A part satisfies only the requirements derived for it, at the end.

### Espresso time

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-1 | While the machine is in standby, when the user chooses an espresso, the machine shall deliver it within 60 s. | A home machine is used in the rush before work; a minute is as long as its users will wait. | — |

| Defined by | Subject | Attributes | Require constraints |
|:---|:---|:---|:---|
| [TimeLimit](../requirements.sysml#L25) | `machine : CoffeeMachine` | `actual : DurationValue`<br>`limit : DurationValue = 60 [s]` | `actual <= limit` |

#### Heat-up time

| ID | Statement | Status |
|:---|:---|:---|
| REQ-1.1 | The machine shall heat its brewing water from 20 °C to 92 °C within 30 s. | TBR |

| Defined by | Subject | Attributes | Assume constraints | Require constraints |
|:---|:---|:---|:---|:---|
| [TimeLimit](../requirements.sysml#L25) | `machine : CoffeeMachine` | `actual : DurationValue`<br>`limit : DurationValue = 30 [s]`<br>`start : CelsiusTemperatureValue` | `start == 20 ['°C']` | `actual <= limit` |

#### Brew temperature

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-1.2 | While it extracts a shot, the machine shall hold the brewing water within 2 °C of 92 °C. | Below about 90 °C an espresso tastes sour, and above 96 °C bitter. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `machine : CoffeeMachine` | `temperature : CelsiusTemperatureValue` | `temperature >= 90 ['°C'] and temperature <= 94 ['°C']` |

#### Brew pressure

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-1.3 | While it extracts a shot, the machine shall hold the pressure at the coffee bed at 9 bar, plus or minus 1 bar. | Espresso is extracted at about 9 bar: much less leaves it thin, much more makes it bitter. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `machine : CoffeeMachine` | `pressure : PressureValue` | `pressure >= 8E5 [Pa] and pressure <= 10E5 [Pa]` |

### Freshly ground coffee

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-2 | When it brews a shot, the machine shall first grind whole beans for it. | Ground coffee loses most of its aroma within a quarter of an hour. | — |

| Subject |
|:---|
| `machine : CoffeeMachine` |

### Dose range

| ID | Statement | Status |
|:---|:---|:---|
| REQ-3 | The machine shall dose between 7 g and 16 g of ground coffee for a shot, as the recipe sets. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `machine : CoffeeMachine` | `dose : MassValue` | `dose >= 7 [g] and dose <= 16 [g]` |

### Milk from the carton

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-4 | The machine shall froth milk drawn straight from the user's own carton. | A milk container has to be emptied, cleaned and kept cold every day; a tube in the carton needs only a rinse. | — |

| Subject |
|:---|
| `machine : CoffeeMachine` |

### Water capacity

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-5 | The machine shall hold at least 1.5 L of water. | About a day's coffee for a household of four, so the tank needs filling once a day at most. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `machine : CoffeeMachine` | `capacity : VolumeValue` | `capacity >= 1.5 [L]` |

### Bean capacity

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-6 | The machine shall hold at least 250 g of coffee beans. | The smallest common bag of beans then empties into it in one go. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `machine : CoffeeMachine` | `capacity : MassValue` | `capacity >= 250 [g]` |

### Choice of beverage

| ID | Statement | Status |
|:---|:---|:---|
| REQ-7 | The machine shall let the user choose an espresso or a cappuccino on a touch display at least 100 mm in diagonal. | TBR |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `machine : CoffeeMachine` | `diagonal : LengthValue` | `diagonal >= 100 [mm]` |

### Safety

| ID | Statement | Status |
|:---|:---|:---|
| REQ-8 | The machine shall protect its user, and itself, from hot water, steam and overheating. | — |

| Subject |
|:---|
| `machine : CoffeeMachine` |

#### Brew group interlock

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-8.1 | While the brew group is under pressure, the machine shall keep it shut. | Opened under pressure, it would spray scalding water and grounds. | — |

#### Dry-run cut-off

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-8.2 | If no water flows while it heats, then the machine shall stop heating within 2 s. | Heated dry, the machine overheats within seconds and is damaged. | — |

| Defined by | Subject | Attributes | Require constraints |
|:---|:---|:---|:---|
| [TimeLimit](../requirements.sysml#L25) | `machine : CoffeeMachine` | `actual : DurationValue`<br>`limit : DurationValue = 2 [s]` | `actual <= limit` |

### Mains power

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-9 | The machine shall run from a 230 V, 50 Hz household socket, drawing at most 1.5 kW. | With a 2 kW kettle beside it, both stay within a 16 A kitchen circuit. | — |

| Defined by | Subject | Attributes | Require constraints |
|:---|:---|:---|:---|
| [PowerLimit](../requirements.sysml#L32) | `machine : CoffeeMachine` | `actual : PowerValue`<br>`limit : PowerValue = 1.5 [kW]` | `actual <= limit` |

### Machine width

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-10 | The machine shall be at most 300 mm wide. | It then fits the space of the narrowest standard kitchen cabinet. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `machine : CoffeeMachine` | `width : LengthValue` | `width <= 300 [mm]` |

## Part requirements

What each part shall do, derived from what the machine shall do.

### Heater power

| ID | Statement | Status |
|:---|:---|:---|
| PART-1 | The thermoblock shall draw at most 1300 W. | — |

| Defined by | Subject | Attributes | Require constraints |
|:---|:---|:---|:---|
| [PowerLimit](../requirements.sysml#L32) | `thermoblock` | `actual : PowerValue`<br>`limit : PowerValue = 1300 [W]` | `actual <= limit` |

### Pump power

| ID | Statement | Status |
|:---|:---|:---|
| PART-2 | The pump shall draw at most 60 W. | — |

| Defined by | Subject | Attributes | Require constraints |
|:---|:---|:---|:---|
| [PowerLimit](../requirements.sysml#L32) | `pump` | `actual : PowerValue`<br>`limit : PowerValue = 60 [W]` | `actual <= limit` |

### Grind time

| ID | Statement | Status |
|:---|:---|:---|
| PART-3 | The grinder shall grind a 16 g dose within 15 s. | TBC |

| Defined by | Subject | Attributes | Assume constraints | Require constraints |
|:---|:---|:---|:---|:---|
| [TimeLimit](../requirements.sysml#L25) | `grinder` | `actual : DurationValue`<br>`limit : DurationValue = 15 [s]`<br>`dose : MassValue` | `dose == 16 [g]` | `actual <= limit` |

## Traceability

### SystemRequirements

| ID | Requirement | Allocated to | Satisfied by | Verified by |
|:---|:---|:---|:---|:---|
| [REQ-1](#espresso-time) | Espresso time | — | [CoffeeMachine](../physical.sysml#L212): no value for actual | [Espresso timing test](../verification.sysml#L13) (Test) |
| [REQ-1.1](#heat-up-time) | &emsp;Heat-up time | [Thermoblock](../physical.sysml#L74) | through [REQ-1](#espresso-time): no value for actual | [Espresso timing test](../verification.sysml#L13) (Test) |
| [REQ-1.2](#brew-temperature) | &emsp;Brew temperature | [TemperatureController](../implementation.sysml#L104) | through [REQ-1](#espresso-time): no value for temperature | [Brew test](../verification.sysml#L24) (Test) |
| [REQ-1.3](#brew-pressure) | &emsp;Brew pressure | [WaterPump](../physical.sysml#L64) | through [REQ-1](#espresso-time): no value for pressure | [Brew test](../verification.sysml#L24) (Test) |
| [REQ-2](#freshly-ground-coffee) | Freshly ground coffee | [RecipeEngine](../implementation.sysml#L86), [Grinder](../physical.sysml#L93) | [CoffeeMachine](../physical.sysml#L212) | [Grind and dose test](../verification.sysml#L35) (Test) |
| [REQ-3](#dose-range) | Dose range | [BrewController](../implementation.sysml#L111), [BrewUnit](../physical.sysml#L103) | [CoffeeMachine](../physical.sysml#L212): no value for dose | [Grind and dose test](../verification.sysml#L35) (Test) |
| [REQ-4](#milk-from-the-carton) | Milk from the carton | [MilkTube](../physical.sysml#L115), [SteamWand](../physical.sysml#L125) | [CoffeeMachine](../physical.sysml#L212) | [Milk and menu demonstration](../verification.sysml#L47) (Demonstration) |
| [REQ-5](#water-capacity) | Water capacity | [WaterTank](../physical.sysml#L57) | [CoffeeMachine](../physical.sysml#L212): met, 1.9 L ≥ 1.5 L | [Capacity inspection](../verification.sysml#L58) (Inspection) |
| [REQ-6](#bean-capacity) | Bean capacity | [BeanHopper](../physical.sysml#L86) | [CoffeeMachine](../physical.sysml#L212): met, 280 g ≥ 250 g | [Capacity inspection](../verification.sysml#L58) (Inspection) |
| [REQ-7](#choice-of-beverage) | Choice of beverage | [UiApp](../implementation.sysml#L77), [TouchDisplay](../physical.sysml#L148) | [CoffeeMachine](../physical.sysml#L212): met, 109 mm ≥ 100 mm | [Milk and menu demonstration](../verification.sysml#L47) (Demonstration) |
| [REQ-8](#safety) | Safety | — | [CoffeeMachine](../physical.sysml#L212) | [Safety test](../verification.sysml#L69) (Test) |
| [REQ-8.1](#brew-group-interlock) | &emsp;Brew group interlock | [BrewController](../implementation.sysml#L111) | through [REQ-8](#safety) | [Safety test](../verification.sysml#L69) (Test) |
| [REQ-8.2](#dry-run-cut-off) | &emsp;Dry-run cut-off | [TemperatureController](../implementation.sysml#L104) | through [REQ-8](#safety): no value for actual | [Safety test](../verification.sysml#L69) (Test) |
| [REQ-9](#mains-power) | Mains power | [MainsSupply](../physical.sysml#L156) | [CoffeeMachine](../physical.sysml#L212): no value for actual | [Power analysis](../verification.sysml#L81) (Analysis, Test) |
| [REQ-10](#machine-width) | Machine width | — | [CoffeeMachine](../physical.sysml#L212): met, 280 mm ≤ 300 mm | [Capacity inspection](../verification.sysml#L58) (Inspection) |

### Part requirements

| ID | Requirement | Derived from | Satisfied by | Verified by |
|:---|:---|:---|:---|:---|
| [PART-1](#heater-power) | Heater power | [REQ-9](#mains-power) | [Thermoblock](../physical.sysml#L74): no value for actual | [Power analysis](../verification.sysml#L81) (Analysis, Test) |
| [PART-2](#pump-power) | Pump power | [REQ-9](#mains-power) | [WaterPump](../physical.sysml#L64): no value for actual | [Power analysis](../verification.sysml#L81) (Analysis, Test) |
| [PART-3](#grind-time) | Grind time | [REQ-1](#espresso-time) | [Grinder](../physical.sysml#L93): no value for actual | [Grind and dose test](../verification.sysml#L35) (Test) |
