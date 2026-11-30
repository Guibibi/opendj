# Proposal

Planned for: **v0.9.7**, issue #1227 (a user request, 2026-11-30)

## Why

openDJ ships today as a signed and notarized download from GitHub and opendj.app. Beginners on a Mac look for DJ apps in the Mac App Store first, where only a few real DJ apps are listed. An App Store copy also installs and updates without the "is this download safe?" step.

The full app can't go there as it is. The Mac App Store requires App Sandbox (guideline 2.4.5(i)) and Store-only updates (2.4.5(vii)), and bars downloaded code that adds features (2.4.5(iv), 2.5.2) and saving media from third-party sources (5.2.3). The App Store usage rules also add restrictions that GPL-2.0-or-later doesn't allow, unless every copyright holder in the shipped code permits it. VLC for iOS was removed in 2011 after a copyright holder objected, and it came back in 2013 dual-licensed MPL-2.0.

## What Changes

- **A `lite` build.** A Cargo feature, `lite`, compiles out everything the Store won't take or that needs more licence work: add-ons and the add-on manager, streaming and store sources, library imports and exports, CLAP, VST3 and AU plugins and the plugin host, instruments, the Groove Box, Studio, Pure Data, Python stems, HID controllers, mic inputs, Ableton Link, Pro DJ Link, OSC, the phone remote, broadcasting, lyrics, the CLI and MCP server, and the self-updater. Usage stats are sent only after a yes on first run. The bundled Mixxx controller mappings are left out.
- **What Lite keeps.** The 2-Deck layout, analysis (BPM, beatgrid, key, waveforms, covers), decks with hot cues, loops, sync and key lock, the mixer, the built-in FX bar, Automix, MIDI controllers with openDJ-authored mappings, and mix recording.
- **Sandboxed file access.** The music folder is picked in a native open panel (first run and Settings) and kept as a security-scoped bookmark, together with ~/Music. Settings, the library, the analysis cache and recordings live in the app's container. AppleScript pickers are replaced by native panels.
- **A new FLX4 mapping.** Written from Pioneer's MIDI list for Lite, since the current one derives from a Mixxx mapping.
- **Store bundle and CI.** Bundle ID `app.opendj.lite`, named openDJ Lite, with App Sandbox entitlements (network client, user-selected files, music folder). It is signed with Apple Distribution and packaged as a .pkg. A release tag uploads it to TestFlight.
- **Licence.** openDJ's own code gets an additional permission for app-store distribution, with the outside contributors' consent. The Lite build uses Slint's royalty-free licence (credited in About).

## Out of scope

- The full app on the Store. Add-ons, yt-dlp, Soulseek, VST3/CLAP, Pd externals, Python stems and the self-updater can never ship there.
- Later Lite updates (imports through a folder picker, AU plugins, HID, mic, built-in stems, Link once licensed). Each one is its own step after the first approval.
- iPad and iPhone.
- Links or buttons inside Lite pointing to the full download.

## Capabilities

- platforms
