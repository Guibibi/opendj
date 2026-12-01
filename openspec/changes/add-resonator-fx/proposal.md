# Proposal

Planned for: **v0.9.7 · More test releases before 1.0** (a user request after a review of custom firmwares for a small FM synth, issue #1255, 2026-12-01)

## Why

Several open firmwares for small synths borrow Mutable Instruments' Rings: a bank of tuned resonant modes that an input strikes, so any sound rings on like a string, a bar or a bell. Fed with a track, it gives DJs a tonal wash for breakdowns and transitions that no other built-in effect makes. openDJ already depends on `mi-plaits-dsp` (MIT, for the Groove Box kits), which carries Plaits' copy of Rings' modal resonator, so the effect needs no new dependency and no GPL-3 code.

## What Changes

- A new built-in effect, **Resonator** (`loaded_effect` 23), listed with the reverbs: 24 modes from `mi-plaits-dsp`'s resonator, left and right banks struck at different points for width, the lowest bass filtered out before them.
- The modes are tuned to the root of the target's key as it plays now (the main deck's for the main mix), C3 to B3; C when there is no key. The effect rack takes each target's key root once per buffer.
- Knobs: Structure, Brightness, Decay, Send; the FX bar's knob drives Send.
- The resonator runs on 16-frame blocks, so its ringing comes a third of a millisecond late; the dry signal is untouched.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `effects`: the Resonator effect

## Out of Scope

- A sympathetic-strings mode (strings tuned to the key's chord).
- A resonator instrument for instrument decks.

## Difficulty

**Small: one PR.**

## Performance

24 band-pass modes per channel while the effect sounds, computed per 16-frame block; nothing when it is off.
