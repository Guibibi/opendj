//! Get more Packs: free sample packs to download into `<config>/samples/`.
//!
//! Every pack here is built from public-domain (CC0) sounds that already sit
//! in open sample libraries on GitHub, so nothing needs hosting by us and
//! every sound may be played anywhere, paid gigs included. Each file comes
//! from a fixed commit of its library, so a pack is the same for everyone.
//! Installing one writes an ordinary pack folder (see [`crate::sampler`]),
//! which the DJ can then edit, export or delete like any other.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use opendj_plugins::USER_AGENT;
use serde_json::{json, Value};

/// `mode`: one shot.
const SHOT: u8 = 0;
/// `mode`: loops while on.
const LOOP: u8 = 3;

/// Sonic Pi's sample folder (CC0; see its `etc/samples/README.md`).
const SONIC_PI: &str =
    "https://raw.githubusercontent.com/sonic-pi-net/sonic-pi/0bd315ebfc1671d4690990222afcbc9bcc97be03/etc/samples/";
const SONIC_PI_HOME: &str = "https://github.com/sonic-pi-net/sonic-pi/tree/main/etc/samples";
/// The Versilian Community Sample Library (CC0).
const VCSL: &str =
    "https://raw.githubusercontent.com/sgossner/VCSL/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e/";
const VCSL_HOME: &str = "https://github.com/sgossner/VCSL";

/// The largest file a pack may download, as a guard against a wrong URL.
const MOST_BYTES: u64 = 64 << 20;

/// A pack offered in Get more Packs.
pub struct StorePack {
    /// Its folder name in `<config>/samples/`.
    pub id: &'static str,
    pub name: &'static str,
    /// One line on what it holds.
    pub about: &'static str,
    pub author: &'static str,
    pub url: &'static str,
    /// Where the `file`s below are, ending in `/`.
    base: &'static str,
    /// Its samples in slot order: file under `base`, pad name, play mode.
    pub samples: &'static [(&'static str, &'static str, u8)],
}

