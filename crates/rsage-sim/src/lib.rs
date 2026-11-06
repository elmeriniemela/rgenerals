//! Deterministic core: the object/module world and its original subsystems.
pub mod ai;
pub mod armor;
pub mod attack;
pub mod bezier;
pub mod command;
pub mod construction;
pub mod damage_types;
pub mod geometry;
pub mod locomotor;
pub mod matrix;
pub mod missile;
pub mod motion;
pub mod ocl;
pub mod partition;
pub mod pathfinding;
pub mod physics;
pub mod players;
pub mod production;
pub mod projectile;
pub mod route;
pub mod scheduler;
pub mod scripts;
pub mod special_power;
pub mod state_machine;
pub mod supply;
pub mod terrain;
pub mod thrust;
pub mod triggers;
pub mod turret;
pub mod upgrade;
pub mod veterancy;
pub mod weapon_set;

pub mod objects;
mod shared;
pub use shared::*;

pub mod teams;
