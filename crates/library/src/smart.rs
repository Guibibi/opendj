//! What a smart list keeps of the tracks its search finds: all of them, or
//! a number picked by plays, date added, rating, last play or at random.
//! The search itself is in [`crate::query`].

use opendj_engine::Track;

/// How a limited smart list picks its tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitBy {
    MostPlayed,
    LeastPlayed,
    /// Most recently added first.
    Newest,
    HighestRated,
    /// Most recently played first.
    LastPlayed,
    /// At random; the same pick until the seed changes (Reshuffle).
    Random(u64),
}

impl LimitBy {
    /// Every way, in the order a menu lists them (Random with seed 0).
    pub const ALL: [LimitBy; 6] = [
        LimitBy::MostPlayed,
        LimitBy::LeastPlayed,
        LimitBy::Newest,
        LimitBy::HighestRated,
        LimitBy::LastPlayed,
        LimitBy::Random(0),
    ];

    /// The name the library keeps; random carries its seed (`random:42`).
    pub fn name(self) -> String {
        match self {
            LimitBy::MostPlayed => "most_played".into(),
            LimitBy::LeastPlayed => "least_played".into(),
            LimitBy::Newest => "newest".into(),
            LimitBy::HighestRated => "highest_rated".into(),
            LimitBy::LastPlayed => "last_played".into(),
            LimitBy::Random(seed) => format!("random:{seed}"),
        }
    }

    pub fn from_name(name: &str) -> Option<LimitBy> {
        Some(match name {
            "most_played" => LimitBy::MostPlayed,
            "least_played" => LimitBy::LeastPlayed,
            "newest" => LimitBy::Newest,
            "highest_rated" => LimitBy::HighestRated,
            "last_played" => LimitBy::LastPlayed,
            "random" => LimitBy::Random(0),
            other => LimitBy::Random(other.strip_prefix("random:")?.parse().ok()?),
        })
    }

    /// What the chip says after the number: "50 · most played".
    pub fn label(self) -> &'static str {
        match self {
            LimitBy::MostPlayed => "most played",
            LimitBy::LeastPlayed => "least played",
            LimitBy::Newest => "newest",
            LimitBy::HighestRated => "highest rated",
            LimitBy::LastPlayed => "last played",
            LimitBy::Random(_) => "random",
        }
    }
}

/// A smart list keeps `count` of the tracks found, picked `by`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub count: u32,
    pub by: LimitBy,
}

impl Limit {
    /// "50 · most played".
    pub fn label(&self) -> String {
        format!("{} · {}", self.count, self.by.label())
    }

    /// Keeps the tracks this limit picks of `found`, in the order they
    /// came (the list's own sort still applies). `track` gives each one.
    pub fn apply<'a>(&self, found: &mut Vec<usize>, track: impl Fn(usize) -> &'a Track) {
        let count = self.count as usize;
        if found.len() <= count {
            return;
        }
        let mut ranked = found.clone();
        let key = |i: usize| -> i64 {
            let t = track(i);
            match self.by {
                LimitBy::MostPlayed => -(t.info.play_count as i64),
                LimitBy::LeastPlayed => t.info.play_count as i64,
                LimitBy::Newest => -t.info.added,
                LimitBy::HighestRated => -(t.rating as i64),
                LimitBy::LastPlayed => -t.info.last_played.unwrap_or(0),
                LimitBy::Random(seed) => mix(seed ^ t.id as u64) as i64,
            }
        };
        // Ties keep the order found, so the pick doesn't jump about.
        ranked.sort_by_key(|&i| key(i));
        ranked.truncate(count);
        let keep: std::collections::HashSet<usize> = ranked.into_iter().collect();
        found.retain(|i| keep.contains(i));
    }
}

/// A well-spread hash of a number (splitmix64), for a random pick that
/// stays put.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: usize, plays: u32, added: i64, rating: u8) -> Track {
        let mut t = std::sync::Arc::unwrap_or_clone(opendj_engine::sample_library().remove(0));
        t.id = id;
        t.rating = rating;
        t.info.play_count = plays;
        t.info.added = added;
        t
    }

    #[test]
    fn keeps_the_picked_tracks_in_their_order() {
        let tracks = [
            track(0, 5, 100, 3),
            track(1, 9, 300, 5),
            track(2, 1, 200, 4),
            track(3, 7, 400, 1),
        ];
        let mut found = vec![0, 1, 2, 3];
        Limit {
            count: 2,
            by: LimitBy::MostPlayed,
        }
        .apply(&mut found, |i| &tracks[i]);
        assert_eq!(found, [1, 3]);
        let mut found = vec![0, 1, 2, 3];
        Limit {
            count: 2,
            by: LimitBy::Newest,
        }
        .apply(&mut found, |i| &tracks[i]);
        assert_eq!(found, [1, 3]);
        let mut found = vec![0, 1, 2, 3];
        Limit {
            count: 1,
            by: LimitBy::HighestRated,
        }
        .apply(&mut found, |i| &tracks[i]);
        assert_eq!(found, [1]);
        let mut found = vec![3, 2];
        Limit {
            count: 5,
            by: LimitBy::LeastPlayed,
        }
        .apply(&mut found, |i| &tracks[i]);
        assert_eq!(found, [3, 2], "fewer than the limit: all kept");
    }

    #[test]
    fn random_stays_until_reshuffled() {
        let tracks: Vec<Track> = (0..50).map(|i| track(i, 0, 0, 0)).collect();
        let pick = |seed| {
            let mut found: Vec<usize> = (0..50).collect();
            Limit {
                count: 10,
                by: LimitBy::Random(seed),
            }
            .apply(&mut found, |i| &tracks[i]);
            found
        };
        assert_eq!(pick(7), pick(7));
        assert_ne!(pick(7), pick(8));
        assert_eq!(pick(7).len(), 10);
    }

    #[test]
    fn names_round_trip() {
        for by in LimitBy::ALL.into_iter().chain([LimitBy::Random(42)]) {
            assert_eq!(LimitBy::from_name(&by.name()), Some(by));
        }
        assert_eq!(LimitBy::from_name("nope"), None);
    }
}
