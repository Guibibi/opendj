# Proposal

Planned for: **v0.9.7** (issue #1340)

## Why

Some tracks change key part-way: pop songs go up a semitone for the last chorus, a bridge sits in another key. openDJ gives each track one key, so the deck, KEY match, key matching on load and the browser's harmonic marks are wrong once the key moves. No common DJ app marks key changes within a track. A prototype on the key network openDJ already ships found every change in a track with four semitone rises, to the bar, and none in single-key tracks.

## What Changes

- **Key over time in the analysis.** The key network runs once over the whole track and keeps its 24 scores for every 1.6 s (cached with the analysis; tracks analysed before get them the next time they load). The network's spectrogram is always built, whichever key detector is chosen.
- **Key parts.** Each bar takes the scores it covers; a key and its relative minor count together as one key signature (they share their notes, so a move between them is no change for mixing). A Viterbi pass picks one signature per bar with a price on each change and at least 8 bars per key; a change within 2 bars of a phrase start moves onto it. Moves to a neighbouring key on the wheel never count (a long stretch on a loop's fourth or fifth chord looks just like one, and the keys mix anyway), nor a part whose key only narrowly beats the one before or sounds faint (drum-only stretches). Each part takes the major or minor its bars lean to. Found on load, kept as key markers on the loaded track, never stored in the library.
- **The deck plays the key of the part under the playhead.** The deck header's key, KEY match, key match on load, and the browser's harmonic marks against the playing deck follow it.
- **The browser keeps one key per track:** the first part's (where a mix comes in). A key from tags, an import or the DJ stays as it is.
- **Overview labels.** Above each deck overview, the new key at every change, in its key colour and the chosen key notation (Camelot or note names).
- **Phrase flag chip.** On the large waveforms, the new key joins the phrase flag at the change ("1 Bridge 3B"), or gets a tab of its own where no phrase starts nearby.

## Out of scope

- A key match that follows the other deck's next key change on its own.
- A countdown to the next key change, and a mark in the browser for tracks that change key.
- Storing key parts in the library or exports.

## Capabilities

### Modified Capabilities

- `tempo-and-key`: key changes within a track, the key at the playhead.
- `waveforms`: key labels on the overviews and large waveforms.

## Impact

- Engine: `keynet.rs` (`timeline`, `overall`), `analysis.rs` (spectrogram always, `key_timeline`), `track.rs` (`KeyTimeline`, `MarkerKind::Key`), `cache.rs` (stored after the beats), new `key_changes.rs`, `loader.rs` (backfill, key markers on load), `engine.rs` (the deck's key follows the part playing).
- Waveform renderer: key labels on phrase flags and tabs.
- App: overview key labels in `deck.slint`, filled in `main.rs`.
