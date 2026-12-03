//! openDJ's built-in skin: `crates/app/ui/main.slint` compiled to Rust.
//!
//! The app re-exports everything here (`use opendj_ui::*`), so its code
//! names the UI's types as before. Keeping the generated code in its own
//! crate means a change to the app's Rust doesn't recompile the UI, and a
//! change to a .slint file recompiles this crate and only re-checks the app.

slint::include_modules!();
