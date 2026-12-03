# Tasks

## 1. Detection

- [x] 1.1 Key network scores over time in one pass, cached with the analysis; older analyses get them on load
- [x] 1.2 Key parts: bar scores, relative keys together, Viterbi with a change price and 8-bar minimum, snapped to phrase starts, with tests
- [x] 1.3 Key markers on the loaded track; a detected key becomes the first part's

## 2. Playing key

- [x] 2.1 The deck's key follows the part under the playhead (header, KEY match, key match on load, browser marks)

## 3. Showing it

- [x] 3.1 Key labels above the deck overviews at each change, in key colours and the key notation
- [x] 3.2 The key on the large waveforms' phrase flags at a change, or a tab of its own

## 4. Later

- [ ] 4.1 KEY match follows the other deck's key changes
- [ ] 4.2 Countdown to the next key change; a browser mark for tracks that change key
