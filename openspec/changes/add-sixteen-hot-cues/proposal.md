# Proposal

Planned for: **v0.9.7 · More test releases before 1.0** (a user request after mockups, issue #1276, 2026-12-01)

## Why

openDJ keeps 8 hot cues per deck, while other DJ apps and CDJ hot cue banks give 16. Tracks imported from rekordbox, Traktor, Mixxx, djay and VirtualDJ already keep their cues 9 to 16 in the library, but the deck, the waveforms and the controllers can't reach them.

## What Changes

- Every deck has 16 hot cues in two banks of eight: A (1-8) and B (9-16). A new deck control, `hotcue_page` (0 or 1), says which bank the HOT CUES pads show and play, as `sampler_page` does for the sampler.
- The deck's A | B bank buttons (the pad side column, from the 2-Deck deck redesign, issue #1302) set `hotcue_page`, so the screen, the keyboard and a controller share one bank.
- Waveform and overview flags show hot cues 9-16. Bank B takes bank A's default colours.
- Pioneer USB export writes hot cues A-H as before and 9-16 as memory cues, since players show 8 hot cues per track. rekordbox XML export already does the same.
- DDJ-FLX4: the HOT CUE pads play and light the deck's bank, and pressing HOT CUE again while in hot cue mode flips the bank.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `performance-pads`: 16 hot cues in two banks.
- `controllers`: the hot cue bank on the DDJ-FLX4.

## Out of Scope

- The phone remote's pads, which stay on hot cues 1-8 (its overview marks show all 16).
- Prep's hot cue pads, which stay on 1-8.
- The side column's look and its other options, which come with the deck redesign (issue #1302).

## Difficulty

**Small: one PR** for the engine, waveforms, export and the DDJ-FLX4, plus the bank buttons wired to `hotcue_page` with the deck redesign, and a check on a DDJ-FLX4.

## Performance

Nothing per frame beyond 8 more hot cues in the engine's per-block loop and the waveform shader.
