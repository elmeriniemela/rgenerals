//! Installed-content tests in one binary, so they share one content mount and run in
//! parallel. Each module skips without RSAGE_PROFILE.
mod base;
#[path = "../common/mod.rs"]
mod common;
mod content;
mod production;
mod scenarios;
mod skirmish;
mod supply;
