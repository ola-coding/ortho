<!-- Notes for ortho 1.2.1: the Release workflow puts them above the list of pull requests, but only while this first line names the version it releases. -->
ortho 1.2.1 reads SysML v2 more exactly as the standard has it: it reads valid models that 1.2.0 refused, and reports misspelled and missing names in many more places.

## Before you upgrade

A model that 1.2.0 passed may now have errors, and a model with errors is not drawn. Each error is something SysML v2 forbids and ortho failed to report. Our three examples, also as earlier releases had them, get no new errors and are drawn the same.

- **A library name whose package is not imported.** `Real`, `GeneralView`, the units and keywords such as `#derivation` are the standard library's. The error says which line to add, such as `private import ScalarValues::*;`.
- **A misspelled name** where 1.2.0 did not look: after `:>` and `:>>`, in values and expressions, and in keywords and annotations.
- **An unknown unit,** such as `1.9 [l]` for `1.9 [L]`, is now the error `unresolved-name`, where it was the warning `wrong-unit`.
- **The effect of a transition** is written `do heat`, not `do perform heat`. 1.2.0 read only the second, which is not SysML v2.

## Fixed

- **Valid SysML v2 that 1.2.0 refused:**
  - a flow or a message that carries a feature, `flow of hot : Water :> drinks from pump.water to heater.water;`
  - a state's own action named from outside the state, `machine.brewing.warm`
  - what the library gives every part, port and action, such as `pump.ownedPorts`
  - a transition that accepts a signal from another package, `accept Signals::Start`
  - `metadata brakes defined by Safety;`
- **In the editor,** Go to Definition, Find References and Rename also reach the names in values and expressions.
- **Large models** are checked several times faster.
- **The VS Code extension** carries a minimatch without its known vulnerabilities.

Agents need the new rules too: run `ortho init --force` to update your AI instructions.

## Get it

- **VS Code:** update the Ortho extension from the Marketplace or Open VSX; it carries ortho 1.2.1.
- **Command line:** `cargo install ortho`, or download an archive below for Linux, Windows or macOS (SHA-256 sums in `SHA256SUMS`).
- **In CI,** pin the version, `releases/download/v1.2.1/`: views may be redrawn in any release.
