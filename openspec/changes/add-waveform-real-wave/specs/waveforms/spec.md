## ADDED Requirements

### Requirement: Real wave shape
The Wave panel SHALL offer a Shape choice, Mirrored (the default) or Real wave, for the RGB, Stems and Mono styles. With Real wave, a deck's large waveforms SHALL draw each pixel column from its lowest to its highest sample at every zoom up to about 32 bars across, never mirrored, coloured from the summary's band slices without smoothing; from about half a millisecond a pixel down they SHALL draw one thin line through the samples. Columns not read yet, zooms wider than about 32 bars, live decks, overviews and list waveforms SHALL keep the summary. Reading samples SHALL NOT hold up a frame or the audio.

#### Scenario: A DC offset
- **WHEN** a part of a track whose samples run from +0.7 to -0.3 is shown with Real wave
- **THEN** its waveform sits off centre, reaching about twice as far above the centre line as below

#### Scenario: Kicks and hats
- **WHEN** a groove with kicks and hi-hats is shown at 8 bars across with Real wave and RGB
- **THEN** each kick is its own red stripe and each hat its own blue one, not one blended shape

#### Scenario: Mirrored kept
- **WHEN** a DJ never picks a Shape
- **THEN** the waveforms look as before

### Requirement: Mono style
The Wave panel's Style choice SHALL include Mono: one tint shaded from dim for low sounds to near white for high sounds, on the large waveforms and the overviews. Mono's Color row SHALL offer Accent (the default, following the app's accent colour), White and Custom.

#### Scenario: Following the accent
- **WHEN** Mono with Accent is shown and the DJ changes the accent colour in Settings
- **THEN** the waveforms redraw in the new accent's shades

#### Scenario: Tone shading
- **WHEN** a sine sweep from 40 Hz to 8 kHz is shown in Mono
- **THEN** it runs from the tint's dim shade at the start to near white at the end

### Requirement: Overview outline
The overviews (RGB, Stems, Mono and 3-Band) SHALL draw each column as tall as its peak, with the highs' share of that peak held to about 12%, so bass, mids and kicks set the height and hiss and hats stay low. 3-Band SHALL split that same outline between low, mid and high by each band's peak on a square-root scale. Every shape SHALL be lightest on its centre line and about 38% darker at its edges, on a smooth curve, on overviews and large waveforms alike; in RGB the bass SHALL also lighten towards white on the centre line, a glare by its share of the slice.

#### Scenario: Bass against hiss
- **WHEN** one stretch of a track is bass and another is hiss at the same peak level
- **THEN** the overview draws the bass well over twice as tall as the hiss

#### Scenario: Kicks keep their spikes
- **WHEN** a stretch is short kicks with silence between them
- **THEN** the overview keeps each kick's full peak instead of averaging it away

### Requirement: Trace texture
With Mono and Real wave, where many cycles fall in one pixel column, the column SHALL be shaded by how often the wave passes each pixel: bright where it lingers, faint at rare peaks.

#### Scenario: Noise
- **WHEN** white noise is shown zoomed out with Mono and Real wave
- **THEN** it draws as a block brightest near the centre and fading towards its peaks, with a fine grain
