# Proposal

Planned for: **v0.9.7 · More test releases before 1.0** (a user request after comparing another DJ app's waveforms, issue #1325, 2026-12-02)

## Why

openDJ's large waveforms mirror each slice's peak about the centre line from a few seconds across up; only under about four milliseconds a pixel do they draw the real wave (add-waveform-detail). Another DJ app draws the real wave at every zoom: each column from its lowest to its highest sample, never mirrored, coloured slice by slice, and a thin line at its closest zoom. On music this reads crisper: every kick is its own red stripe, every hat its own blue one, and a breakdown is a green wash, where the mirrored look blends a bar into one smooth shape. Its grey look shades the line from dim (lows) to white (highs), and where the lines pile up zoomed out they form a texture that shows how the wave spends its time.

Comparison renders and the test file used to measure that app are in the project's `waveform-drawing` folder (signed high/low confirmed on a DC offset and a 2 Hz drift; colour per band confirmed on a sweep, noise and tones).

## What Changes

- **Shape** row in the Wave panel: **Mirrored** (today, the default) or **Real wave**. Real wave draws the large waveforms at every zoom from the track's own samples, each column from its lowest to its highest sample, above and below the centre line as the audio swings (a DC offset or slow drift shows as it is). From about half a millisecond a pixel down it is one thin line through the samples. Colour comes from the summary's 1 ms band slices, not smoothed, so each hit keeps its own colour. Works with RGB, Stems and Mono; 3-Band keeps its stacked bands (no Shape row). Half waveforms draw the larger swing up from the bottom edge, as add-waveform-detail does. Overviews and list waveforms stay mirrored. Saved under `waveform_shape` (0 Mirrored, 1 Real wave).
- **Mono** style, beside RGB, 3-Band and Stems: one colour shaded from dim for lows to near white for highs, from the summary's band shares. Its Color row: **Accent** (the default, follows Settings › Appearance › Accent color), **White** (grey to white) and **Custom** (the accent picker's swatches and custom colour). Used by the large waveforms and the overviews. Saved as `waveform_color` 4, tint under `waveform_mono_tint`.
- **Overview outline**: overviews draw each column's peak with the highs held to about 12% (fitted to the other app's overview of a sweep: full height to about 800 Hz, about 40% by 1.3 kHz, almost nothing above 3 kHz), instead of today's band loudness with the highs lifted, so kicks keep their spikes, a DC offset its height, and noise no longer towers over bass. 3-Band splits that outline between its bands by their peaks on a square-root scale. All shapes are lightest on the centre line and 38% darker at the edges; in RGB the bass also gets a white glare on the centre line.
- **Closer look zoomed in**: the large scrolling waveforms keep headroom (tallest peak at 72% of the room), RGB fades to grey as a sound dies away and flashes white on hits across all bands, 250 Hz reads orange, Real wave draws a thicker line at middle zooms, and the zoom runs 28 steps from about 75 s to about 0.3 s across.
- **Trace texture** for Mono with Real wave: where many cycles fall in one column (zoomed out), the column is shaded by how often the wave passes each pixel, bright where it lingers, faint at rare peaks, like an oscilloscope's afterglow. Built last, behind a frame-time measurement with four decks.

## Out of Scope

- Changing Mirrored or any existing style's colours (the overview outline changes height and shading, not colour).
- Real wave on overviews and list waveforms (too short; they stay mirrored).
- Live decks (no decoded track): they keep the summary.
- A **Phrase** tint for Mono (each phrase's colour, e.g. Intro blue, Drop red, from phrase analysis): a later step; the tint is already one colour per column, so it slots in as another Color choice.

## Capabilities

### Modified Capabilities

- `waveforms`: a Shape choice, the Mono style, the overview outline, a closer look zoomed in, the trace texture.

## Difficulty

**Medium: three PRs.** Real wave reuses add-waveform-detail's column cache and shader path at all zooms; Mono is a new style reading existing band shares; the texture needs a per-column histogram and a small texture per view.

## Performance

Playback is not touched (drawing never blocks the audio thread). Real wave reads every sample on screen once after a zoom step or a jump, within the existing per-frame budget (`BUDGET`, 2^19 frames), then only the columns that scroll in. Beyond about 32 bars across it falls back to the summary. The trace texture costs roughly 3 to 5 times a min/max read per column and one small upload per view per redraw; it ships only if four decks keep their frame time.
