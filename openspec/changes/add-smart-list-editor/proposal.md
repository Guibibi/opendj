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

- **The filter bar is the rule editor** (picked after mockups A to D: rule chips as in djay Pro): clicking a smart list loads its rules into the filter bar, which is shown and titled "Rules" instead of "Filter", one chip per rule with its field named on it and its value. A chip opens a popover with an operator (is, is not, more than, less than, between, in the last, not in the last, any of, none of) and the value: ticks for tag values, genres, crates and colours (with counts), a range for numbers, stars for rating, key with harmonic / fuzzy, dates. Remove Rule takes it off; **+** adds any field. The track list and its count follow every change at once. Changed rules are not kept until Save: Save overwrites the smart list, its ▾ offers Save as New Smart List…, and Revert brings the saved rules back; leaving the list with unsaved changes asks Save / Discard. Words typed in the search box narrow the list for the moment and are not saved. Match all / any sits at the end of the row. Terms the chips can't show (from imports or typed) stay as a "Search text" chip; Edit as search text on the list menu shows the whole search. The search text no longer shows in the header.
- **Save from the filter bar**: On any other list, Save on the filter bar asks for a name first: a small popover with a Name field (suggested from the chips, "Electronic · 90-100 BPM", all selected so typing replaces it), a Folder picker (the folder being browsed, else the top level) and Save / Cancel. The new list is then selected, the header showing its new name, its filter bar shows the same chips as Rules, and it can be moved like any list. The raw search text no longer shows in the list's header.
- **Scope**: the first chip, "In · …", picks what the smart list looks through: Whole collection, Parent folder (every track in the lists under the folder it sits in, following the list when it moves), picked playlists or crates (fixed wherever the list lives), or a stage. New Smart Playlist on a folder's or crate's menu starts scoped to it; at the top level it starts on Whole collection.
- **Limit**: a dashed last chip keeps N of the tracks found, picked by most played, least played, newest, highest rated, last played or random (Reshuffle on the chip).
- **Rules**: every field the search language knows: text fields, tag groups, crates, a new "in playlist", BPM, rating, year, duration, plays, key (is / mixes with), date added and last played (in the last / not in the last, before / after), colour, stage, grid mode, status flags, and "mixes with the playing track".
- **Search language**: brackets group terms (`(genre:house | genre:techno) bpm:>120`), and `list:` matches tracks in a playlist or crate by name, as `crate:` does for crates. Smart lists keep being stored as search text plus, new, a limit and a sort.
- **Sidebar**: smart lists can live in any folder of Playlists and move like other lists; the "Smart Lists" folder becomes an ordinary folder the DJ can rename or empty. Each smart list shows its icon (list with a spark) and live count; one that follows the playing deck shows a small green dot. Duplicate and Make a Playlist (a fixed copy) on its menu.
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

- Groups of rules ("this or that" across fields): the search text can still say them, shown as a Search text chip.
- "Similar to this track" smart lists (Related tab and Keep Going cover it).
- Smart crates that change the files' tags (Serato's crates live in its database, not in tags).

## Impact

library query.rs (brackets, `list:`, `in:` scope, operators the chips need, a rules model that parses to and from search text), lib.rs (schema: `playlists.limit_count`, `limit_by`, scope; smart lists in folders), sets.rs; app ui/filters.slint and library.slint (rule chip popovers, Rules title, Save ▾, tree icon and dot), browser.rs and browser/filters.rs (a smart list loads its rules into the filter bar; save, save as, revert); plugins itunes_library.rs (Smart Criteria reader), traktor.rs (SMARTLIST reader), rekordbox/common.rs; export (Engine Smartlist rules, Pioneer snapshot note); mcp (create and edit smart lists by rules). User guide: Browser, Importing.
