# ReqIF files for the tests of `ortho import`

All three are written for ortho, each item with a comment saying what it tests.

- **every-rule.reqif** has an item, link or attribute for each rule of the
  import.
- **doors.reqif** and **polarion.reqifz** are shaped as DOORS and Polarion
  export, from what exports published on GitHub showed. A `.reqifz` is a zip
  of one `.reqif`; `unzip -p polarion.reqifz` shows it.
