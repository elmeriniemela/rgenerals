//! Installed-content tests in one binary, so they share one content mount and run in
//! parallel. Each module skips without RSAGE_PROFILE. Shipped scenarios are not part
//! of the suite; run them with `rsage sim run` or the viewer.
#[path = "../common/mod.rs"]
mod common;
mod content;
mod stock;
