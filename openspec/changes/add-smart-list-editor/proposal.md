# Proposal

Planned for: **v1.0 · Ready for any DJ switching over** (a user request, issue #1269, 2026-12-01)

## Why

openDJ already has smart lists: a smart list is a saved search whose tracks follow the search, rekordbox intelligent playlists and VirtualDJ filter folders already import as live smart lists, and a new library starts with four of them. What a DJ coming from rekordbox, Serato, Engine DJ or the Music app misses is the part they touch:

- A smart list is made by setting filter chips and pressing Save, and changed only in a raw search box (`bpm:120-128 ~key:8A`). Typing field prefixes is exactly what the search bar avoids.
- Every smart list the DJ makes sits in one "Smart Lists" folder; they can't live in a gig folder beside its playlists.
- There is no "match any", no "any of these genres" inside an "all of" list, no "in playlist", and no limit ("the 50 most played", "30 at random").
- Music app (iTunes) smart playlists come in as a fixed list of today's tracks; Traktor smart playlists are skipped; Serato Smart Crates wait on the Serato import.
- USB export writes a smart list as a snapshot without saying so, and a list that follows the playing deck exports whatever was playing.

## What Changes

- **Rule editor** (Edit Rules… on a smart list, New Smart Playlist anywhere in the tree): a sheet over the browser with the list's name, Match all / any, one row per rule (field, operator, value), one level of groups (+ Group, with its own all / any), and Limit to N tracks picked by most played, least played, most recently added, highest rated, last played or random. Value pickers are the filter bar's (tag values with counts, BPM range, key with harmonic / fuzzy). The track list behind updates live with a count; Save or Cancel. "As search text" shows (and edits) the search the rules save as, so nothing the search language says is lost: terms the rows can't show come in as a "Search text" row.
- **Rules**: every field the search language knows: text fields, tag groups, crates, a new "in playlist", BPM, rating, year, duration, plays, key (is / mixes with), date added and last played (in the last / not in the last, before / after), colour, stage, grid mode, status flags, and "mixes with the playing track".
- **Search language**: brackets group terms (`(genre:house | genre:techno) bpm:>120`), and `list:` matches tracks in a playlist or crate by name, as `crate:` does for crates. Smart lists keep being stored as search text plus, new, a limit and a sort.
- **Sidebar**: smart lists can live in any folder of Playlists and move like other lists; the "Smart Lists" folder becomes an ordinary folder the DJ can rename or empty. Each smart list shows its icon (list with a spark) and live count; one that follows the playing deck shows a small green dot. The header over a smart list's tracks shows its rules in short, with Edit Rules…; Duplicate and Make a Playlist (a fixed copy) on its menu.
- **Imports**: Music app (iTunes) smart playlists import as live smart lists from their rule data where every rule translates; Traktor smart playlists the same; rekordbox gets the operators it lacks (starts with, ends with, text in range, dates before / after, colour). A list whose rules don't all translate imports as a fixed playlist of today's tracks with a note in the import summary, not skipped. Serato Smart Crates come in as live lists with add-serato-onelibrary-import, which uses this change's rules.
- **USB export**: Pioneer sticks get each smart list as the tracks it finds at export time (players can't run rules), and the export summary says so; lists that follow the playing deck are left out with a note. Engine DJ sticks get real Engine smart lists when every rule has an Engine equivalent, otherwise a snapshot.

## Capabilities

### Modified Capabilities

- `music-library`: Smart lists
- `library-search`: grouping and `list:`
- `track-browser`: smart lists in the tree and the rule editor
- `library-import`: smart lists from other apps
- `usb-export`: smart lists on a stick

## Out of Scope

- Nested groups deeper than one level (the search text can still say them).
- "Similar to this track" smart lists (Related tab and Keep Going cover it).
- Smart crates that change the files' tags (Serato's crates live in its database, not in tags).

## Impact

library query.rs (brackets, `list:`, a rules model that parses to and from search text), lib.rs (schema: `playlists.limit_count`, `limit_by`; smart lists in folders), sets.rs; app ui/library.slint (rule editor sheet, header summary, tree icon and dot), browser.rs and browser/filters.rs (live preview, value pickers); plugins itunes_library.rs (Smart Criteria reader), traktor.rs (SMARTLIST reader), rekordbox/common.rs; export (Engine Smartlist rules, Pioneer snapshot note); mcp (create and edit smart lists by rules). User guide: Browser, Importing.
