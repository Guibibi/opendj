# Tasks

## 1. Search language and storage

- [x] 1.1 Brackets group terms in the search; `list:` matches tracks in a playlist or crate by name (`list:=name` for that one only)
- [x] 1.2 Operators the chips need (is not, none of, not in the last, dates before / after) and a rules model that reads from and writes to search text; terms it can't show become a Search text chip
- [x] 1.3 Scope (whole collection, parent folder, picked lists or crates, a stage), limit and sort stored with the smart list

## 2. Rule chips

- [x] 2.1 One rule chip and popover (operator menu, value picker, Remove Rule) shared by the filter bar and smart lists
- [x] 2.2 Clicking a smart list loads its rules into the filter bar (titled Rules); chips, + any field, Match all / any; the list and count follow each change
- [x] 2.3 Save overwrites the smart list, ▾ Save as New Smart List…, Revert; leaving with unsaved changes asks Save / Discard
- [x] 2.4 Scope chip first in the row; New Smart Playlist on a folder or crate starts scoped to it
- [x] 2.5 Save on the filter bar: asks for a name (suggested from the chips) and a folder before saving; no raw search in the header
- [x] 2.6 Limit chip: N tracks by most played, least played, newest, highest rated, last played or random, with Reshuffle

## 3. Sidebar

- [x] 3.1 New Smart Playlist in any folder; smart lists move like other lists; the Smart Lists folder becomes an ordinary folder
- [x] 3.2 Smart list icon, live count, green dot for lists that follow the playing deck
- [x] 3.3 Duplicate, Make a Playlist and Edit as search text on the list menu

## 4. Imports

- [ ] 4.1 Music app (iTunes) smart playlists as live smart lists from their Smart Criteria
- [x] 4.2 Traktor smart playlists as live smart lists
- [ ] 4.3 rekordbox: starts with, ends with, text in range, dates before / after, colour; VirtualDJ filter folder scope
- [ ] 4.4 Lists whose rules don't all translate come in as fixed playlists, named in the import summary

## 5. USB export and tools

- [x] 5.1 Pioneer: smart lists as snapshots, said in the summary; deck-following lists left out with a note
- [ ] 5.2 Engine DJ: real smart lists when every rule fits, else a snapshot
- [x] 5.3 MCP and `opendj` command line: create and edit smart lists by search text, scope, limit and sort

## 6. Docs

- [ ] 6.1 Update the user guide (Browser, Importing)
