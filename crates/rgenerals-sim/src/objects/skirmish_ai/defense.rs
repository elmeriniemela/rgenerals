//! AISkirmishPlayer::buildAIBaseDefense / buildAIBaseDefenseStructure (priority
//! build-list entries on the base circle toward an approach path) and
//! AIPlayer::buildUpgrade.
use super::*;
use std::f32::consts::PI;

/// The base defense placement counters and angles (m_curFrontBaseDefense ...).
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct Defenses {
    pub front: i32,
    pub flank: i32,
    front_left: f32,
    front_right: f32,
    left_flank_left: f32,
    left_flank_right: f32,
    right_flank_left: f32,
    right_flank_right: f32,
}
impl Defenses {
    /// The approach path the next defense covers: flank defenses alternate between
    /// Backdoor (even) and Flank (odd).
    fn path(&self, flank: bool) -> &'static str {
        match (flank, self.flank & 1) {
            (true, 1) => "Flank",
            (true, _) => "Backdoor",
            (false, _) => "Center",
        }
    }
    /// The next candidate's angle off the path direction: even selectors take the
    /// left angle then widen it, odd ones first widen the right angle.
    fn next_angle(&mut self, flank: bool, step: f32) -> f32 {
        let (selector, left, right) = if !flank {
            (self.front, &mut self.front_left, &mut self.front_right)
        } else if self.flank & 1 != 0 {
            (
                self.flank >> 1,
                &mut self.left_flank_left,
                &mut self.left_flank_right,
            )
        } else {
            (
                self.flank >> 1,
                &mut self.right_flank_left,
                &mut self.right_flank_right,
            )
        };
        if selector & 1 != 0 {
            *right -= step;
            *right
        } else {
            let angle = *left;
            *left += step;
            angle
        }
    }
    fn advance(&mut self, flank: bool) {
        if flank {
            self.flank += 1;
        } else {
            self.front += 1;
        }
    }
}

