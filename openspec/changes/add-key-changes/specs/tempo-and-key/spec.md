## ADDED Requirements

### Requirement: Key changes within a track
Analysis SHALL find where a track moves to another key: one key signature per bar, a key and its relative minor counting as one, at least 8 bars in each key, and a change within 2 bars of a phrase start moved onto it. A move to a neighbouring key on the Camelot wheel (a fifth away) SHALL NOT count, nor a part whose key only narrowly beats the key before it or sounds faint next to the rest of the track (a drum-only stretch). A track that stays in one key, or moves only in those ways, SHALL have no key changes. When analysis found the track's key, the key the library lists SHALL be the first part's.

#### Scenario: A last chorus a semitone up
- **WHEN** a track in C major moves to D♭ major at bar 73
- **THEN** it has two key parts, 8B from the start and 3B from bar 73, and the library lists 8B

#### Scenario: Relative minor
- **WHEN** a track moves between C major and A minor
- **THEN** it has no key changes

#### Scenario: A loop that sits on its fourth chord
- **WHEN** a track in E minor spends 24 bars on an A minor chord
- **THEN** it has no key changes

#### Scenario: A key from tags
- **WHEN** a track whose key came from its tags changes key
- **THEN** the library still lists the tagged key

## MODIFIED Requirements

### Requirement: Key display
The deck SHALL show the key it is actually playing (after shifts, and after tempo when key lock is off), in Camelot notation by default or as note names per Settings › Analysis "Key notation". In a track that changes key, it SHALL be the key of the part under the playhead, and KEY match, key match on load and the browser's comparisons with the playing deck SHALL use that key.

#### Scenario: Shifted key shown
- **WHEN** a track in 8A is shifted up one semitone
- **THEN** the deck shows 3A

#### Scenario: Playing past a key change
- **WHEN** a deck plays past a change from 8B to 3B
- **THEN** its header shows 3B, and KEY match on the other deck matches 3B
