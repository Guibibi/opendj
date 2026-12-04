## ADDED Requirements

### Requirement: Smart lists from other apps
Smart lists from rekordbox, VirtualDJ, the Music app (iTunes) and Traktor SHALL come in as live smart lists when every rule has an equivalent in openDJ's search. A list with a rule that has none SHALL come in as a fixed playlist of the tracks it held, and the import summary SHALL name it. djay's smart playlists SHALL stay out, as djay doesn't keep their rules, and the summary SHALL say so.

#### Scenario: Music app smart playlist
- **WHEN** a Music app library has the smart playlist "Recent house" (Genre contains house, Date Added in the last 30 days) and smart playlists are ticked
- **THEN** it comes in as a smart list `genre:house added:<30d` that keeps following the library

#### Scenario: A rule with no equivalent
- **WHEN** a rekordbox intelligent playlist has a rule openDJ's search can't say
- **THEN** it comes in as a playlist of its tracks and the summary lists it as fixed
