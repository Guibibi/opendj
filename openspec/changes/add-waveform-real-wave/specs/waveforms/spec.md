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

### Requirement: Trace texture
With Mono and Real wave, where many cycles fall in one pixel column, the column SHALL be shaded by how often the wave passes each pixel: bright where it lingers, faint at rare peaks.

#### Scenario: Noise
- **WHEN** white noise is shown zoomed out with Mono and Real wave
- **THEN** it draws as a block brightest near the centre and fading towards its peaks, with a fine grain
