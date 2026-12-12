//! Installed-content tests in one binary, so they share one content mount and run in
//! parallel. Each module skips without the local content profile. The gameplay modules play stock
//! units on Tournament Desert and check tick-anchored expectations.
mod abilities;
mod aircraft;
mod base;
mod campaign;
mod combat;
#[path = "../common/mod.rs"]
mod common;
mod content;
mod fog;
mod movement;
mod network;
mod skirmish;
mod stock;
mod transport;
