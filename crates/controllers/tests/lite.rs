//! openDJ Lite's controller mappings (res/macos/lite-controllers.txt): the
//! Mac App Store build bundles only openDJ's own mappings, with
//! res/macos/lite-common-controller-scripts.js in place of Mixxx's
//! common-controller-scripts.js. Checks that the list is complete and clean,
//! and that each mapping starts with the stand-in script.

use std::collections::BTreeSet;
use std::path::PathBuf;

use opendj_control::ControlRegistry;
use opendj_controllers::{default_mappings_dir, Controller, Mapping};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn listed() -> Vec<String> {
    std::fs::read_to_string(repo().join("res/macos/lite-controllers.txt"))
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

fn stand_in() -> String {
    std::fs::read_to_string(repo().join("res/macos/lite-common-controller-scripts.js")).unwrap()
}

/// The `script.name` helpers a text uses.
fn helpers(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (i, _) in text.match_indices("script.") {
        let before = text[..i].chars().last();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            continue;
        }
        let name: String = text[i + 7..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            out.insert(name);
        }
    }
    out
}

#[test]
fn lite_mappings_are_opendjs_own_and_complete() {
    let dir = default_mappings_dir().unwrap();
    let list = listed();
    let set: BTreeSet<&str> = list.iter().map(String::as_str).collect();
    for file in &list {
        let text =
            std::fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        if file.ends_with(".xml") {
            assert!(file.ends_with(".midi.xml"), "{file}: Lite has no HID");
            assert!(
                text.contains("<author>openDJ</author>"),
                "{file}: not one of openDJ's own mappings"
            );
            for part in text.split("filename=\"").skip(1) {
                let script = &part[..part.find('"').unwrap()];
                assert!(set.contains(script), "{file} uses {script}, not listed");
            }
        }
    }
}

#[test]
fn the_stand_in_has_every_helper_lite_mappings_use() {
    let dir = default_mappings_dir().unwrap();
    let defined = stand_in();
    for file in listed() {
        let text = std::fs::read_to_string(dir.join(&file)).unwrap();
        for name in helpers(&text) {
            if name == "js" {
                continue; // a file name such as "…-script.js"
            }
            assert!(
                defined.contains(&format!("script.{name} =")),
                "{file} uses script.{name}, which the stand-in lacks"
            );
        }
    }
}

#[test]
fn lite_mappings_start_with_the_stand_in() {
    let src = default_mappings_dir().unwrap();
    let dir = std::env::temp_dir().join(format!("opendj-lite-maps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for file in listed() {
        std::fs::copy(src.join(&file), dir.join(&file)).unwrap();
    }
    std::fs::write(dir.join("common-controller-scripts.js"), stand_in()).unwrap();
    for file in listed().iter().filter(|f| f.ends_with(".xml")) {
        let reg = ControlRegistry::new();
        let _engine = opendj_engine::engine::Engine::new(&reg, 44_100.0);
        let mapping = Mapping::load(&dir.join(file)).unwrap();
        let c = Controller::new("test", mapping, reg.clone()).unwrap();
        assert_eq!(
            c.errors(),
            Vec::<String>::new(),
            "{file}: errors during init"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}
