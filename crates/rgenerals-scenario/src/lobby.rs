//! The skirmish lobby's random choices as GameLogic::startNewGame resolves them:
//! `populateRandomSideAndColor` (a playable PlayerTemplate and an untaken
//! MultiplayerColor) and `populateRandomStartPosition` (the first random slot picks at
//! random, then teams far apart with team members close together).
use crate::{Seat, Slot, templates::Store};
use rgenerals_assets::{Error, Result};
use rgenerals_compat::random::Random;

/// `MAX_SLOTS`.
pub const MAX_SLOTS: usize = 8;

/// One lobby PlayerTemplate (`ThePlayerTemplateStore` order).
#[derive(Debug, Clone, PartialEq)]
pub struct Faction {
    pub name: String,
    pub side: String,
    /// `DisplayName`, a generals.csf label.
    pub display: String,
    pub starting_building: String,
    pub side_icon: String,
    pub score_music: String,
    pub score_image: String,
    /// `ArmyTooltip`, a generals.csf label.
    pub tooltip: String,
    /// `ChallengeGenerals::getGeneralByTemplateName(...)->isStartingEnabled()`.
    pub locked: bool,
    /// `MedallionRegular`, `MedallionHilite` and `MedallionSelect` (ChallengeMenu).
    pub medallions: [String; 3],
    /// `Features` (`getGeneralFeatures`, MultiplayerLoadScreen's LocalGeneralFeatures).
    pub features: String,
    /// `LoadScreenMusic`.
    pub load_music: String,
}
impl Faction {
    /// GUIUtil PopulatePlayerTemplateComboBox and populateRandomSideAndColor's
    /// `startSlots`: a StartingBuilding and not a locked general.
    pub fn playable(&self) -> bool {
        !self.starting_building.is_empty() && !self.locked
    }
}

/// A `MultiplayerColor` definition in file order.
#[derive(Debug, Clone, PartialEq)]
pub struct Color {
    pub name: String,
    pub rgb: [i32; 3],
    /// `RGBNightColor` (the RGBColor when absent).
    pub night: Option<[i32; 3]>,
    /// `TooltipName`, a generals.csf label.
    pub tooltip: String,
}

