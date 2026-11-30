## ADDED Requirements

### Requirement: Mac App Store edition
A `lite` build SHALL produce openDJ Lite (bundle ID `app.opendj.lite`), a sandboxed macOS app for the Mac App Store. It SHALL hold no add-ons, plugin hosting, self-updater, Python stems, Pure Data, streaming or store sources, imports or exports, Mixxx controller mappings or Ableton Link. It SHALL load no code from outside its bundle, except controller mappings the user adds from a file (add-controller-downloads), and SHALL update only through the App Store. The full download SHALL be unchanged.

#### Scenario: Nothing outside the sandbox
- **WHEN** openDJ Lite runs under App Sandbox
- **THEN** it starts no programs outside its bundle and loads no libraries outside its bundle

#### Scenario: Full app unchanged
- **WHEN** a release tag builds both editions
- **THEN** the notarized download still has add-ons, plugins and in-app updates

### Requirement: Sandboxed music folder
openDJ Lite SHALL ask for a music folder in a native open panel on first run and in Settings. It SHALL keep each picked folder as a security-scoped bookmark and SHALL reopen it on the next launch without asking again. It SHALL also read ~/Music.

#### Scenario: SD card folder after relaunch
- **WHEN** the user picks /Volumes/Music/Collection, quits and starts openDJ Lite again
- **THEN** the collection's tracks play without a new prompt

### Requirement: Consent before usage stats
openDJ Lite SHALL send usage stats only after the user agrees on first run.

#### Scenario: No answer, no stats
- **WHEN** the user closes the first-run prompt without agreeing
- **THEN** no usage stats are sent
