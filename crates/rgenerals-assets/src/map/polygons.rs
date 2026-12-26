//! PolygonTriggers v1–4 wire format; runtime trigger/scripts are not loaded here.
use super::Reader;
use crate::{Error, Result};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Trigger {
    pub name: String,
    pub layer: String,
    pub id: i32,
    pub water: bool,
    pub river: bool,
    pub river_start: i32,
    pub points: Vec<[i32; 3]>,
}
#[derive(Debug, Clone)]
pub struct Polygons {
    pub version: u16,
    pub triggers: Vec<Trigger>,
}
#[derive(Debug, Serialize)]
pub struct Summary {
    pub version: u16,
    pub triggers: usize,
    pub water_areas: usize,
    pub rivers: usize,
    pub points: usize,
    pub legacy_default_water_required: bool,
}
impl Polygons {
    pub fn summary(&self) -> Summary {
        Summary {
            version: self.version,
            triggers: self.triggers.len(),
            water_areas: self.triggers.iter().filter(|p| p.water).count(),
            rivers: self.triggers.iter().filter(|p| p.river).count(),
            points: self.triggers.iter().map(|p| p.points.len()).sum(),
            legacy_default_water_required: self.version == 1,
        }
    }
}
pub fn decode(data: &[u8], version: u16) -> Result<Polygons> {
    if !(1..=4).contains(&version) {
        return Err(Error("unsupported PolygonTriggers version".into()));
    }
    let mut r = Reader::new(data);
    let count = r.i32()?;
    if !(0..=65536).contains(&count) {
        return Err(Error("invalid polygon count".into()));
    }
    let text = |r: &mut Reader<'_>| -> Result<String> {
        let len = r.u16()? as usize;
        Ok(r.take(len)?.iter().map(|b| char::from(*b)).collect())
    };
    let mut triggers = vec![];
    let mut total = 0_usize;
    for _ in 0..count {
        let name = text(&mut r)?;
        let layer = if version >= 4 {
            text(&mut r)?
        } else {
            String::new()
        };
        let id = r.i32()?;
        let water = version >= 2 && r.byte()? != 0;
        let river = version >= 3 && r.byte()? != 0;
        let river_start = if version >= 3 { r.i32()? } else { 0 };
        let n = r.i32()?;
        if !(0..=65536).contains(&n) {
            return Err(Error("invalid polygon point count".into()));
        }
        total += n as usize;
        if total > super::MAX_SAMPLES {
            return Err(Error("too many polygon points".into()));
        }
        let mut points = Vec::with_capacity(n as usize);
        for _ in 0..n {
            points.push([r.i32()?, r.i32()?, r.i32()?]);
        }
        // Original reader discards polygons with fewer than two points.
        if n >= 2 {
            triggers.push(Trigger {
                name,
                layer,
                id,
                water,
                river,
                river_start,
                points,
            });
        }
    }
    if !r.done() {
        return Err(Error("trailing PolygonTriggers data".into()));
    }
    // v1's synthesized water depends on GlobalData WaterExtentX/Y. Keep this
    // explicit for the gameplay adapter instead of silently inventing extents.
    Ok(Polygons { version, triggers })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wire(version: u16) -> Vec<u8> {
        let mut b = 3_i32.to_le_bytes().to_vec();
        for (id, n) in [(9_i32, 3_i32), (10, 1), (11, 2)] {
            b.extend(2_u16.to_le_bytes());
            b.extend([b'A', 0xe4]);
            if version >= 4 {
                b.extend(5_u16.to_le_bytes());
                b.extend(b"layer");
            }
            b.extend(id.to_le_bytes());
            if version >= 2 {
                b.push(2);
            }
            if version >= 3 {
                b.push(1);
                b.extend((-1_i32).to_le_bytes());
            }
            b.extend(n.to_le_bytes());
            for i in 0..n {
                for v in [-i, 17, 24] {
                    b.extend(v.to_le_bytes());
                }
            }
        }
        b
    }
    #[test]
    fn original_versions_keep_order_flags_and_discard_short_polygons() {
        for version in 1..=4 {
            let b = wire(version);
            let p = decode(&b, version).unwrap();
            assert_eq!(p.triggers.iter().map(|p| p.id).collect::<Vec<_>>(), [9, 11]);
            assert_eq!(p.triggers[0].name, "Aä");
            assert_eq!(p.triggers[0].layer, if version >= 4 { "layer" } else { "" });
            assert_eq!(p.triggers[0].water, version >= 2);
            assert_eq!(p.triggers[0].river, version >= 3);
            assert_eq!(p.triggers[0].river_start, if version >= 3 { -1 } else { 0 });
            assert_eq!(p.triggers[0].points[2], [-2, 17, 24]);
            assert_eq!(p.summary().legacy_default_water_required, version == 1);
            for end in 0..b.len() {
                assert!(decode(&b[..end], version).is_err());
            }
            let mut trailing = b;
            trailing.push(0);
            assert!(decode(&trailing, version).is_err());
        }
        for version in [0, 5] {
            assert!(decode(&0_i32.to_le_bytes(), version).is_err());
        }
        for count in [-1_i32, 65537] {
            assert!(decode(&count.to_le_bytes(), 4).is_err());
        }
        let mut negative = 1_i32.to_le_bytes().to_vec();
        negative.extend(0_u16.to_le_bytes());
        negative.extend(0_u16.to_le_bytes());
        negative.extend(0_i32.to_le_bytes());
        negative.extend([0, 0]);
        negative.extend(0_i32.to_le_bytes());
        negative.extend((-1_i32).to_le_bytes());
        assert!(decode(&negative, 4).is_err());
    }
}
