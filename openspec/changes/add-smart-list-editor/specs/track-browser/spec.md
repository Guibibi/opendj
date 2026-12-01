## ADDED Requirements

### Requirement: Smart list rules
Edit Rules… on a smart list, and New Smart Playlist, SHALL open a rule editor over the browser: the list's name, Match all or any, one row per rule (field, operator, value), + Rule, + Group for one level of rules with their own all or any, and Limit to N tracks picked by a sort. Values SHALL be picked as in the filter bar, never typed as search syntax. While editing, the track list SHALL show what the rules find, with a count; Save keeps the rules and Cancel leaves the list as it was. "As search text" SHALL show the search the rules make and accept edits to it; terms the rows can't show SHALL stay as a Search text row.
In the tree a smart list SHALL show its own icon and its count, with a small green dot when it follows the playing deck. Above a smart list's tracks the header SHALL show its rules in short with Edit Rules….

#### Scenario: Build a list without typing syntax
- **WHEN** the DJ adds a BPM rule "is between 124 and 128" and a Genre rule "is any of Melodic House, Deep House" and presses Save
- **THEN** the smart list holds those tracks and its search reads `bpm:124-128 (genre:="Melodic House" | genre:="Deep House")`

#### Scenario: Preview before saving
- **WHEN** the DJ changes a Rating rule from 4 to 5 stars in the editor
- **THEN** the track list and count behind the editor change at once, and Cancel brings the list back as it was
