//! Multiplayer beacons (GameLogicDispatch's MSG_PLACE_BEACON, MSG_REMOVE_BEACON and
//! MSG_SET_BEACON_TEXT): each player's PlayerTemplate BeaconName object, at most
//! MultiplayerSettings' MaxBeaconsPerPlayer at a time, with a drawable caption.
use super::*;

impl World {
    /// The player's PlayerTemplate BeaconName.
    pub fn beacon_template(&self, player: u32) -> Option<&str> {
        self.players.as_ref()?.player(player)?.beacon.as_deref()
    }
    /// `countObjectsByThingTemplate` of the player's beacon template.
    pub fn beacon_count(&self, player: u32) -> u32 {
        let Some(name) = self.beacon_template(player) else {
            return 0;
        };
        self.objects()
            .filter(|o| o.actor.player == player && self.templates[o.template].name == name)
            .count() as u32
    }
    /// The player may place another beacon (the ButtonPlaceBeacon enable test).
    pub fn beacon_allowed(&self, player: u32) -> bool {
        let max = self.players.as_ref().map_or(0, |r| r.max_beacons);
        self.beacon_count(player) < max
    }
    /// `Drawable::getCaptionText` (MSG_SET_BEACON_TEXT).
    pub fn caption(&self, id: u32) -> Option<&str> {
        self.captions.get(&id).map(String::as_str)
    }
    /// MSG_PLACE_BEACON: a position off the map moves to its closest edge point; a
    /// defeated player or one without a beacon template is refused, as is one at the
    /// limit; otherwise the beacon is created for the player's default team.
    pub(super) fn place_beacon(&mut self, player: u32, mut position: [f32; 3]) {
        if let Some(t) = self.terrain.as_ref() {
            let e = t.info().extent;
            if position[0] < e.lo[0]
                || position[0] > e.hi[0]
                || position[1] < e.lo[1]
                || position[1] > e.hi[1]
            {
                position = self.closest_edge_point(position);
            }
        }
        let Some(name) = self.beacon_template(player).map(str::to_owned) else {
            self.notices.push(Notice::BeaconRefused {
                player,
                position,
                too_many: false,
            });
            return;
        };
        if self.single_player_defeated(player) {
            self.notices.push(Notice::BeaconRefused {
                player,
                position,
                too_many: false,
            });
            return;
        }
        if !self.beacon_allowed(player) {
            self.notices.push(Notice::BeaconRefused {
                player,
                position,
                too_many: true,
            });
            return;
        }
        let setup = Setup {
            id: None,
            player,
            unit: name,
            position,
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let Ok(object) = self.new_object(&setup) else {
            self.notices.push(Notice::BeaconRefused {
                player,
                position,
                too_many: false,
            });
            return;
        };
        self.register_spawned(object)
            .expect("registration of a beacon");
        self.notices.push(Notice::BeaconPlaced { player, object });
    }
    /// MSG_REMOVE_BEACON over everything the player has selected: its own beacons
    /// are destroyed, another player's are hidden for the local player alone.
    pub(super) fn remove_beacons(&mut self, player: u32) {
        let selected = self.selection(player).to_vec();
        for id in selected {
            let Some(o) = self.object(id) else { continue };
            let owner = o.actor.player;
            if self.beacon_template(owner) != Some(self.templates[o.template].name.as_str()) {
                continue;
            }
            if owner == player {
                self.destroy(id).ok();
                self.captions.remove(&id);
            } else {
                self.notices
                    .push(Notice::BeaconHidden { player, object: id });
            }
        }
    }
    /// MSG_SET_BEACON_TEXT: the selected group's captions (empty clears them).
    pub(super) fn set_beacon_text(&mut self, group: Option<Vec<u32>>, text: String) {
        for id in group.unwrap_or_default() {
            if text.is_empty() {
                self.captions.remove(&id);
            } else {
                self.captions.insert(id, text.clone());
            }
        }
    }
}
