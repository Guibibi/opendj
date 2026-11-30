// openDJ Lite's stand-in for common-controller-scripts.js: the few `script`
// helpers openDJ's own mappings use, written for openDJ. Lite ships only
// openDJ's mappings (res/macos/lite-controllers.txt), so it needs no more;
// crates/controllers/tests/lite.rs checks that every helper they call is
// here. The full app keeps Mixxx's file.

var script = {};

// Groups by number: [Channel3], [Sampler12].
script.channelRegEx = /^\[Channel(\d+)\]$/;
script.samplerRegEx = /^\[Sampler(\d+)\]$/;

// Flips an on/off control.
script.toggleControl = function(group, control) {
    engine.setValue(group, control, engine.getValue(group, control) ? 0 : 1);
};

// Presses a button control: on now, off again after `delay` ms (200 by
// default), for controls that act on the change to on.
script.triggerControl = function(group, control, delay) {
    engine.setValue(group, control, 1);
    engine.beginTimer(typeof delay === "number" ? delay : 200, function() {
        engine.setValue(group, control, 0);
    }, true);
};
