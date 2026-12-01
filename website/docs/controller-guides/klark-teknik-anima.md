The Klark Teknik Anima is a four-channel standalone DJ system from Behringer
with a touch screen in the middle, two jog wheels, eight pads a side and a
four-channel mixer. It isn't out yet.

## What works today

Nobody knows the Anima's MIDI messages yet, so this mapping is a placeholder:
a copy of the [Pioneer XDJ-AZ mapping](pioneer-xdj-az.md), the all-in-one
closest to it (four channels, a screen in the middle, the same pad modes).
openDJ doesn't pick it by itself. To try it, plug the Anima in, open
**Settings › Controllers**, press **+** and choose **Klark Teknik Anima** as
its mapping. The picture in the Controller Editor is the XDJ-AZ's for now.

When the Anima ships, we'll read the messages it sends and turn this into its
own mapping, with its own picture.

## Help us map it

Got an Anima? [Tell us](https://github.com/openwave-studio/opendj/issues/new?template=controller.yml)
which controls do what, or send a MIDI log: start openDJ with
`OPENDJ_MIDI_DEBUG=1`, press each control once, and attach the log.

![An Anima prototype](../images/controllers/klark-teknik-anima-prototype.webp)