impl Store {
    pub fn factions(&self) -> Vec<Faction> {
        let field = |b: &[&rgenerals_assets::data::Block], key: &str| {
            b.iter()
                .flat_map(|b| &b.fields)
                .rev()
                .find(|e| e.token == key)
                .and_then(|e| e.value.str().map(str::to_owned))
                .unwrap_or_default()
        };
        let locked: Vec<String> = self
            .catalog
            .of_kind("ChallengeGenerals")
            .flat_map(|b| &b.fields)
            .filter_map(|e| match &e.value {
                rgenerals_assets::data::Value::Block { fields, .. } => {
                    let enabled = fields
                        .iter()
                        .rev()
                        .find(|f| f.token == "StartsEnabled")
                        .is_none_or(|f| {
                            matches!(f.value, rgenerals_assets::data::Value::Bool(true))
                        });
                    let template = fields
                        .iter()
                        .rev()
                        .find(|f| f.token == "PlayerTemplate")
                        .and_then(|f| f.value.str())?;
                    (!enabled).then(|| template.to_owned())
                }
                _ => None,
            })
            .collect();
        let mut names: Vec<&str> = vec![];
        for b in self.catalog.of_kind("PlayerTemplate") {
            if !names.contains(&b.name()) {
                names.push(b.name());
            }
        }
        names
            .into_iter()
            .map(|name| {
                let blocks = self.catalog.definitions("PlayerTemplate", name);
                Faction {
                    name: name.to_owned(),
                    side: field(&blocks, "Side"),
                    display: field(&blocks, "DisplayName"),
                    starting_building: field(&blocks, "StartingBuilding"),
                    side_icon: field(&blocks, "SideIconImage"),
                    score_music: field(&blocks, "ScoreScreenMusic"),
                    score_image: field(&blocks, "ScoreScreenImage"),
                    tooltip: field(&blocks, "ArmyTooltip"),
                    locked: locked.iter().any(|l| l == name),
                    medallions: ["MedallionRegular", "MedallionHilite", "MedallionSelect"]
                        .map(|key| field(&blocks, key)),
                    features: field(&blocks, "Features"),
                    load_music: field(&blocks, "LoadScreenMusic"),
                }
            })
            .collect()
    }
    pub fn multiplayer_colors(&self) -> Vec<Color> {
        self.catalog
            .of_kind("MultiplayerColor")
            .filter_map(|b| {
                let mut color = Color {
                    name: b.name().to_owned(),
                    rgb: [0; 3],
                    night: None,
                    tooltip: String::new(),
                };
                let mut found = false;
                for e in &b.fields {
                    match (&*e.token, &e.value) {
                        ("RGBColor", rgenerals_assets::data::Value::Ints(v)) if v.len() == 3 => {
                            color.rgb = [v[0], v[1], v[2]];
                            found = true;
                        }
                        ("RGBNightColor", rgenerals_assets::data::Value::Ints(v))
                            if v.len() == 3 =>
                        {
                            color.night = Some([v[0], v[1], v[2]]);
                        }
                        ("TooltipName", v) => {
                            color.tooltip = v.str().unwrap_or_default().to_owned();
                        }
                        _ => {}
                    }
                }
                found.then_some(color)
            })
            .collect()
    }
    /// `MultiplayerStartingMoneyChoice` values and the `Default = Yes` one.
    pub fn starting_money(&self) -> (Vec<u32>, Option<u32>) {
        let mut values = vec![];
        let mut default = None;
        for b in self.catalog.of_kind("MultiplayerStartingMoneyChoice") {
            let mut value = None;
            let mut is_default = false;
            for e in &b.fields {
                match (&*e.token, &e.value) {
                    ("Value", v) => {
                        value = match v {
                            rgenerals_assets::data::Value::UInt(n) => Some(*n),
                            rgenerals_assets::data::Value::Int(n) => u32::try_from(*n).ok(),
                            // Money::parseMoneyAmount reads a token.
                            rgenerals_assets::data::Value::Tokens(t) => {
                                t.first().and_then(|s| s.parse().ok())
                            }
                            other => other.str().and_then(|s| s.parse().ok()),
                        }
                    }
                    ("Default", rgenerals_assets::data::Value::Bool(b)) => is_default = *b,
                    _ => {}
                }
            }
            if let Some(v) = value {
                values.push(v);
                if is_default {
                    default = Some(v);
                }
            }
        }
        (values, default)
    }
}

