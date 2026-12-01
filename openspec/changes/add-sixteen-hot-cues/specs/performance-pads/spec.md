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

## ADDED Requirements

### Requirement: Pad page options column
A column of two buttons, one per pad row, SHALL sit left of each pad page's pads on every deck, the tabs keeping the same room so they stay over the pads. Each page SHALL put its options there: Hot cues A | B (the bank), Sampler A | B (slots 1-8 or 9-16), Beat jump ×2 | ÷2 (every jump doubled or halved, from full size down to a quarter), Beat loop and Loop roll Loop | Roll (which page the tab shows), and Key shift Match | Orig (the key that mixes with the other deck, or the track's own). Other pages SHALL leave the column blank, so the pads keep their place.

#### Scenario: Flip the bank
- **WHEN** B is clicked on the Hot cues page
- **THEN** B is filled like an open tab and the pads show hot cues 9 to 16

#### Scenario: Halve the jumps
- **WHEN** ÷2 is clicked on the Beat jump page
- **THEN** the pads jump 2, 4, 8 and 16 beats

#### Scenario: Pads stay put
- **WHEN** the tab changes from Hot cues to Pad FX 1
- **THEN** the column is blank and the pads keep their size and place