impl World {
    /// Player::buildBaseDefense -> AISkirmishPlayer::buildAIBaseDefense: the side's
    /// BaseDefenseStructure1.
    pub(in crate::objects) fn ai_build_base_defense(&mut self, player: u32, flank: bool) {
        let Some(i) = self.ai_index(player) else {
            return;
        };
        if let Some(name) = self.ai_ref(i).base_defense.clone() {
            self.ai_build_base_defense_structure(player, &name, flank);
        }
    }
    /// AISkirmishPlayer::computeSuperweaponTarget for Cluster Mines ("hackus brutus -
    /// mine the entrances to our base"): the base circle point toward this player's
    /// Center, Flank or Backdoor path (a random pick), else toward the middle of the
    /// enemy's structures.
    pub(in crate::objects) fn ai_cluster_mine_target(&mut self, i: usize) -> [f32; 3] {
        let player = self.ai_ref(i).player;
        let label = match self.random.logic.int(0, 2) {
            1 => "Flank",
            2 => "Backdoor",
            _ => "Center",
        };
        let start = self
            .players
            .as_ref()
            .and_then(|r| r.player(player))
            .map_or(0, |p| p.start_index.unwrap_or(0) as i32 + 1);
        let center = self.ai_ref(i).base_center;
        let base = [center[0], center[1], 0.0];
        let goal = match self.closest_waypoint_on_path(base, &format!("{label}{start}")) {
            Some(w) => self.waypoint_location(w),
            None => {
                let enemy = self.skirmish_enemy(player).unwrap_or(0);
                let b = self.structure_bounds(enemy);
                [b[0] + (b[2] - b[0]) / 2.0, b[1] + (b[3] - b[1]) / 2.0, 0.0]
            }
        };
        let offset = normalize([goal[0] - center[0], goal[1] - center[1]]);
        let radius = self.ai_ref(i).base_radius;
        let (x, y) = (
            center[0] + offset[0] * radius,
            center[1] + offset[1] * radius,
        );
        [x, y, self.ground_height(x, y)]
    }
    /// AISkirmishPlayer::buildAIBaseDefenseStructure: front defenses fan out from the
    /// base circle point toward this player's Center path (#1 toward it, then
    /// alternately either side); flank defenses alternate between the Backdoor and
    /// Flank paths. Candidates step two bounding diameters round the circle (base
    /// radius plus SkirmishBaseDefenseExtraDistance) until one is legal or the left
    /// angle passes 60 degrees; the legal one becomes a priority build-list entry.
    pub(in crate::objects) fn ai_build_base_defense_structure(
        &mut self,
        player: u32,
        name: &str,
        flank: bool,
    ) {
        // AIPlayer: the solo AI does not support it.
        let Some(i) = self.ai_index(player).filter(|&i| !self.ai_ref(i).mission) else {
            return;
        };
        let Some(template) = self.template_index(name) else {
            self.boundary(0, "skirmish AI: base defense template not loaded");
            return;
        };
        let start = self
            .players
            .as_ref()
            .and_then(|r| r.player(player))
            .map_or(0, |p| p.start_index.unwrap_or(0) as i32 + 1);
        let center = self.ai_ref(i).base_center;
        let base = [center[0], center[1], 0.0];
        loop {
            let path = self.ai_ref(i).defenses.path(flank);
            let goal = match self.closest_waypoint_on_path(base, &format!("{path}{start}")) {
                Some(w) => self.waypoint_location(w),
                None if flank => return,
                None => {
                    let enemy = self.skirmish_enemy(player).unwrap_or(0);
                    let b = self.structure_bounds(enemy);
                    [b[0] + (b[2] - b[0]) / 2.0, b[1] + (b[3] - b[1]) / 2.0, 0.0]
                }
            };
            let mut offset = normalize([goal[0] - center[0], goal[1] - center[1]]);
            let distance = self.ai_ref(i).base_radius
                + self
                    .skirmish
                    .as_ref()
                    .unwrap()
                    .rules
                    .base_defense_extra_distance;
            offset[0] *= distance;
            offset[1] *= distance;
            let radius = self.bounding_circle_radius(template).unwrap_or(0.0);
            let circumference = 2.0 * PI * distance;
            let step = 2.0 * PI * (radius * 4.0 / circumference);
            let angle = self.ai(i).defenses.next_angle(flank, step);
            if angle > PI / 3.0 {
                break;
            }
            let (s, c) = rgenerals_compat::numeric::sin_cos(angle);
            let at = [
                center[0] + offset[0] * c - offset[1] * s,
                center[1] + offset[1] * c + offset[0] * s,
                0.0,
            ];
            let place = self.skirmish.as_ref().unwrap().angles[template];
            let legal = self.legal_build(player, None, template, at, place).is_ok();
            self.ai(i).defenses.advance(flank);
            if legal {
                self.add_to_priority_build_list(i, name, at, place);
                break;
            }
        }
    }
    /// Player::addToPriorityBuildList: built once, ahead of the list.
    fn add_to_priority_build_list(&mut self, i: usize, name: &str, at: [f32; 3], angle: f32) {
        self.ai(i).build_list.insert(
            0,
            Entry {
                template: name.into(),
                location: at,
                angle,
                rebuilds: 1,
                initially_built: false,
                automatic: false,
                priority: true,
                object: None,
                timestamp: 0,
                under_construction: false,
                gatherers: None,
                current_gatherers: 0,
                name: String::new(),
                health: 100,
                unsellable: false,
            },
        );
    }
    /// AIPlayer::buildSpecificBuildingNearestTeam (AI_PLAYER_BUILD_TYPE_NEAREST_TEAM):
    /// at the team's first member, as written. Only when that spot is illegal does
    /// the search step squares of growing offset (one pathfind cell apart, offsets
    /// below 2 * SUPPLY_CENTER_CLOSE_DIST) around it, and the adjusted spot it finds
    /// joins the priority build list; a legal first spot builds nothing. The
    /// original tests the first spot for object overlap only; here every test is
    /// the full `legal_build`.
    pub(in crate::objects) fn ai_build_nearest_team(
        &mut self,
        player: u32,
        name: &str,
        instance: u32,
    ) {
        let Some(i) = self.ai_index(player) else {
            return;
        };
        let Some(template) = self.template_index(name) else {
            return;
        };
        let Some(location) = self
            .team_members(instance)
            .first()
            .map(|&id| self.object(id).unwrap().position)
        else {
            return;
        };
        let angle = self.skirmish.as_ref().unwrap().angles[template];
        let legal = |w: &World, x: f32, y: f32| {
            w.legal_build(player, None, template, [x, y, location[2]], angle)
                .is_ok()
        };
        if legal(self, location[0], location[1]) {
            return;
        }
        let mut valid = false;
        let mut at = location;
        let mut pos_offset = 0.0f32;
        while pos_offset < 2.0 * SUPPLY_CENTER_CLOSE_DIST {
            let offset = pos_offset / 2.0;
            let y = location[1] - offset;
            let mut x = location[0] - offset;
            while x <= location[0] + offset {
                at = [x, y, 0.0];
                valid = legal(self, x, y);
                if valid {
                    break;
                }
                at = [x, y + pos_offset, 0.0];
                valid = legal(self, x, y + pos_offset);
                x += PATHFIND_CELL_SIZE;
            }
            if valid {
                break;
            }
            let x = location[0] - offset;
            let mut y = location[1] - offset;
            while y <= location[1] + offset {
                at = [x, y, 0.0];
                valid = legal(self, x, y);
                if valid {
                    break;
                }
                at = [x + pos_offset, y, 0.0];
                valid = legal(self, x + pos_offset, y);
                y += PATHFIND_CELL_SIZE;
            }
            if valid {
                break;
            }
            pos_offset += 2.0 * PATHFIND_CELL_SIZE;
        }
        if valid {
            // All build list locations are ground relative.
            at[2] = 0.0;
            self.add_to_priority_build_list(i, name, at, angle);
        }
    }
    /// Player::buildUpgrade -> AIPlayer::buildUpgrade: a player upgrade neither queued
    /// nor complete and affordable is queued at the first finished build-list structure
    /// whose command set offers it.
    pub(in crate::objects) fn ai_build_upgrade(&mut self, player: u32, name: &str) {
        let Some(i) = self.ai_index(player) else {
            return;
        };
        let Some(upgrade) = self.retained.upgrades.get(name) else {
            return;
        };
        let cost = upgrade.cost;
        if !upgrade.player {
            return;
        }
        if self
            .player_upgrades
            .get(&player)
            .is_some_and(|s| s.in_production.contains(name) || s.completed.contains(name))
            || i64::from(self.money(player)) < i64::from(cost)
        {
            return;
        }
        let factories: Vec<u32> = self
            .ai_ref(i)
            .build_list
            .iter()
            .filter_map(|e| e.object)
            .collect();
        for id in factories {
            let Some(o) = self.object(id) else { continue };
            if o.conditions.constructing || self.site_under_construction(id) || o.sold {
                continue;
            }
            if self.queue_upgrade(id, name) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_defenses_fan_out_and_flank_defenses_alternate_paths() {
        let mut d = Defenses::default();
        let mut front = vec![];
        for _ in 0..5 {
            front.push(d.next_angle(false, 1.0));
            d.advance(false);
        }
        // #1 toward the path, then alternately one step either side.
        assert_eq!(front, [0.0, -1.0, 1.0, -2.0, 2.0]);
        let mut flank = vec![];
        for _ in 0..6 {
            flank.push((d.path(true), d.next_angle(true, 1.0)));
            d.advance(true);
        }
        // Each path has its own fan; the selector (count >> 1) picks the side.
        assert_eq!(
            flank,
            [
                ("Backdoor", 0.0),
                ("Flank", 0.0),
                ("Backdoor", -1.0),
                ("Flank", -1.0),
                ("Backdoor", 1.0),
                ("Flank", 1.0),
            ]
        );
    }
}
