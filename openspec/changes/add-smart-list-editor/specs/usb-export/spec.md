## ADDED Requirements

### Requirement: Smart lists on a stick
A smart list exported to a Pioneer stick SHALL be written as the tracks it finds at export time, as players can't run rules, and the export summary SHALL say how many smart lists were written that way. A smart list that follows the playing deck SHALL be left out, with a note. On an Engine DJ stick a smart list SHALL be written as an Engine smart list when every rule has an Engine equivalent, otherwise as a fixed list.

#### Scenario: Pioneer snapshot
- **WHEN** the folder "Gigs" with two playlists and the smart list "Peak time" is exported to a Pioneer stick
- **THEN** the stick has three playlists, "Peak time" with the tracks it found then, and the summary says one smart list was fixed

#### Scenario: Deck-following list
- **WHEN** "Mixes with deck" is in the exported folder
- **THEN** it is left out and the summary says why
