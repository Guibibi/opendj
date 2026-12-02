## Getting started

This mapping is for making music with openDJ's instrument deck and Groove
Box, not for the DJ decks. Plug the APC mini mk2 in with its USB cable.
It shows up twice in **Settings › Controllers**: its **Control** port runs
this mapping, and its **Notes** port plays the instrument deck when you
switch the APC to its own Note or Drum mode. Put an instrument on a deck,
and a Groove Box on another, and play.

Nobody has tried it on the hardware yet, so it's marked Beta. If you have
one, [tell us how it goes](https://github.com/openwave-studio/opendj/issues/new?template=controller.yml).

- **Faders 1-8** set the instrument's knobs on the page the deck shows. A
  fader takes over once it reaches where the knob is, so changing page
  doesn't make the sound jump. The ninth fader is the instrument deck's
  volume.
- **VOLUME**, **PAN** and **SEND** switch faders 1-8 to the Groove Box's
  rows 1-8: their level, pan and decay. **DEVICE** brings them back to the
  instrument (**SHIFT** and **DEVICE** opens the instrument's own window).
  **LEFT** and **RIGHT** show the knob page before or after; **UP** and
  **DOWN** load the previous or next preset (**SHIFT**: pattern A-D of the
  sequencer).
- The grid, top row first:
  - rows 1 and 2 are the Groove Box's 16 pads: the steps of the row being
    edited, the sounds, or the grooves and kits, in the Groove Box's own
    colours.
  - row 3 picks the Groove Box row the steps edit; row 4 mutes rows 1-8.
  - rows 5 and 6 are the instrument's step sequencer: steps 1-8 and 9-16,
    lilac when on, with the step playing in white. **SHIFT** and a step
    makes the pattern end there.
  - rows 7 and 8 are the instrument's 16 pads, pad 1 at the bottom left.
- The scene buttons, top first: **1, 2 and 3** set what the Groove Box pads
  do (steps, sounds, grooves; **SHIFT** and 1 rolls a new random riff for
  the sequencer, **SHIFT** and 2 takes it back), **4** the arpeggiator
  (**SHIFT**: hold), **5** the scale, **6** plays or stops the Groove Box's
  deck (**SHIFT**: record the pads), **7** the instrument's sequencer
  (**SHIFT**: record into it), and **8** stops both (**SHIFT**: empty the
  Groove Box row being edited).
- With Groove Boxes on more than one deck, **SHIFT** and **LEFT** /
  **RIGHT** move the grid to the one on the deck before or after.

## When you try it

- Check the APC shows up twice in **Settings › Controllers**, with this
  mapping on its Control port.
- Move each fader past where the knob on screen is, and check it takes over
  there and then follows.
- Check the grid lights: the Groove Box's colours in rows 1-4, the
  sequencer's steps in rows 5-6 and its step playing moving along.
- Try the scene buttons and the track buttons, and check their lights.
