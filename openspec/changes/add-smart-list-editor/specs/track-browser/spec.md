## ADDED Requirements

### Requirement: Smart list rules
Above a smart list's tracks a Rules row SHALL show one chip per rule, the field named above it and the value on it. A chip SHALL open a popover with an operator and a value picked as in the filter bar (ticks with counts, ranges, stars, keys, dates), never typed as search syntax, and Remove Rule; **+** SHALL add a rule on any field. The track list and its count SHALL follow each change at once, and Undo SHALL take a change back. Match all or any SHALL apply to the whole row. The filter bar SHALL use the same chip and popover. Terms a chip can't show SHALL stay as a Search text chip.
The first chip SHALL be the scope, "In · …": Whole collection, Parent folder (the tracks in the lists under the folder the smart list sits in, following it when it moves), picked playlists or crates, or a stage. New Smart Playlist on a folder's or crate's menu SHALL start scoped to it.
Save on the filter bar SHALL ask for the smart list's name and folder before making it: the name field suggests one from the chips ("Electronic · 90-100 BPM"), selected so typing replaces it, and the folder starts on the one being browsed or the top level. The new list SHALL then be selected, the track list's header and the tree showing its new name.
In the tree a smart list SHALL show its own icon and its count, with a small green dot when it follows the playing deck.

#### Scenario: Build a list without typing syntax
- **WHEN** the DJ adds a BPM chip "is between 124 and 128" and ticks Melodic House and Deep House on a Genre chip
- **THEN** the list shows those tracks at once and its search reads `bpm:124-128 (genre:="Melodic House" | genre:="Deep House")`

#### Scenario: A smart list inside a crate
- **WHEN** the DJ picks New Smart Playlist on the crate "Yoga" and adds a BPM chip "less than 100"
- **THEN** the new list's first chip reads "In · Yoga" and it holds only Yoga tracks under 100 BPM

#### Scenario: Parent folder follows a move
- **WHEN** a smart list scoped to Parent folder is moved from "Yoga sets" into "Gigs"
- **THEN** it now finds tracks from the lists in "Gigs"

#### Scenario: Save the filter bar
- **WHEN** the filter bar has Genre Electronic and BPM 90-100 and the DJ presses Save
- **THEN** a popover asks for a name, suggesting "Electronic · 90-100 BPM"
- **WHEN** the DJ types "Downtempo dig" and presses Save
- **THEN** the smart list "Downtempo dig" is selected, the header title reads "Downtempo dig", its Rules row shows the same two chips, and the header shows no search text
