<!-- Notes for ortho 1.2.0: the Release workflow puts them above the list of pull requests, but only while this first line names the version it releases. -->
ortho 1.2.0 is about requirements: bring them in from the tool they are in, say who is responsible for each, and check them against the model's own numbers.

## Before you upgrade

`ortho check` has three new warnings, so a model that passed 1.1.0 may fail it, in CI too. The diagrams should look the same (all 46 of our examples' do), but a table of requirements may change, so if you commit what ortho writes, render it again.

- **`satisfier-not-subject`:** a part satisfies a requirement whose subject is something else, such as the whole machine. In SysML v2 a `satisfy` makes the part the requirement's subject, so the model said the part *is* the machine. Move the `satisfy` to the machine's part def, and write `allocate 'Water capacity' to water.tank;` beside it to say which part is responsible.
- **`wrong-unit`:** a value's unit doesn't fit its type, such as a volume in kilograms, or is missing or unknown.
- **`requirement-not-met`:** the values a `satisfy` gives a requirement don't meet its constraints.

## What's new

- **`ortho import`** reads requirements from DOORS, Polarion and other tools as ReqIF, and from Excel and CSV, and writes them as SysML v2 with their IDs, titles, status and derivations. It lists what it leaves out. It has been tested on files made in the shape these tools export, so if yours comes in wrong, please [open an issue](https://github.com/ola-coding/ortho/issues).
- **Requirements checked against the design.** Give a requirement's attributes their values where it is satisfied, `satisfy 'Water capacity' { attribute :>> capacity = water.tank.capacity; }`, and the table says *met, 1.9 L ≥ 1.5 L*, *not met*, or which value is missing. [How to write it](https://github.com/ola-coding/ortho/blob/main/LANGUAGE.md#requirements).
- **Who is responsible.** The table has an *Allocated to* column once a requirement is allocated, and each section of the document has a table of its own.
- **Units.** ortho knows the units of SysML v2's standard library, and those your model declares, `attribute <kHz> kilohertz : FrequencyUnit = kilo*Hz;`. For a wrong one it suggests a unit that fits.
- **One click goes down a level,** in the previews and on the site, where it took a double-click.
- **The three examples** follow all of this: `ortho init --example coffee-machine`.

Agents need the new rules too: run `ortho init --force` to update your AI instructions.

## Get it

- **VS Code:** update the Ortho extension from the Marketplace or Open VSX; it carries ortho 1.2.0.
- **Command line:** `cargo install ortho`, or download an archive below for Linux, Windows or macOS (SHA-256 sums in `SHA256SUMS`).
- **In CI,** pin the version, `releases/download/v1.2.0/`: views may be redrawn in any release.
