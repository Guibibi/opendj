# Proposal

Planned for: **v0.8 · From the booth to the studio**

## Why

Turning a set into an Ableton Live set lets a DJ edit the mix, make a radio show or a release from it, or rework a set list as a studio arrangement. No other DJ app exports to Live (DJ.Studio, a mix editor, does), and the recorder already logs every control change for this.

## What Changes

- Step 0 (done early): the recorder's control log also holds each loaded deck's place in its track, once a second and whenever it jumps (hot cue, waveform seek, loop going round), and the loop, cue point and hot cue positions. Before this, seeks on the waveform were not in the log, so a set could not be rebuilt past one.
- Steps 1 to 3 (a History set, list or recording as a Live set, and the full rebuild from the control log) moved to add-opendj-studio on 2026-11-29. openDJ Studio opens a recording or set list as an Arrangement and writes the .als from there (Live 11.0 schema, version string and device XML copied from sets Live saved), so the DJ can edit before exporting. This change ends with step 0.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mix-recording`: deck places and cue positions in the control log

## Out of Scope

- openDJ effects and plugins recreated as Live devices beyond EQ Three and Auto Filter.
- Per-deck pre-fader audio in recordings (belongs with add-deck-outputs; the rebuilt set uses the original files).
- Reading .als files back. DAWproject (not read by Live) could later reuse the same timeline.

## Impact

engine recorder (step 0). The .als writer is now in openDJ Studio (add-opendj-studio).
