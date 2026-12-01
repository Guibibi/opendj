---
title: Recorded sets
---

openDJ records your sets into **Mixed Sets**. Each recording from openDJ
0.8 on comes with a control log: which track played on which deck, and
every fader, EQ and filter move you made. openDJ Studio, which comes with
openDJ, opens a recording from that log so you can rework the set.

Right-click a recording in **Mixed Sets** for:

- **Open in Studio**: opens the set in openDJ Studio's Arrangement.
- **Save Pair Mixes**: keeps how you mixed each pair of tracks, for
  Automix (below).
- **Export for Mixcloud…** and **Upload to Mixcloud**, as before.

With a recording picked, **File › Export › YouTube Chapters…** writes its
tracklist beside it as chapters for a video's description. A History
session can be exported the same way, timed from when each track was
played, for a set you streamed or filmed without recording it.

A History session's menu also has **Open in Studio**, for the recording
made during that session.

## The set in Studio

Studio lays the set out as you played it:

- **A track per deck**, each with a **DJ Mixer** device: openDJ's own
  trim, three-band EQ (a band turned fully down is killed), filter and
  channel fader, so the set sounds as it did.
- **The tracks you played**, from their original files, as clips on the
  deck they played on. Each clip is warped through every pitch fader move,
  so it plays where and how it played. A loop is one looped clip; a
  scratch or backspin is a clip of the recording itself.
- **Your moves as automation**: the trim, EQ, filter and channel fader
  on the DJ Mixer's lanes, and the crossfader, through its curve, on each
  track's volume.
- **The recording**, muted, on the **Reference** track, to compare with.
- **A locator** where each track first plays.

The set runs at the tempo it started at. Tracks you played faster or
slower still land where they played; only the bar lines follow the first
track.

From there it's an arrangement like any other: move clips and their
fades, change a transition's lanes, drag another track over a clip in the
**Tracklist** to swap it, and undo any of it. Save it with **File › Save**
as a Studio set (`.odset`).

A recording without a control log (made before openDJ 0.8, or with its
log deleted) opens as the mix on one track, with a locator for each
track on its cue sheet.

Studio is a preview: effect units turning on and off aren't brought in
yet, and exporting the set as audio comes later.

## Pair mixes

**Save Pair Mixes** keeps each transition of the recording that you
mixed over 4 bars or more (not cuts), between two tracks in your
collection. The next time Automix plays those two tracks in a row, it
mixes them the way you did, from the same points and over the same
length. Saving again replaces a pair's mix.
