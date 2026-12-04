## ADDED Requirements

### Requirement: Groups and lists in the search
Brackets SHALL group terms so that alternatives can sit inside a search that needs all its terms: `(genre:house | genre:techno) bpm:>120`. `list:name` SHALL match tracks in a playlist or crate whose name has `name` in it, and `list:=name` in that one only.

#### Scenario: Any of two genres, all of the rest
- **WHEN** the DJ searches `(genre:house | genre:techno) rating:>=4`
- **THEN** house and techno tracks rated 4 or more are listed, and no other genre

#### Scenario: In a playlist
- **WHEN** the DJ searches `list:="Oakland 12-06" -is:played`
- **THEN** the tracks of that playlist not yet played are listed
