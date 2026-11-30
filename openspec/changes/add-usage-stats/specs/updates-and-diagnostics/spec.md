## ADDED Requirements

### Requirement: Usage stats
openDJ SHALL send weekly usage totals to opendj.app at most once a week while Settings › Privacy "Share usage stats" is on, which it is by default. The totals SHALL be counts and buckets only: version, channel, OS, CPU architecture, weeks since first use, minutes played, long sets, layouts, controller models from the bundled mappings, features from a fixed list, buffer size, sample rate, graphics backend, dropouts and crashes. They SHALL never include track titles, file paths, search text, unlisted device or plugin names, or an install or machine ID. Counting SHALL never run on the audio thread, and sending SHALL never happen while a deck plays. `DO_NOT_TRACK=1` or `OPENDJ_NO_STATS=1` SHALL turn it off, as SHALL a build without the `usage-stats` feature.

#### Scenario: Weekly send
- **WHEN** a week has passed since the last send and no deck plays
- **THEN** openDJ sends one request with the week's totals and clears its counters

#### Scenario: Turned off
- **WHEN** the DJ turns "Share usage stats" off
- **THEN** the saved counters are deleted and nothing more is sent

#### Scenario: Do not track
- **WHEN** openDJ starts with `DO_NOT_TRACK=1`
- **THEN** no usage stats are counted or sent, whatever the setting

#### Scenario: See what's sent
- **WHEN** the DJ presses "See what's sent"
- **THEN** the exact text of the next request is shown

### Requirement: Usage stats endpoint
`opendj.app/api/usage` SHALL accept only payloads that match the published schema, SHALL keep no IP address or request headers, and SHALL store the totals for a public stats page.

#### Scenario: Unknown field
- **WHEN** a payload carries a field outside the schema
- **THEN** the endpoint rejects it and stores nothing
