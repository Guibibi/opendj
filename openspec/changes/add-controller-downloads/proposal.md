# Proposal

Planned for: **v0.9.7**, issue #1244 (a user request, 2026-11-30)

## Why

openDJ Lite, the Mac App Store edition (add-mac-app-store-lite), ships only openDJ's own controller mappings: the Mixxx ones can't go through the Store. Most controllers would have no mapping there. The full app ships every mapping, but a DJ moving a mapping to another computer has no file to take either.

Mac App Store guideline 2.5.2 bars an app from downloading code that changes what it does, and most mappings come with JavaScript. So Lite can't fetch mappings by itself: the DJ downloads the file from opendj.app and picks it in the app, as they would open any document.

## What Changes

- **Downloads on opendj.app.** Every MIDI mapping's page on opendj.app gets a **Download mapping** link: a zip with the `.midi.xml`, the scripts it names and Mixxx's `common-controller-scripts.js`, made from `res/controllers` when the website builds.
- **Add mapping from file.** Settings › Controllers gets **Add mapping from file…**: the system's open panel takes a downloaded `.zip` or a `.midi.xml` (its scripts beside it). openDJ copies the mapping and its scripts into an `added-mappings` folder in its settings folder (in Lite, the app's container), and the controller list reads that folder after the bundled mappings, so a plugged-in controller picks it up right away. A mapping added this way wins over a bundled one of the same name.
- **Find your controller.** Beside it, a link opens opendj.app's controllers page in the browser.
- **Lite.** Mappings the DJ adds from a file are the only code openDJ Lite runs from outside its bundle; it never fetches one itself.

## Out of scope

- An in-app catalogue that downloads mappings (not allowed in Lite; the full app already ships them all).
- HID mappings (Lite has no HID).
- Removing an added mapping from inside the app (later; for now the file can be deleted from the folder).

## Capabilities

- controllers