pub const STORE: &[StorePack] = &[
    StorePack {
        id: "cc0-drum-hits",
        name: "Drum Hits",
        about: "Kicks, snares, hats and cymbals",
        author: "Sonic Pi contributors (Freesound, CC0)",
        url: SONIC_PI_HOME,
        base: SONIC_PI,
        samples: &[
            ("bd_haus.flac", "Kick Haus", SHOT),
            ("bd_klub.flac", "Kick Klub", SHOT),
            ("bd_808.flac", "Kick 808", SHOT),
            ("bd_tek.flac", "Kick Tek", SHOT),
            ("sn_dolf.flac", "Snare Dolf", SHOT),
            ("sn_dub.flac", "Snare Dub", SHOT),
            ("sn_generic.flac", "Snare", SHOT),
            ("drum_snare_hard.flac", "Snare Hard", SHOT),
            ("hat_snap.flac", "Hat Snap", SHOT),
            ("hat_metal.flac", "Hat Metal", SHOT),
            ("drum_cymbal_open.flac", "Open Hat", SHOT),
            ("drum_cymbal_pedal.flac", "Pedal Hat", SHOT),
            ("drum_splash_hard.flac", "Splash", SHOT),
            ("drum_cymbal_hard.flac", "Crash", SHOT),
            ("drum_cowbell.flac", "Cowbell", SHOT),
            ("drum_roll.flac", "Snare Roll", SHOT),
        ],
    },
    StorePack {
        id: "cc0-dj-tools",
        name: "DJ Tools",
        about: "Rewinds, scratches, drops, risers and hits",
        author: "Sonic Pi contributors (Freesound, CC0)",
        url: SONIC_PI_HOME,
        base: SONIC_PI,
        samples: &[
            ("vinyl_rewind.flac", "Rewind", SHOT),
            ("vinyl_backspin.flac", "Backspin", SHOT),
            ("vinyl_scratch.flac", "Scratch", SHOT),
            ("bass_drop_c.flac", "Bass Drop", SHOT),
            ("misc_cineboom.flac", "Cine Boom", SHOT),
            ("bass_hit_c.flac", "Bass Hit", SHOT),
            ("ambi_swoosh.flac", "Swoosh", SHOT),
            ("ambi_dark_woosh.flac", "Dark Woosh", SHOT),
            ("perc_swash.flac", "Swash", SHOT),
            ("perc_swoosh.flac", "Swoosh 2", SHOT),
            ("ambi_lunar_land.flac", "Lunar Land", SHOT),
            ("elec_blip.flac", "Blip", SHOT),
            ("elec_ping.flac", "Ping", SHOT),
            ("elec_bell.flac", "Bell", SHOT),
            ("misc_crow.flac", "Crow", SHOT),
            ("vinyl_hiss.flac", "Vinyl Hiss", LOOP),
        ],
    },
    StorePack {
        id: "cc0-loops-beds",
        name: "Loops and Beds",
        about: "Breaks, percussion loops and ambient beds",
        author: "Sonic Pi contributors (Freesound, CC0)",
        url: SONIC_PI_HOME,
        base: SONIC_PI,
        samples: &[
            ("loop_amen.flac", "Amen", LOOP),
            ("loop_amen_full.flac", "Amen Full", LOOP),
            ("loop_breakbeat.flac", "Breakbeat", LOOP),
            ("loop_compus.flac", "Compus", LOOP),
            ("loop_industrial.flac", "Industrial", LOOP),
            ("loop_garzul.flac", "Garzul", LOOP),
            ("loop_mika.flac", "Mika", LOOP),
            ("loop_safari.flac", "Safari", LOOP),
            ("loop_tabla.flac", "Tabla", LOOP),
            ("loop_electric.flac", "Electric", LOOP),
            ("loop_weirdo.flac", "Weirdo", LOOP),
            ("loop_drone_g_97.flac", "Drone G", LOOP),
            ("ambi_drone.flac", "Drone", LOOP),
            ("ambi_choir.flac", "Choir", LOOP),
            ("ambi_glass_hum.flac", "Glass Hum", LOOP),
            ("ambi_haunted_hum.flac", "Haunted Hum", LOOP),
        ],
    },
    StorePack {
        id: "cc0-hand-percussion",
        name: "Hand Percussion",
        about: "Congas, bongos, shakers, whistles and a siren",
        author: "Versilian Studios (VCSL, CC0)",
        url: VCSL_HOME,
        base: VCSL,
        samples: &[
            (
                "Membranophones/Struck Membranophones/Conga/Tumba_HitN_v3_rr1_Sum.wav",
                "Conga Low",
                SHOT,
            ),
            (
                "Membranophones/Struck Membranophones/Conga/Conga_HitN_v3_rr1_Sum.wav",
                "Conga",
                SHOT,
            ),
            (
                "Membranophones/Struck Membranophones/Conga/Quinto_HitN_v3_rr1_Sum.wav",
                "Conga High",
                SHOT,
            ),
            (
                "Membranophones/Struck Membranophones/Conga/Conga_HitFM_v2_rr1_Sum.wav",
                "Conga Slap",
                SHOT,
            ),
            (
                "Membranophones/Struck Membranophones/Bongos/BongoL_Hit1_v3_rr1_Mid.wav",
                "Bongo Low",
                SHOT,
            ),
            (
                "Membranophones/Struck Membranophones/Bongos/BongoH_Hit1_v3_rr1_Mid.wav",
                "Bongo High",
                SHOT,
            ),
            (
                "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav",
                "Clap",
                SHOT,
            ),
            (
                "Idiophones/Struck Idiophones/Claves/Claves1_Hit_v3_rr1_Mid.wav",
                "Claves",
                SHOT,
            ),
            (
                "Idiophones/Struck Idiophones/Cowbells/Cowbell1_Hit_v4_rr1_Mid.wav",
                "Cowbell",
                SHOT,
            ),
            (
                "Idiophones/Struck Idiophones/Agogo Bells/Agogo_High_v3_rr1_Mid.wav",
                "Agogo",
                SHOT,
            ),
            (
                "Idiophones/Struck Idiophones/Shaker, Small/Mid_ShakerDouble_Down_rr1.wav",
                "Shaker",
                SHOT,
            ),
            (
                "Idiophones/Struck Idiophones/Tambourine 1/Tamb1_Hit_v2_rr1_Mid.wav",
                "Tambourine",
                SHOT,
            ),
            (
                "Idiophones/Struck Idiophones/Guiro/Guiro_Fast_rr1_Mid.wav",
                "Guiro",
                SHOT,
            ),
            (
                "Idiophones/Struck Idiophones/Vibraslap/Legacy/vibraslap_rr1.wav",
                "Vibraslap",
                SHOT,
            ),
            (
                "Aerophones/Edge-blown Aerophones/Ball Whistle/Main_BallWhistle_Long-001.wav",
                "Whistle",
                SHOT,
            ),
            (
                "Aerophones/Free Aerophones/Siren/Main_SirenWhistle-005.wav",
                "Siren",
                SHOT,
            ),
        ],
    },
];

