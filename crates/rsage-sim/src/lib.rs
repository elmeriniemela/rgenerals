//! Deterministic core: the object/module world and its original subsystems.
pub mod ai;
pub mod armor;
pub mod attack;
pub mod bezier;
pub mod bridge;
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
pub mod science;
pub mod scripts;
pub mod shroud;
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

/// Serde for `Option<Option<T>>` fields, whose `Some(None)` plain JSON reads back as
/// `None`.
mod nested_option {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer, T: Serialize>(
        v: &Option<Option<T>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|v| [v]).serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
        d: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Ok(Option::<[Option<T>; 1]>::deserialize(d)?.map(|[v]| v))
    }
}

/// Serde for maps whose keys JSON objects cannot hold, as a list of pairs.
mod pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;
    pub fn serialize<S: Serializer, K: Serialize, V: Serialize>(
        v: &BTreeMap<K, V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(v)
    }
    pub fn deserialize<
        'de,
        D: Deserializer<'de>,
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
    >(
        d: D,
    ) -> Result<BTreeMap<K, V>, D::Error> {
        Ok(Vec::<(K, V)>::deserialize(d)?.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Saved {
        #[serde(with = "crate::nested_option")]
        set: Option<Option<u32>>,
        #[serde(with = "crate::pairs")]
        cells: BTreeMap<[i32; 2], Vec<u32>>,
    }
    #[test]
    fn saves_keep_set_nones_and_array_keyed_maps() {
        for set in [None, Some(None), Some(Some(3))] {
            let saved = Saved {
                set,
                cells: BTreeMap::from([([-1, 2], vec![4]), ([0, 0], vec![])]),
            };
            let text = serde_json::to_string(&saved).unwrap();
            assert_eq!(serde_json::from_str::<Saved>(&text).unwrap(), saved);
        }
    }
}
