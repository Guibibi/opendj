## ADDED Requirements

### Requirement: Resonator effect
The effect list SHALL include a Resonator: the signal strikes a bank of tuned resonant modes that ring on after it. The modes SHALL be tuned to the root of the target's current key (the main deck's for the main mix, C without a key). Its parameters SHALL be Structure (string-like to bell-like), Brightness, Decay and Send, the meta knob driving Send. With Send at zero the signal SHALL pass through unchanged.

#### Scenario: Rings in key
- **WHEN** the DJ turns on the Resonator on a deck playing a track in A minor
- **THEN** the effect rings at A and its overtones

#### Scenario: Tail
- **WHEN** the music under the Resonator stops
- **THEN** the ringing fades over the Decay time instead of stopping at once
