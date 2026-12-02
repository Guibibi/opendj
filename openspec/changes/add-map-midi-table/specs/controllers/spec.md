## ADDED Requirements

### Requirement: Map mode table
While Map mode is on, openDJ SHALL show the controller's mapped controls as a table with channel, control (note name or CC number, with the shift layer marked), target, action and light, sorted by channel, filterable by target, layer and search, in a column that can be collapsed.

#### Scenario: See what is mapped
- **WHEN** the DJ opens MIDI Map from the Master panel with a DDJ-FLX4 plugged in
- **THEN** a column lists its mapped controls, deck 1's PLAY as `1 · D#2 · Deck 1 · Play / Pause`

#### Scenario: Learn fills the table
- **WHEN** Learn is on, the DJ clicks deck 1's SYNC on screen and presses a controller button
- **THEN** a row for that button doing Sync on Deck 1 appears and flashes, and the bar offers Undo

### Requirement: Learn toggle and overlay
The column SHALL have a Learn toggle; with it on, every mappable control on screen SHALL show a dashed outline when free and a filled tint when mapped, and with it off no overlay SHALL show.

#### Scenario: What's left
- **WHEN** Learn is on and pads 1-2 are mapped but pads 3-8 are not
- **THEN** pads 1-2 are filled lilac and pads 3-8 have a dashed outline

### Requirement: Hover and remove
Pointing at a row SHALL highlight its on-screen control and pointing at a mapped control SHALL highlight its row; × on a row SHALL remove that mapping, undoably.

#### Scenario: Remove a mapping
- **WHEN** the DJ clicks × on the row for CC 23 · Filter · Deck 1
- **THEN** the knob no longer moves deck 1's filter and Undo brings it back

### Requirement: Mapping backup
Starting Map mode SHALL keep a copy of the mapping in use, and Restore backup… SHALL put that copy back.

#### Scenario: Undo a session
- **WHEN** the DJ maps several controls and then picks Restore backup…
- **THEN** the mapping is as it was when Map mode started
