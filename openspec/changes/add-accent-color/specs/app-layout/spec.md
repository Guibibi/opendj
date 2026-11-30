## ADDED Requirements

### Requirement: Accent color
Settings SHALL offer an Accent color, Electric Lilac at first and saved, picked from eight swatches at lilac's lightness or as any colour from a picker (square, hue strip, hex field), the last own colour staying offered. Every lit control, selection, highlight and lilac text mark SHALL follow it in Dark and Light, keeping each shade's lightness so text keeps its contrast. With the accent at lilac the app SHALL look exactly as before. The list waveforms' Accent shades SHALL follow it too. The logo artwork, the deck waveforms, the karaoke screen and the cue, track and crate colour palettes SHALL NOT change with it.

#### Scenario: Blue accent
- **WHEN** the DJ picks a blue accent in Settings › Layouts
- **THEN** selected rows, lit pills and switches and key marks turn blue at once, and openDJ opens with blue next time

#### Scenario: Light
- **WHEN** the accent is blue and the DJ switches to Light
- **THEN** text marks use a deeper blue that reads on the white rows

#### Scenario: Logo
- **WHEN** the accent is not lilac
- **THEN** the openDJ logo stays lilac
