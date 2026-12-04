## ADDED Requirements

### Requirement: Settings pages in groups
The Settings sidebar SHALL list nine pages in groups, each with a coloured icon: General; Play (Audio, Decks,
Mixer, Appearance); Music (Library, Sources); Gear (Controllers, Instruments & plugins). Settings that had a small page
of their own SHALL appear as a tab of the closest page, and search SHALL still find every row with its page's name.

#### Scenario: Analysis is a Library tab
- **WHEN** the DJ opens Settings › Library
- **THEN** its tabs include Analysis with the BPM range

#### Scenario: Broadcast from the top bar
- **WHEN** the DJ picks Broadcast Settings… in the broadcast panel
- **THEN** Settings opens on Audio › Broadcast
