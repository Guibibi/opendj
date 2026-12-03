## ADDED Requirements

### Requirement: Shared controls
The window SHALL use one set of controls: a round power button only for turning a whole unit on (an FX slot, an instrument deck, Automix); a pill pressed to switch a setting on or off or to step through two or three choices, showing only the current word; a `‹ value ›` stepper whose value opens a titled list; a value pill with ▾ for long lists; and arc knobs. Menus that pick a value SHALL carry a title naming what is chosen; in every menu the current choice SHALL show in white on a tinted row, and the row under the pointer in lilac. Section titles SHALL use a condensed face. Their colours and sizes SHALL come from `Theme`.

#### Scenario: Switching a setting
- **WHEN** the DJ presses the Slip pill on a deck
- **THEN** it turns lilac and Slip is on; pressing again turns it grey and Slip is off

#### Scenario: Stepping a choice
- **WHEN** the DJ presses › on the pad mode stepper showing Hot Cues
- **THEN** the pads switch to the next page, and pressing the words "Hot Cues" instead opens the titled Pads list

#### Scenario: Menu rows
- **WHEN** the DJ opens the Groove Box's Kit menu
- **THEN** it is titled Kit, the kit playing is ticked in white on a tinted row, and the row under the pointer turns lilac

#### Scenario: Effect menu
- **WHEN** the DJ opens an FX slot's effect menu
- **THEN** it is titled with the slot, offers None, and shows the effects in two columns of kinds, each with its kind's icon and the current one in white on a tinted row

#### Scenario: Master knob
- **WHEN** the DJ right-clicks the master knob at the top right
- **THEN** the Master panel opens under it, and turning the knob sets the master level with its meters beside it

### Requirement: Buttons, segments and chips by what they do
A control SHALL look like what it does. Picking one of a few (Settings choices and tabs, Groove Box views, the plugin panel's Display | Controls, a 4-Deck strip's crossfader side, the Controller Editor's tabs) SHALL use joined segments: one dark track with the picked part filled grey. Something switched on or off (Sync, Key lock, Quantize, Slip, mute, Automix Repeat and Keep Going) SHALL be a button filled lilac while on and grey while off, with no outline. An action (Reset, Undo, Cancel, Pause all, Open…, Retry failed, Download) SHALL be a plain grey button that never turns lilac. Chips that narrow a list (the filter bar, Settings chip rows, Map MIDI targets, Soulseek's search choices) SHALL be grey while off and a soft lilac tint while on, with no border. Small badges (file and plugin formats, row tags) SHALL be one size: 16 px tall with 10 px text.

#### Scenario: Picking a Settings choice
- **WHEN** the DJ picks Light for Appearance in Settings
- **THEN** Dark, Light and Match system sit in one track and Light fills grey

#### Scenario: Switching Slip
- **WHEN** the DJ presses Slip on a deck
- **THEN** it fills lilac; pressing again turns it grey

#### Scenario: An action button
- **WHEN** the Soulseek downloads have failed ones
- **THEN** Retry failed shows as a grey button, not a chip

