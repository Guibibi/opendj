## MODIFIED Requirements

### Requirement: Hot cue pads
Each deck SHALL have 16 hot cues in two banks of eight: A (hot cues 1 to 8) and B (9 to 16), chosen by the deck's `hotcue_page` (0 or 1). On HOT CUES the pads SHALL be the chosen bank's hot cues in their colours, showing names when set. Bank B's default colours SHALL be bank A's.

#### Scenario: Pad shows cue colour
- **WHEN** hot cue 3 is set with a green colour
- **THEN** pad 3 is green

#### Scenario: Bank B
- **WHEN** bank B is chosen and the first pad is pressed on an empty slot
- **THEN** hot cue 9 is set at the play position

#### Scenario: Imported cues
- **WHEN** a track imported with 12 hot cues is loaded and bank B is chosen
- **THEN** the first four pads show hot cues 9 to 12

#### Scenario: One bank everywhere
- **WHEN** B is chosen on the deck
- **THEN** `hotcue_page` is 1, and a controller's hot cue pads play hot cues 9 to 16 too
