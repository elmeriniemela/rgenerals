//! Compatibility-sensitive primitives. No platform, rendering, clock, or I/O.
pub mod checksum;
pub mod numeric;
pub mod random;
pub mod verify;

pub const LOGIC_FRAMES_PER_SECOND: u32 = 30;
