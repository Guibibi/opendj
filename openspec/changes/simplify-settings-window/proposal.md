# Proposal

Planned for: **v1.0 · Ready for any DJ switching over** (a user request, 2026-12-03)

## Why

Settings had grown to 13 pages, several with one or two rows (Analysis, Player, Keyboard, Broadcast), a sidebar of grey
line icons with no grouping, and long help text under every row. Finding a setting meant scanning the whole list.

## What Changes

- **Nine pages in groups.** General; Play: Audio, Decks, Mixer, Appearance; Music: Library, Sources; Gear: Controllers,
  Instruments & plugins. Each page has a coloured tile icon.
- **Small pages become tabs of a neighbour.** Analysis → Library › Analysis; Stages join Library › General; Broadcast →
  Audio › Broadcast; Keyboard → Controllers › Keyboard (with the media keys); the deck header → Appearance › Decks;
  scrobbling → Sources; Privacy → General. The Player page goes away.
- **Section cards and ⓘ-only help**: rows in rounded cards with sentence-case titles; help text only behind ⓘ; one
  widget per kind of choice at standard widths (switch, segments for 2–4, a 170 px menu for 5+, chips, stepper).
- **Sources as cards**: one card per source in a single column with its own logo, sign-in and options.

## Impact

- `crates/app/src/prefs.rs`: pages become views over the existing parts (`page_tabs`); public page numbers change.
- `crates/app/ui/preferences.slint`: grouped sidebar, tile icons; later section cards.
- Search still covers every row, named by the page it is on.