/// PLAYERTEMPLATE_OBSERVER's PlayerTemplate (`startNewGame`'s FactionObserver).
pub const OBSERVER: &str = "FactionObserver";
/// Resolve every random lobby choice in slot order. `starts` holds the map's
/// `Player_N_Start` positions, one per start spot (`MapMetaData::m_numPlayers`).
pub fn resolve(
    slots: &[Slot],
    factions: &[Faction],
    colors: usize,
    starts: &[Option<[f32; 2]>],
    seed: u32,
) -> Result<Vec<Seat>> {
    if slots.len() > MAX_SLOTS {
        return Err(Error(format!("a lobby has at most {MAX_SLOTS} slots")));
    }
    let mut random = Random::new(seed);
    let playable: Vec<&Faction> = factions.iter().filter(|f| f.playable()).collect();
    let mut taken_colors: Vec<usize> = slots.iter().filter_map(|s| s.color).collect();
    for &c in &taken_colors {
        if c >= colors {
            return Err(Error(format!("invalid lobby color {c}")));
        }
    }
    let mut chosen = vec![];
    // populateRandomSideAndColor.
    for slot in slots {
        let template = match &slot.template {
            Some(t) => t.clone(),
            None => {
                if playable.is_empty() {
                    return Err(Error("no playable PlayerTemplate".into()));
                }
                // "our RNG is basically shit": seed % 7 draws first.
                for _ in 0..seed % 7 {
                    random.int(0, 1);
                }
                let i = random.int(0, 1000) as usize % playable.len();
                playable[i].name.clone()
            }
        };
        let color = match slot.color {
            Some(c) => c,
            None => {
                if taken_colors.len() >= colors {
                    return Err(Error("every lobby color is taken".into()));
                }
                loop {
                    let c = random.int(0, colors as i32 - 1) as usize;
                    if !taken_colors.contains(&c) {
                        taken_colors.push(c);
                        break c;
                    }
                }
            }
        };
        chosen.push((template, color));
    }
    // populateRandomStartPosition: the non-observer slots, then each observer on a
    // random taken spot (the first without players).
    let observer = |slot: &Slot| slot.template.as_deref() == Some(OBSERVER);
    let spots = starts.len();
    let distance = |i: usize, j: usize| match (starts[i], starts[j]) {
        _ if i == j => 0.0,
        (Some(a), Some(b)) => ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt(),
        _ => 1_000_000.0,
    };
    let mut taken = vec![false; spots];
    let mut picked = false;
    let mut positions: Vec<Option<usize>> = vec![];
    for slot in slots {
        let p = match slot.start {
            _ if observer(slot) => None,
            Some(s) if s >= 1 && (s as usize) <= spots => Some(s as usize - 1),
            Some(s) => return Err(Error(format!("map has no Player_{s}_Start"))),
            None => None,
        };
        if let Some(p) = p {
            if taken[p] {
                return Err(Error(format!("start position {} taken twice", p + 1)));
            }
            taken[p] = true;
            picked = true;
        }
        positions.push(p);
    }
    let unplaced = (slots.iter().zip(&positions)).filter(|(s, p)| p.is_none() && !observer(s));
    if unplaced.count() > taken.iter().filter(|t| !**t).count() {
        return Err(Error("more lobby slots than start positions".into()));
    }
    let mut team_position = [None; MAX_SLOTS];
    for (i, slot) in slots.iter().enumerate() {
        if positions[i].is_some() || observer(slot) {
            continue;
        }
        let team = slot.team.filter(|&t| (0..MAX_SLOTS as i32).contains(&t));
        let at = if !picked {
            // The first real spot: random.
            let at = loop {
                let p = random.int(0, spots as i32 - 1) as usize;
                if !taken[p] {
                    break p;
                }
            };
            picked = true;
            if let Some(t) = team {
                team_position[t as usize] = Some(at);
            }
            at
        } else if let Some(home) = team.and_then(|t| team_position[t as usize]) {
            // Closest to the team's first position.
            let mut best = (f32::MAX, 0);
            for n in (0..spots).filter(|&n| !taken[n]) {
                let d = distance(home, n);
                if d < best.0 {
                    best = (d, n);
                }
            }
            best.1
        } else {
            // Farthest from every taken position (the first free one wins ties).
            let mut best: Option<(f32, usize)> = None;
            for p in (0..spots).filter(|&p| !taken[p]) {
                let d: f32 = (0..spots)
                    .filter(|&n| taken[n] && n != p)
                    .map(|n| distance(p, n))
                    .sum();
                if best.is_none_or(|(b, _)| d > b) {
                    best = Some((d, p));
                }
            }
            let at = best.unwrap().1;
            if let Some(t) = team {
                team_position[t as usize] = Some(at);
            }
            at
        };
        taken[at] = true;
        positions[i] = Some(at);
    }
    let players = slots.iter().any(|s| !observer(s));
    for (i, slot) in slots.iter().enumerate() {
        if !observer(slot) {
            continue;
        }
        positions[i] = Some(if players {
            loop {
                let p = random.int(0, spots as i32 - 1) as usize;
                if taken[p] {
                    break p;
                }
            }
        } else {
            0
        });
    }
    Ok(slots
        .iter()
        .zip(chosen)
        .zip(positions)
        .map(|((slot, (template, color)), start)| Seat {
            player: slot.player,
            name: slot.name.clone(),
            template,
            start: start.unwrap() as u32 + 1,
            color,
            ai: slot.ai,
            difficulty: slot.difficulty,
            team: slot.team,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faction(name: &str, building: &str, locked: bool) -> Faction {
        Faction {
            name: name.into(),
            side: name.into(),
            display: String::new(),
            starting_building: building.into(),
            side_icon: String::new(),
            score_music: String::new(),
            score_image: String::new(),
            tooltip: String::new(),
            locked,
            medallions: Default::default(),
            features: String::new(),
            load_music: String::new(),
        }
    }
    fn slot(player: u32, start: Option<u32>, team: Option<i32>) -> Slot {
        Slot {
            player,
            name: None,
            template: None,
            start,
            color: None,
            ai: player != 1,
            difficulty: Default::default(),
            team,
        }
    }

    /// Synthetic populateRandomSideAndColor: random sides come only from playable,
    /// unlocked templates and random colors never repeat a taken one.
    #[test]
    fn random_sides_are_playable_and_colors_untaken() {
        let factions = [
            faction("FactionCivilian", "", false),
            faction("FactionAmerica", "CC", false),
            faction("FactionBoss", "CC", true),
            faction("FactionChina", "CC", false),
        ];
        let starts = [Some([0.0, 0.0]); 8];
        for seed in 0..40 {
            let mut slots: Vec<Slot> = (1..=8).map(|p| slot(p, None, None)).collect();
            slots[0].color = Some(3);
            let seats = resolve(&slots, &factions, 8, &starts, seed).unwrap();
            let mut colors: Vec<usize> = seats.iter().map(|s| s.color).collect();
            assert_eq!(colors[0], 3);
            colors.sort();
            colors.dedup();
            assert_eq!(colors.len(), 8, "seed {seed}");
            assert!(
                seats
                    .iter()
                    .all(|s| s.template == "FactionAmerica" || s.template == "FactionChina")
            );
        }
        let mut slots: Vec<Slot> = (1..=8).map(|p| slot(p, None, None)).collect();
        slots.push(slot(9, None, None));
        assert!(resolve(&slots, &factions, 8, &starts, 1).is_err());
    }

    /// Synthetic populateRandomStartPosition: after a fixed spot, a solo slot takes
    /// the free spot farthest from the taken ones and a team member the free spot
    /// closest to its team's first spot.
    #[test]
    fn random_starts_spread_teams_and_group_members() {
        let factions = [faction("FactionAmerica", "CC", false)];
        // Spots on a line at x = 0, 10, 20, 100.
        let starts = [0.0, 10.0, 20.0, 100.0].map(|x| Some([x, 0.0]));
        let slots = [slot(1, Some(1), None), slot(2, None, None)];
        let seats = resolve(&slots, &factions, 8, &starts, 5).unwrap();
        assert_eq!(seats[1].start, 4);
        // Team 0 lands first at the farthest spot (4), its member next to it (3).
        let slots = [
            slot(1, Some(1), None),
            slot(2, None, Some(0)),
            slot(3, None, Some(0)),
        ];
        let seats = resolve(&slots, &factions, 8, &starts, 5).unwrap();
        assert_eq!((seats[1].start, seats[2].start), (4, 3));
        // With nothing fixed, the first random slot draws any spot and the rest
        // still never share one.
        for seed in 0..20 {
            let slots = [
                slot(1, None, None),
                slot(2, None, None),
                slot(3, None, None),
            ];
            let seats = resolve(&slots, &factions, 8, &starts, seed).unwrap();
            let mut s: Vec<u32> = seats.iter().map(|s| s.start).collect();
            s.sort();
            s.dedup();
            assert_eq!(s.len(), 3);
        }
        let slots = [slot(1, Some(5), None)];
        assert!(resolve(&slots, &factions, 8, &starts, 1).is_err());
    }
    /// Synthetic startNewGame observer slots: an observer keeps FactionObserver, takes
    /// no spot from the players (even past the spot count) and lands on a taken one,
    /// or the first spot when nobody plays.
    #[test]
    fn observers_take_a_players_spot() {
        let factions = [faction("FactionAmerica", "CC", false)];
        let starts = [0.0, 100.0].map(|x| Some([x, 0.0]));
        let observer = |player| Slot {
            template: Some(OBSERVER.into()),
            ai: false,
            ..slot(player, Some(2), None)
        };
        for seed in 0..10 {
            let slots = [
                observer(1),
                slot(2, Some(2), None),
                slot(3, None, None),
                observer(4),
            ];
            let seats = resolve(&slots, &factions, 8, &starts, seed).unwrap();
            assert_eq!(seats[0].template, OBSERVER);
            assert_eq!((seats[1].start, seats[2].start), (2, 1));
            assert!([1, 2].contains(&seats[0].start) && [1, 2].contains(&seats[3].start));
        }
        let seats = resolve(&[observer(1)], &factions, 8, &starts, 3).unwrap();
        assert_eq!(seats[0].start, 1);
    }
}
