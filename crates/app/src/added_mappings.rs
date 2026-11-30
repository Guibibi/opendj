//! Where controller mappings added from a file live (Settings ›
//! Controllers › Add mapping from file…; see `opendj_controllers::added`),
//! and the page on opendj.app to find them.

use std::path::PathBuf;

/// The controllers page on opendj.app, where each mapping's zip is.
pub const FIND_URL: &str = "https://opendj.app/docs/controllers.html";

/// The folder added mappings live in, in openDJ's settings folder (in
/// openDJ Lite, the app's container).
pub fn dir() -> Option<PathBuf> {
    crate::settings::config_dir().map(|d| d.join("added-mappings"))
}
