# Proposal

Planned for: **v0.9.7 · More test releases before 1.0** (issue #1307)

## Why

Map mode binds a control well but shows nothing of what is mapped: the bar says what the last control learned and that's it. To see, change or remove a mapping the DJ has to leave Map mode for the Controller Editor, whose list is grouped by function and built for reading a whole Mixxx mapping rather than for mapping by hand. A user request (2026-12-02), after comparing Ableton Live's MIDI Mappings table, djay Pro's MIDI list and Arturia's MIDI panel, and the Map MIDI sidebar in the SMAYKDJ fork (mapped list, hover both ways, remove, SHIFT layer, lights, backup).

## What Changes

- **Map mode column.** While Map mode is on, a full-height column on the right lists every mapped control of the controller in use as a table: **Ch | Control | Target | Action | Light**, sorted by channel. Control shows the note name (`D#2`) or `CC 21`, with a SHIFT chip for the shift layer and an icon for the control type (button, fader, knob, jog). Above it: the controller and mapping, a Normal | SHIFT switch, search and target chips with counts (All, Deck 1-4, Mixer, Library, FX). The column can be collapsed with ›.
- **Learn toggle.** ● Learn in the column header turns the on-screen overlay on and off. Learning: a dashed outline marks a control that can be mapped, filled lilac one that is mapped. The row just learned flashes and the bar says what it now does, with Undo and Keep both. With Learn off the table can be read and edited without the overlay.
- **Hover both ways.** Pointing at a row lights its control on screen; pointing at a control lights its row. × on a row removes that mapping.
- **Show Advanced.** A drawer for the selected row with the options the Controller Editor already edits (type, acts on, button mode, invert, only when, does) plus pick-up, smoothing, speed for endless knobs, and range (min/max).
- **Lights.** A Light column shows what the button's light does: a swatch for one colour, dim/bright, a ring for knob rings, the cue colour for RGB pads, hollow for a light not linked. Clicking it opens a popover: what it follows, on and off colour from the colours the controller can show, Test light, None. Each controller's profile says what each light can do and how to send it.
- **Where it opens.** A Controller row in the Master panel (status, controller · mapping, MIDI Map button), a MIDI Map menu item with a shortcut, and the Controller Editor. Nothing in the top bar.
- **Backup.** Starting Map mode keeps a copy of the mapping in use; Restore backup… in the Mapping menu puts it back.
- **Settings uses the same table.** The Controller Editor keeps the controller picture on the left (mapped filled, free dashed, selected glowing; press to find) and shows the same table and drawer on the right, replacing the Controls, Lights and Options tabs and the function-grouped list.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `controllers`: the Map mode table, learn toggle, row editing in Map mode, lights, backup; the Controller Editor's list.

## Out of Scope

- A MIDI button in the top bar.
- Export from the column (exports stay under File › Export).
- HID controllers.

## Impact

`crates/app/ui/mapmark.slint` (overlay, column, table), `crates/app/src/map_mode.rs`, `crates/app/src/controller_editor.rs` and `controller_editor.slint`, `toppanels.slint` (Master panel row), `app_menu.rs`, `crates/controllers` (view rows for the table, pick-up/smoothing/range per binding, light capabilities per profile).

Credit: the Map MIDI sidebar idea and first take come from Smayk Cavalcante's SMAYKDJ fork; ported by hand with credit.
