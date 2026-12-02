## ADDED Requirements

### Requirement: Phase meter
The phase meter SHALL be off by default and switched on by a Phase meter setting in Settings › Decks; the tempo guide SHALL follow the same setting. While it is on, in the 2-Deck layout each deck SHALL show, under its overview, a line spanning half a beat early to half a beat late with a marker at the deck's beat offset from its reference deck, colored by how close it is. The reference deck SHALL be the sync leader, else another playing deck. Tracks at half or double the reference tempo SHALL be compared beat for beat at the matching multiple. When the deck sits whole beats off the reference's bar, a readout SHALL say how many beats; otherwise no number SHALL show. The reference deck's own line SHALL be muted and labelled MASTER.

#### Scenario: Off by default
- **WHEN** the Phase meter setting has never been changed
- **THEN** no phase line, readout or tempo arrows show

#### Scenario: A deck drifting late
- **WHEN** deck 1 plays 18 ms behind the master deck's beats, on the same beat of the bar
- **THEN** deck 1's marker sits right of centre, toward LATE, in yellow, with no readout

#### Scenario: A deck dropped a beat off
- **WHEN** deck 2's downbeats land on the master deck's second beat
- **THEN** deck 2's readout says +1 BEAT

#### Scenario: The master deck
- **WHEN** deck 1 is the sync leader
- **THEN** deck 1's line is muted and labelled MASTER

### Requirement: Tempo guide
Beside the phase meter each deck SHALL show an up and a down arrow; the arrow pointing the way the deck's tempo fader must move to match the reference deck's tempo SHALL light, following the fader direction setting, and neither SHALL light within 0.05 BPM.

#### Scenario: A slower deck with faders that speed up going down
- **WHEN** deck 1 runs at 139.6 BPM against a 140.1 BPM master and the tempo faders speed up going down
- **THEN** deck 1's down arrow lights

### Requirement: Beat counter in the strip
In the 2-Deck layout the beat counter SHALL show in the strip under the overview, on the side next to the mixer, and not beside the title. It SHALL show only while the overview's phrases are shown; when neither it nor the phase meter shows, the strip SHALL hide and the overview SHALL take its room.

#### Scenario: Countdown only
- **WHEN** the deck is 10 bars from a Drop
- **THEN** the strip shows "↓ 10 › DROP" in the Drop's color, the beat number, and the current phrase's name over the beat dots, without the phrase.bar.beat count

#### Scenario: Phrases off
- **WHEN** the beat counter is set to Beats
- **THEN** the strip shows the beat number and BEAT over the beat dots, without the countdown

#### Scenario: Phrases hidden
- **WHEN** the overview's phrases are hidden and the phase meter is off
- **THEN** the strip does not show and the overview fills its room
