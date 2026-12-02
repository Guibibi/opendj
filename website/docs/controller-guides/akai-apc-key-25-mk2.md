## Getting started

This mapping is for making music with openDJ's instrument deck and Groove
Box, not for the DJ decks. Plug the APC Key 25 mk2 in with its USB cable.
It shows up twice in **Settings › Controllers**: its **Keys** port plays
the instrument deck, as any keyboard does, and its **Control** port runs
this mapping for the pads, knobs and buttons. Put an instrument on a deck,
and a Groove Box on another, and play.

Nobody has tried it on the hardware yet, so it's marked Beta. If you have
one, [tell us how it goes](https://github.com/openwave-studio/opendj/issues/new?template=controller.yml).

- The **keys**, the **OCT** buttons and a sustain pedal play the instrument
  deck.
- The **8 knobs** turn the instrument's knobs on the page the deck shows.
  They're endless, so they pick up where the knob is. Hold **SHIFT** to
  turn them finely. **LEFT** and **RIGHT** show the knob page before or
  after; **UP** and **DOWN** load the previous or next preset.
- **VOLUME**, **PAN** and **SEND** switch the knobs to the Groove Box's
  rows 1-8: their level, pan and decay. **DEVICE** brings them back to the
  instrument (**SHIFT** and **DEVICE** opens the instrument's own window).
  The button lit says which.
- The grid, top row first:
  - rows 1 and 2 are the Groove Box's 16 pads: the steps of the row being
    edited, the sounds, or the grooves and kits, in the Groove Box's own
    colours. **Scene 1, 2 and 3** (CLIP STOP, SOLO, MUTE) pick which.
  - row 3 picks the Groove Box row the steps edit, in its colour. **SHIFT**
    and a pad mutes that row (a muted row's pad is grey, or blinks when it
    is the one picked).
  - rows 4 and 5 are the instrument's step sequencer: steps 1-8 and 9-16
    of the pattern being edited, lilac when on, with the step playing in
    white. **SHIFT** and a step makes the pattern end there. **SHIFT** and
    **UP** / **DOWN** pick pattern A-D.
- **Scene 4** (REC ARM) turns the arpeggiator on or off (**SHIFT**: hold),
  and **scene 5** (SELECT) keeps what you play in the key of the track
  playing.
- **SHIFT** and **scene 1** rolls a new random riff for the sequencer;
  **SHIFT** and **scene 2** takes it back.
- **PLAY** starts or stops the Groove Box's deck; **SHIFT** and **PLAY**
  the instrument's sequencer (PLAY blinks while only the sequencer runs).
- **REC** records what you play on the Groove Box pads; **SHIFT** and
  **REC** records what you play on the keys into the sequencer.
- **STOP ALL CLIPS** stops both. **SHIFT** and **STOP ALL CLIPS** empties
  the Groove Box row being edited.
- With Groove Boxes on more than one deck, **SHIFT** and **LEFT** /
  **RIGHT** move the grid to the one on the deck before or after.

## When you try it

- Check the APC shows up twice in **Settings › Controllers**: the Keys port
  playing the instrument, and the Control port running this mapping.
- Play the keys and check the instrument sounds, with no pad lighting up.
- Turn each knob and check the right knob on the instrument deck moves, in
  the right direction and at a speed that feels right.
- Check the grid lights: the Groove Box's colours in rows 1-3, the
  sequencer's steps in rows 4-5 and its step playing moving along.
- Try **PLAY**, **REC**, **STOP ALL CLIPS** and the scene buttons, and
  check their lights.
