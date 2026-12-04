## MODIFIED Requirements

### Requirement: Smart lists
A search SHALL be savable as a smart list whose contents follow the search; its search SHALL be editable.
A smart list MAY keep only a number of the tracks its search finds, picked by most played, least played, most recently added, highest rated, last played or at random; a random pick SHALL stay the same until the list's rules change or the DJ picks Shuffle again.
Smart lists SHALL live in any folder of the DJ's playlists and move like other lists. Make a Playlist SHALL copy a smart list's tracks of the moment into a new playlist.

#### Scenario: Smart list updates
- **WHEN** a smart list is `bpm:120-126 rating:>=4` and a track is rated 4 at 124 BPM
- **THEN** that track appears in the smart list

#### Scenario: Limit by plays
- **WHEN** a smart list finds 142 tracks and is limited to 50 picked by most played
- **THEN** it shows the 50 of them played most often

#### Scenario: Smart list in a folder
- **WHEN** the DJ picks New Smart Playlist on the folder "Gigs"
- **THEN** the new smart list sits in "Gigs" and stays there after a restart
