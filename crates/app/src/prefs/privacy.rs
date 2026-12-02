//! Settings › Privacy: what openDJ sends over the network on its own, and
//! the switches that stop it.

use super::*;

/// Shows or hides the next usage stats payload.
const SHOW_USAGE: &str = "usage_show";

impl Prefs {
    /// Settings › Privacy: the update check and usage stats, each with a
    /// switch, and "See what's sent" under usage stats.
    pub(super) fn privacy_items(&self) -> Vec<PrefItem> {
        let mut items = vec![
            switch(
                crate::app_menu::UPDATE_CHECK,
                "Check for updates",
                "Once at start, openDJ asks GitHub whether a newer release is out. \
                 Nothing about you or your music is sent.",
                settings::flag(crate::app_menu::UPDATE_CHECK, true),
            ),
            switch(
                crate::usage::KEY,
                "Share usage stats",
                "Once a week, anonymous totals go to opendj.app: version, system, \
                 minutes played, layouts, controller models and features used, \
                 and audio dropouts and crashes. Never track names, file paths, \
                 searches or anything that identifies you or this computer. The \
                 totals help decide what to fix and build next, and are public at \
                 opendj.app/stats.",
                crate::usage::enabled(),
            ),
        ];
        if !crate::usage::allowed() {
            items.push(item(
                "",
                NOTE,
                "",
                "Usage stats are off in this build or by DO_NOT_TRACK.",
            ));
        } else if crate::usage::enabled() {
            items.push(item(
                SHOW_USAGE,
                BUTTON,
                if self.usage_shown {
                    "Hide"
                } else {
                    "See what's sent"
                },
                "The exact text of the next weekly send.",
            ));
            if self.usage_shown {
                items.push(item("", NOTE, "", &crate::usage::payload()));
            }
        }
        items
    }

    /// A press on Settings › Privacy; true when it was one.
    pub(super) fn privacy_pressed(&mut self, id: &str) -> bool {
        if id != SHOW_USAGE {
            return false;
        }
        self.usage_shown = !self.usage_shown;
        self.refresh();
        true
    }
}
