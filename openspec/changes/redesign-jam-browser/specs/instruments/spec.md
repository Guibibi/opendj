## ADDED Requirements

### Requirement: Jam browser column
The Jam source SHALL list instruments and presets in one narrow column with, from the top, a search field and a starred-only button, Instruments and Presets buttons, filter menus and a list. Presets SHALL list every preset of every instrument; Instruments SHALL list one row per instrument.

#### Scenario: Finding a warm pad
- **WHEN** Presets is shown, Pad is picked under Sound type and Warm under Character
- **THEN** the list shows only presets tagged Pad and Warm, from every instrument, with the count above it

### Requirement: Filter menus
The filter menus SHALL be, in order, Sound type, Genre, Style, Character, Instrument and Maker, each folding open as a group of chips. A closed menu SHALL show the chips picked in it on its header and nothing else. Each menu SHALL offer only values that still match the other picks and the search. Sound type, Genre, Style and Character SHALL use Arturia's lists, so its presets and openDJ's share one set of tags; picking a sound type SHALL show its sub-types as an indented row of chips inside the Sound type menu.

#### Scenario: Sub-types under a picked type
- **WHEN** Keys is picked under Sound type
- **THEN** Keys' sub-types (Bells, Mallets, ...) that some preset has show as chips under the types, and picking Bells narrows the list to Keys presets of that sub-type

#### Scenario: Closed menu with picks
- **WHEN** House and Ambient are picked under Genre and the menu is closed
- **THEN** its header shows House and Ambient as chips

#### Scenario: Closed menu with no picks
- **WHEN** nothing is picked under Style and the menu is closed
- **THEN** its header shows only its name

### Requirement: Loading from the column
Clicking a row SHALL select it; double-clicking SHALL load it on a free deck; dragging it onto a deck SHALL load it there.

#### Scenario: Double-click
- **WHEN** a preset row is double-clicked and deck B is free
- **THEN** deck B plays that preset

### Requirement: One row per plugin
A plugin ticked in more than one format SHALL show as one row, in the format picked on its row, else the preferred format from Settings › Plugins › Instruments (VST3 unless set), and its own presets SHALL list once, from that format. The selected row SHALL offer its formats to pick from.

#### Scenario: Plugin in two formats
- **WHEN** Pigments is ticked as VST3 and AU and VST3 is preferred
- **THEN** the Instruments list shows one Pigments row, and selecting it shows VST3 and AU to pick
