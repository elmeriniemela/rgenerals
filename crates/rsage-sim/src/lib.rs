//! Deterministic core; frozen algorithm probes and the object/module foundation.
pub mod ai;
pub mod armor;
pub mod attack;
pub mod bezier;
pub mod construction;
pub mod damage_types;
pub mod geometry;
pub mod locomotor;
pub mod matrix;
pub mod motion;
pub mod ocl;
pub mod partition;
pub mod pathfinding;
pub mod physics;
pub mod production;
pub mod projectile;
pub mod route;
pub mod scheduler;
pub mod state_machine;
pub mod supply;
pub mod terrain;
pub mod turret;
pub mod veterancy;
pub mod weapon_set;

pub mod objects;
mod probe;
pub use probe::*;
