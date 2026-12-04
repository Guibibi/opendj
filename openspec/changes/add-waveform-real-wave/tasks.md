# Tasks

## 1. Real wave shape

- [x] 1.1 Waveform crate: the column cache (detail.rs) used at every zoom up to about 32 bars across when Shape is Real wave, within the per-frame budget; summary beyond that and while columns wait
- [x] 1.2 Shader: signed fill at all zooms with per-slice band colour (no smoothing); neighbouring columns share a sample, so zoomed right in the wave reads as a thin line; half waveforms from the bottom edge
- [x] 1.3 Wave panel: SHAPE row (Mirrored | Real wave), hidden with 3-Band, saved as `waveform_shape`; user guide

## 2. Mono style

- [x] 2.1 Mono style: one tint shaded dim to near white by the band shares, on large waveforms and overviews; saved as `waveform_color` 4
- [x] 2.2 Color row for Mono: Accent (default, follows the accent), White, Custom (accent picker swatches and custom colour), saved as `waveform_mono_tint`

## 3. Trace texture

- [ ] 3.1 Per-column density (how often the wave passes each pixel) for Mono with Real wave, as a small texture per view, shaded bright where it lingers
- [ ] 3.2 Frame time measured with four decks playing and zooming; ship only if it holds

## 4. Overview outline

- [x] 4.1 Overviews (RGB, Stems, Mono, 3-Band) draw each column's peak, the highs' part held to 12% (HIGH_SHELF), so bass and kicks lead and hiss stays low; 3-Band splits that outline between the bands by their peaks on a square-root scale, so the white edge stays readable
- [x] 4.2 Edge shading on overviews and large waveforms: full colour on the centre line, 38% darker at the edges on a smooth curve (EDGE_SHADE), and in RGB a white glare on the centre line by the bass's share (BASS_GLARE)

## 5. Closer look zoomed in

- [x] 5.1 Large scrolling waveforms keep headroom: the tallest peak fills 72% of the room (WAVE_TOP), all styles and zooms; Real wave samples on a linear scale
- [x] 5.2 RGB on large waveforms: fades to grey as a sound dies away, flashes white where a hit sounds across all bands, and the lows weigh more in the colour mix so about 250 Hz reads orange
- [x] 5.3 Real wave draws a thicker line (about 3 px) at middle zooms, thin again at the closest
- [x] 5.4 Zoom range 28 steps, from about 75 s across to about 0.3 s; saved steps carried over

## 6. Check

- [ ] 6.1 Checked on a Mac with the waveform test file and a real track against the comparison screenshots

## Workflow follow-up

- Archive the change once its last PR is merged, so the main specs take its requirements.
