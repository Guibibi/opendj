//! Which edition this build is: the full app, or openDJ Lite, the
//! sandboxed Mac App Store build (`--features lite`, see the OpenSpec change
//! `add-mac-app-store-lite`).
//!
//! Lite leaves out what the App Store doesn't take: add-on programs, store
//! and streaming sources, library imports, the in-app updater and the
//! command line. It offers only the 2-Deck layout, and counts usage only
//! after the DJ says yes.

/// True in the openDJ Lite build.
pub const LITE: bool = cfg!(feature = "lite");

/// The app's name as the DJ sees it.
#[allow(dead_code)]
pub const NAME: &str = if LITE { "openDJ Lite" } else { "openDJ" };
