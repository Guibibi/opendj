# Tasks

## 1. Build

- [x] 1.1 `lite` Cargo feature compiles out the stripped features; their menus, Settings pages and rail icons are hidden; 2-Deck layout only
- [x] 1.2 Usage stats behind a first-run consent prompt in the Lite build
- [x] 1.3 Bundled controller mappings in Lite limited to openDJ-authored files (no Mixxx mappings), with an openDJ stand-in for Mixxx's common-controller-scripts.js
- [x] 1.4 New DDJ-FLX4 mapping written from Pioneer's MIDI list

## 2. Sandbox

- [x] 2.1 Music folder picked in a native open panel on first run and in Settings, kept as a security-scoped bookmark and reopened on launch
- [x] 2.2 Settings, library, analysis cache and recordings in the app's container
- [x] 2.3 Native open and save panels replace AppleScript pickers

## 3. Store

- [x] 3.1 Store Info.plist, App Sandbox entitlements, bundle ID `app.opendj.lite`
- [x] 3.2 Release workflow job: Apple Distribution signing, .pkg with productbuild, TestFlight upload on tags
- [ ] 3.3 App-store permission in LICENSE and NOTICE with contributor consent; Slint royalty-free credit in About
- [ ] 3.4 Store listing (screenshots, description, privacy labels, review notes with demo tracks) and first submission
