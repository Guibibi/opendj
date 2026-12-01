# Tasks

## 1. Search language and storage

- [ ] 1.1 Brackets group terms in the search; `list:` matches tracks in a playlist or crate by name (`list:=name` for that one only)
- [ ] 1.2 A rules model (match all / any, rows, one level of groups) that reads from and writes to search text; terms it can't show become a Search text row
- [ ] 1.3 Smart list limit and sort stored with the list (`limit_count`, `limit_by`), applied after the search

## 2. Rule editor

- [ ] 2.1 Edit Rules… sheet: name, Match all / any, rule rows with field, operator and value, + Rule, + Group, ×
- [ ] 2.2 Value pickers from the filter bar (tag values with counts, BPM range, key with harmonic / fuzzy, dates, crates, playlists)
- [ ] 2.3 Live preview: the track list follows the rules while editing, with a count; Save and Cancel; As search text
- [ ] 2.4 Limit to N tracks picked by most played, least played, most recently added, highest rated, last played or random

## 3. Sidebar

- [ ] 3.1 New Smart Playlist in any folder; smart lists move like other lists; the Smart Lists folder becomes an ordinary folder
- [ ] 3.2 Smart list icon, live count, green dot for lists that follow the playing deck
- [ ] 3.3 Rules in short in the header with Edit Rules…; Duplicate and Make a Playlist on the list menu

## 4. Imports

- [ ] 4.1 Music app (iTunes) smart playlists as live smart lists from their Smart Criteria
- [ ] 4.2 Traktor smart playlists as live smart lists
- [ ] 4.3 rekordbox: starts with, ends with, text in range, dates before / after, colour
- [ ] 4.4 Lists whose rules don't all translate come in as fixed playlists, named in the import summary

## 5. USB export and tools

- [ ] 5.1 Pioneer: smart lists as snapshots, said in the summary; deck-following lists left out with a note
- [ ] 5.2 Engine DJ: real smart lists when every rule fits, else a snapshot
- [ ] 5.3 MCP and `opendj` command line: create and edit smart lists by search text, limit and sort

## 6. Docs

- [ ] 6.1 Update the user guide (Browser, Importing)
