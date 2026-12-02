## ADDED Requirements

### Requirement: Mapping downloads
opendj.app SHALL offer every bundled MIDI mapping as a download on its controller page: a zip holding the `.midi.xml`, the script files it names and `common-controller-scripts.js`.

#### Scenario: Download a mapping
- **WHEN** a DJ opens a controller's page on opendj.app
- **THEN** a Download mapping link gives a zip that Add mapping from file takes as it is

### Requirement: Add mapping from file
Settings › Controllers SHALL have Add mapping from file…, which takes a `.zip` or a `.midi.xml` picked in the system's open panel, copies the mapping and its scripts into the `added-mappings` folder in openDJ's settings folder and finds controllers again. The controller list SHALL read that folder after the bundled mappings, and an added mapping SHALL win over a bundled one of the same name. Only plain file names ending in `.midi.xml` or `.js` SHALL be copied out of a zip. openDJ SHALL never download a mapping by itself. Settings › Controllers SHALL also link to opendj.app's controllers page.

#### Scenario: Controller with no bundled mapping in Lite
- **WHEN** a DJ downloads the Numark Mixtrack Platinum FX mapping from opendj.app and adds it in openDJ Lite with the controller plugged in
- **THEN** the controller shows in Settings › Controllers with that mapping and works without a restart

#### Scenario: Zip with other files
- **WHEN** a picked zip holds a file in a folder or one that isn't a mapping or script
- **THEN** that file is not copied
