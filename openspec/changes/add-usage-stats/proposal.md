# Proposal

Planned for: **v0.9.7**. Issue #1218, a user request (2026-11-29).

## Why

openDJ has no view of how it is used. Release download counts measure downloads, not people, and the in-app update check calls GitHub directly, so nothing counts it. Which layouts, controllers, imports and features are used, how quickly installs move to a new version, and how stable each platform is in real sets are all guesses today. Those answers decide which controllers to test on hardware, which features to polish and which to drop.

## What Changes

- **Usage stats, on by default**: once a week, at most, openDJ sends one HTTPS request with weekly totals to `https://opendj.app/api/usage`. Settings › Privacy (a new page, which also holds "Check for updates") "Share usage stats" turns it off; `DO_NOT_TRACK=1`, `OPENDJ_NO_STATS=1` or a build without the `usage-stats` feature turns it off too.
- **What is sent**: version, channel (release, or dev for main's builds), OS, CPU architecture, weeks since first use as a bucket (1, 2-4, 5-12, 13+), minutes played as a bucket, sets over 30 minutes, layouts shown, controller models from the bundled mappings only ("other" otherwise), features seen in use (automix, sync, loops, slip, slicer, sampler, recording, external mixer), audio buffer size and sample rate, graphics backend, and dropout and crash counts as buckets. Imports, sources, plugin formats, Studio and library size can follow once each has a place to count it from.
- **What is never sent**: track titles, file paths, search text, plugin or device names outside known lists, exact counts, an install or machine ID, account names. The endpoint keeps no IP address.
- **Counters on the machine**: a `usage` module samples the controls once a minute on the UI thread (never the audio thread) and saves them beside the settings; a send clears them. Turning the switch off deletes them and nothing more is sent.
- **When it sends**: at start or when idle, never while a deck plays; a failed send waits for the next week. Nightly and source builds report their channel.
- **See what's sent**: Settings › Privacy shows the exact next payload as text.
- **First-run setup**: the music step ends with the usage stats switch.
- **Endpoint**: a Cloudflare Pages Function in `website/functions/api/usage.js` checks the payload against a fixed schema (`_schema.js`) and stores it by week in a D1 database, with no IP and no headers kept. A public page at `opendj.app/stats/` shows the totals; `opendj.app/privacy/` says what is collected.

## Out of scope

- Feedback without a GitHub account, crash reports offered on next launch, and the one-time check-in prompt: a separate change.
- Moving the update check itself to opendj.app.
- Per-event analytics, funnels or anything needing an install ID.

## Capabilities

### Modified Capabilities

- `updates-and-diagnostics`: usage stats, the switch, the payload viewer.