/// `path` with everything but unreserved characters and `/` escaped, for a URL.
fn url_path(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The file name a sample gets in the pack folder: its slot and pad name,
/// with the source's extension ("01 Kick Haus.flac").
fn local_name(slot: usize, name: &str, file: &str) -> String {
    let ext = Path::new(file)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("wav");
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("{:02} {}.{ext}", slot + 1, clean.trim())
}

/// The `pack.json` for `pack`.
fn pack_json(pack: &StorePack) -> Value {
    json!({
        "name": pack.name,
        "author": pack.author,
        "licence": "CC0-1.0",
        "url": pack.url,
        "samples": pack
            .samples
            .iter()
            .enumerate()
            .map(|(i, (file, name, mode))| json!({
                "file": local_name(i, name, file),
                "name": name,
                "level": 1.0,
                "mode": mode,
            }))
            .collect::<Vec<_>>(),
    })
}

fn get(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let mut r = agent
        .get(url)
        .call()
        .map_err(|_| "The sample library couldn't be reached.".to_owned())?;
    if r.status().as_u16() != 200 {
        return Err(format!("The sample library answered {}.", r.status()));
    }
    let mut bytes = Vec::new();
    r.body_mut()
        .as_reader()
        .take(MOST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "A download was cut off.".to_owned())?;
    if bytes.len() as u64 > MOST_BYTES {
        return Err("A sample was far too big.".into());
    }
    Ok(bytes)
}

/// Downloads `pack` into `dir/<id>`, telling `progress` (done, total) after
/// each file. It downloads into a hidden folder first, so a pack shows only
/// once all of it is there; an old copy is replaced.
pub fn install(
    pack: &StorePack,
    dir: &Path,
    progress: impl Fn(usize, usize),
) -> Result<PathBuf, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(USER_AGENT)
        .http_status_as_error(false)
        .build()
        .into();
    install_with(pack, dir, progress, |url| get(&agent, url))
}

fn install_with(
    pack: &StorePack,
    dir: &Path,
    progress: impl Fn(usize, usize),
    fetch: impl Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<PathBuf, String> {
    let fail = |e: std::io::Error| format!("The pack couldn't be saved: {e}");
    let part = dir.join(format!(".{}.part", pack.id));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(fail)?;
    let total = pack.samples.len();
    let result = (|| {
        for (i, (file, name, _)) in pack.samples.iter().enumerate() {
            let bytes = fetch(&format!("{}{}", pack.base, url_path(file)))?;
            std::fs::write(part.join(local_name(i, name, file)), bytes).map_err(fail)?;
            progress(i + 1, total);
        }
        let text = serde_json::to_string_pretty(&pack_json(pack)).unwrap_or_default();
        std::fs::write(part.join("pack.json"), text).map_err(fail)?;
        let to = dir.join(pack.id);
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(&part, &to).map_err(fail)?;
        Ok(to)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&part);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pack_fills_sixteen_pads_with_unique_names() {
        for p in STORE {
            assert_eq!(p.samples.len(), 16, "{}", p.name);
            let mut names: Vec<_> = p.samples.iter().map(|s| s.1).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), 16, "{}", p.name);
            assert!(p.base.ends_with('/'));
        }
    }

    #[test]
    fn urls_escape_spaces_and_commas() {
        assert_eq!(
            url_path("Idiophones/Struck Idiophones/Shaker, Small/a.wav"),
            "Idiophones/Struck%20Idiophones/Shaker%2C%20Small/a.wav"
        );
    }

    #[test]
    fn installs_a_pack_the_sampler_reads() {
        let dir = std::env::temp_dir().join(format!("opendj-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pack = &STORE[0];
        let seen = std::cell::Cell::new(0);
        let to = install_with(pack, &dir, |done, _| seen.set(done), |_| Ok(vec![1, 2, 3])).unwrap();
        assert_eq!(seen.get(), 16);
        assert!(to.join("01 Kick Haus.flac").exists());
        assert!(!dir.join(format!(".{}.part", pack.id)).exists());
        let packs = crate::sampler::load_packs(Some(&dir));
        let p = packs.iter().find(|p| p.id == pack.id).unwrap();
        assert_eq!(p.name, "Drum Hits");
        assert_eq!(p.samples.iter().flatten().count(), 16);
        // A failed download leaves nothing behind.
        let err = install_with(&STORE[1], &dir, |_, _| {}, |_| Err("no".into()));
        assert!(err.is_err());
        assert!(!dir.join(STORE[1].id).exists());
        assert!(!dir.join(format!(".{}.part", STORE[1].id)).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
