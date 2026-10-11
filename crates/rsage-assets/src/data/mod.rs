//! Stock game definitions: the original INI block/FieldParse machinery driven by
//! tables generated from the source (tools/reference/ini_tables.py).
pub mod catalog;
pub mod objects;
pub mod parse;
pub mod table;
#[rustfmt::skip]
pub mod tables;

pub use catalog::{Block, Catalog};
pub use objects::{ThingTemplate, Things};
pub use parse::{Entry, Value};
