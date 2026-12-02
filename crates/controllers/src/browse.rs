//! Controller categories and the shared Browse actions.
//!
//! Every controller has a [`Category`] (Keys, Pads, Decks, …), named by its
//! mapping (`category="decks"` on `<controller>`, or `controller.category` in
//! an openDJ mapping) or guessed. The category sets where the controller's
//! browse controls start: the library, the instrument deck's presets, or
//! whatever the DJ last clicked ([`Target`]).
//!
//! Mappings bind the `[Browse]` group (`move`, `step`, `enter`, `back`,
//! `column`, `load`, …). Each controller resolves `[Browse]` to the group of
//! its own target (`[BrowseLibrary]`, `[BrowseInstrument]`, `[BrowseFocus]`),
//! so two controllers browse different things at once. Its target lives in
//! a group of its own, `[Browse_<device>]`, as `target` (1-3) and
//! `target_next` (a press steps to the next).

/// The group mappings bind.
pub const GROUP: &str = "[Browse]";

/// Signed steps: a knob's turns, or ±1 from a script.
pub const RELATIVE: [&str; 3] = ["move", "step", "column"];

/// Presses, counted so none is lost between polls.
pub const ACTIONS: [&str; 13] = [
    "move_up",
    "move_down",
    "step_next",
    "step_prev",
    "column_next",
    "column_prev",
    "enter",
    "back",
    "load",
    "load_deck1",
    "load_deck2",
    "load_deck3",
    "load_deck4",
];

/// Every key of `[Browse]`, for the controls list.
pub fn keys() -> impl Iterator<Item = &'static str> {
    RELATIVE
        .into_iter()
        .chain(ACTIONS)
        .chain(["target", "target_next"])
}

/// Whether `group` is one of the browse groups, whose keys have browse
/// meanings (`move` is a step, `enter` a press).
pub fn is_browse_group(group: &str) -> bool {
    group.starts_with("[Browse")
}

/// What a controller's browse controls move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The library browser and the Jam column.
    Library = 1,
    /// The instrument deck's preset list.
    Instrument = 2,
    /// Whatever the DJ last clicked or typed in.
    Focus = 3,
}

impl Target {
    pub const ALL: [Target; 3] = [Target::Library, Target::Instrument, Target::Focus];

    pub fn from_value(v: f64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|t| *t as i32 as f64 == v.round())
    }

    /// The group the app reads this target's actions from.
    pub fn group(self) -> &'static str {
        match self {
            Target::Library => "[BrowseLibrary]",
            Target::Instrument => "[BrowseInstrument]",
            Target::Focus => "[BrowseFocus]",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Target::Library => "Library",
            Target::Instrument => "Presets",
            Target::Focus => "Focus",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Target::Library => Target::Instrument,
            Target::Instrument => Target::Focus,
            Target::Focus => Target::Library,
        }
    }
}

/// The group holding one device's browse target.
pub fn device_group(device: &str) -> String {
    format!("[Browse_{}]", crate::device_key(device))
}

/// What kind of controller a device is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Keys,
    Pads,
    Assignable,
    Surfaces,
    Decks,
    Mixers,
    Standalone,
    Sequencers,
    Grooveboxes,
    Synths,
    Pedals,
    Wind,
}

impl Category {
    pub const ALL: [Category; 12] = [
        Category::Keys,
        Category::Pads,
        Category::Assignable,
        Category::Surfaces,
        Category::Decks,
        Category::Mixers,
        Category::Standalone,
        Category::Sequencers,
        Category::Grooveboxes,
        Category::Synths,
        Category::Pedals,
        Category::Wind,
    ];

    /// The name mappings use: `keys`, `decks`, …
    pub fn slug(self) -> &'static str {
        match self {
            Category::Keys => "keys",
            Category::Pads => "pads",
            Category::Assignable => "assignable",
            Category::Surfaces => "surfaces",
            Category::Decks => "decks",
            Category::Mixers => "mixers",
            Category::Standalone => "standalone",
            Category::Sequencers => "sequencers",
            Category::Grooveboxes => "grooveboxes",
            Category::Synths => "synths",
            Category::Pedals => "pedals",
            Category::Wind => "wind",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Keys => "Keys",
            Category::Pads => "Pads",
            Category::Assignable => "Assignable",
            Category::Surfaces => "Surfaces",
            Category::Decks => "Decks",
            Category::Mixers => "Mixers",
            Category::Standalone => "Standalone",
            Category::Sequencers => "Sequencers",
            Category::Grooveboxes => "Grooveboxes",
            Category::Synths => "Synths",
            Category::Pedals => "Pedals",
            Category::Wind => "Wind",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        let s = s.trim();
        Self::ALL
            .into_iter()
            .find(|c| c.slug().eq_ignore_ascii_case(s))
    }

    /// Where this kind of controller starts browsing: DJ gear the library,
    /// instruments their presets, everything else what the DJ last clicked.
    pub fn browse_target(self) -> Target {
        match self {
            Category::Decks | Category::Mixers | Category::Standalone => Target::Library,
            Category::Keys | Category::Synths | Category::Wind => Target::Instrument,
            _ => Target::Focus,
        }
    }

    /// The category of a device whose mapping names none: a mapping with
    /// deck controls is a DJ controller, a keyboard mapping (`keys="midi"`)
    /// is Keys, a synth by name is Synths, and anything else Assignable.
    pub fn guess(mapping: &crate::Mapping, device: &str) -> Self {
        if mapping.products.iter().any(|p| p.keys) {
            return Category::Keys;
        }
        let lower = device.to_ascii_lowercase();
        const SYNTHS: [&str; 6] = [
            "microfreak",
            "minifreak",
            "messenger",
            "minilogue",
            "prologue",
            "monologue",
        ];
        if SYNTHS.iter().any(|s| lower.contains(s)) {
            return Category::Synths;
        }
        let decks = mapping
            .inputs
            .values()
            .flatten()
            .map(|i| i.group.as_str())
            .chain(mapping.outputs.iter().map(|o| o.group.as_str()))
            .any(|g| g.starts_with("[Channel"));
        if decks {
            Category::Decks
        } else {
            Category::Assignable
        }
    }

    /// The mapping's own category, else a guess.
    pub fn of(mapping: &crate::Mapping, device: &str) -> Self {
        mapping
            .category
            .unwrap_or_else(|| Self::guess(mapping, device))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_round_trip_and_targets_follow_the_category() {
        for c in Category::ALL {
            assert_eq!(Category::from_slug(c.slug()), Some(c));
        }
        assert_eq!(Category::from_slug(" Decks "), Some(Category::Decks));
        assert_eq!(Category::from_slug("dj"), None);
        assert_eq!(Category::Decks.browse_target(), Target::Library);
        assert_eq!(Category::Standalone.browse_target(), Target::Library);
        assert_eq!(Category::Keys.browse_target(), Target::Instrument);
        assert_eq!(Category::Wind.browse_target(), Target::Instrument);
        assert_eq!(Category::Pads.browse_target(), Target::Focus);
        assert_eq!(Category::Pedals.browse_target(), Target::Focus);
    }

    #[test]
    fn targets_cycle_and_read_back() {
        let mut t = Target::Library;
        for _ in 0..3 {
            assert_eq!(Target::from_value(t as i32 as f64), Some(t));
            t = t.next();
        }
        assert_eq!(t, Target::Library);
        assert_eq!(Target::from_value(0.0), None);
    }
}
