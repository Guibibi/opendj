## ADDED Requirements

### Requirement: Key change labels
A track that changes key SHALL show each new key, in its key colour and the chosen key notation: above the deck overview at the change, and on the large waveform on the phrase flag at the change, or on a tab of its own where no phrase starts within 2 beats.

#### Scenario: Labels on a track that changes key
- **WHEN** a track moving from 8B to 3B at a Bridge phrase is loaded
- **THEN** its overview shows 3B above the change, and the large waveform's Bridge flag reads "Bridge 3B"

#### Scenario: Note names
- **WHEN** Key notation is set to note names
- **THEN** the labels read D♭ instead of 3B
