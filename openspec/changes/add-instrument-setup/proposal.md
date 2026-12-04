# Proposal

Planned for: **v0.9.7**. A user request (2026-12-01) after a mockup.

## Why

The Jam list shows every bundled hardware synth profile (MicroFreak, MiniFreak, Moog Messenger) whether the DJ owns it or not, and a synth can only be set up from the deck's SETUP panel after it is loaded. A DJ with one synth sees three; a synth without a profile can't be played at all. More profiles are coming (M-VAVE FM-1), so the list will only get longer.

## What Changes

- **Settings › Instruments**: a new page, after Controllers, listing the instruments the DJ owns. **+ Add instrument** picks a bundled profile or **Other MIDI instrument**. Each row shows a star, the name, plugged in or not, and the audio input; clicking it opens the same setup the deck's SETUP panel has (MIDI out, channel, interface and input, gain and limiter, latency, clock) plus Remove. Both edit the same setup.
- **Plugged in, not added**: when a known synth's MIDI port appears and it isn't added, the page shows one line offering to add it.
- **Other MIDI instrument**: any MIDI synth without a profile, named by the DJ, mono or stereo. It plays notes and clock and gets knobs later with CC learn (task 2.3 of add-hardware-synth-source).
- **Jam list**: hardware synths listed are only the added instruments, and "+ Add a hardware synth" under the Instruments list opens Settings › Instruments. Synths set up before this change count as added.
- **Favorites | All**: the Jam list's star filter becomes two tabs, as in the FX picker. Favorites opens first once anything is starred; it starts with Groove Box, Looper and each instrument added; a reset puts those back.
- **M-VAVE FM-1** profiles (Beta, untested on hardware): the stock firmware and the Felucca/SLOOP firmwares, which use different CC charts.
- **openDJ Studio**: the External Instrument picks from the same list (later step).

## Capabilities

### Modified Capabilities

- `instruments`: hardware synths and other MIDI instruments are added in Settings before they show in the Jam list; the Jam list has Favorites.

## Impact

- App: `prefs/instruments.rs` (the page), `hardware_synths.rs` (added list, Other MIDI instruments as generic profiles, setup shared with Settings), `instruments.rs` and `instruments.slint` (Jam list sections, Favorites | All).
- Studio engine: FM-1 profiles in `synths/`.
