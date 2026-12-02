## MODIFIED Requirements

### Requirement: Control log
Beside the recording, `<name>.controls.jsonl` SHALL hold one line per control change, stamped with the time in the recording, one line per track loaded on a deck, and `pos` lines with each loaded deck's place in its track: at least once a second and whenever the deck jumps. Loop, cue point and hot cue positions SHALL be logged when they change.

#### Scenario: Fader move logged
- **WHEN** a channel fader moves during a recording
- **THEN** the log has a `[ChannelN],volume` line with its time

#### Scenario: Seek logged
- **WHEN** the DJ clicks the waveform to jump to another place in the track during a recording
- **THEN** the log has a `pos` line for that deck with the new place, stamped with the time of the jump
