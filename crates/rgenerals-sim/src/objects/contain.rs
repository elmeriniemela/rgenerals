//! `TransportContain` and `GarrisonContain` on `OpenContain`: entering by collision,
//! riding (held, out of the world), firing, and leaving. See docs/TRANSPORT.md and
//! docs/TRANSPORT.md.
use super::*;

/// A condition state's model conditions and its model's FIREPOINTnn positions.
pub type FirePointState = (Vec<String>, Vec<[f32; 3]>);

/// `TransportContainModuleData` with its `OpenContainModuleData` base.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportData {
    /// TunnelContain's `TimeForFullHeal`: riders live in the player's TunnelTracker.
    #[serde(default)]
    pub tunnel: Option<f32>,
    /// HealContain's `TimeForFullHeal` in frames: an OpenContain whose riders heal and
    /// leave once healed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heal: Option<u32>,
    pub slots: i32,
    /// `HealthRegen%PerSec`.
    pub health_regen: f32,
    /// `DamagePercentToUnits` (a fraction).
    pub damage_percent: f32,
    pub allow_inside: Vec<String>,
    pub forbid_inside: Vec<String>,
    pub allow_allies: bool,
    pub allow_enemies: bool,
    pub allow_neutral: bool,
    pub exit_delay: u32,
    /// OpenContain's DoorOpenTime in frames; zero leaves other door users alone.
    #[serde(default = "default_door_open_time")]
    pub door_open_time: u32,
    #[serde(default)]
    pub delay_exit_in_air: bool,
    #[serde(default)]
    pub destroy_riders_not_free: bool,
    pub exit_paths: i32,
    pub go_aggressive: bool,
    /// `KeepContainerVelocityOnExit`: a rider leaves with the container's velocity.
    #[serde(default)]
    pub keep_velocity: bool,
    /// `ExitPitchRate` (radians per frame), scaled by the rider's center of mass.
    #[serde(default)]
    pub exit_pitch_rate: f32,
    /// TransportContain's `ExitBone` and its pristine default-model position
    /// (host-prepared; None without the bone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_bone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_bone_offset: Option<[f32; 3]>,
    /// `OrientLikeContainerOnExit`.
    #[serde(default)]
    pub orient_like_container: bool,
    pub reset_mood: bool,
    /// Pristine (start, end) positions of the exit-path bones, path 1 first
    /// (host-prepared from the model; empty when the bones are missing).
    #[serde(default)]
    pub exit_bones: Vec<([f32; 3], [f32; 3])>,
    /// Pristine FIREPOINTnn bone positions, in order (host-prepared).
    #[serde(default)]
    pub fire_points: Vec<[f32; 3]>,
    /// The condition states (model conditions, FIREPOINTnn) whose own model moves the
    /// fire points, in file order (host-prepared; `getPristineBonePositions` of the
    /// current state). The Battle Bus hulk's SECOND_LIFE bunker has 40.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fire_point_states: Vec<FirePointState>,
    /// `PassengersInTurret`: the pristine position of TURRET_MAIN's bone, about which
    /// the fire points turn with the turret (host-prepared).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turret_pivot: Option<[f32; 3]>,
    /// `PassengersAllowedToFire`.
    #[serde(default)]
    pub passengers_fire: bool,
    /// `WeaponBonusPassedToPassengers`: riders' weapons add the container's
    /// weapon bonus conditions (the Battle Bus).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bonus_to_passengers: bool,
    /// TransportContain's `ArmedRidersUpgradeMyWeaponSet`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub armed_riders_upgrade: bool,
    /// `BurnedDeathToUnits` (default true).
    #[serde(default)]
    pub burned_death: bool,
    /// The OpenContain DieMux deciding whether `onDie` acts.
    pub mux: super::death::DieMux,
    /// Fields whose behavior is not ported (reported when they would act).
    #[serde(default)]
    pub unported: Vec<String>,
    /// A `GarrisonContain` (otherwise TransportContain).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garrison: Option<GarrisonData>,
    /// InternetHackContain: a Hacker that enters starts hacking.
    #[serde(default)]
    pub internet_hack: bool,
    /// RiderChangeContain: each allowed rider's template, WEAPON_RIDERn (1-8), command
    /// set and LocomotorSetType, and the ScuttleDelay once the rider leaves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rider_change: Vec<(String, u32, String, u8)>,
    #[serde(default)]
    pub scuttle_delay: u32,
    /// InitialPayload: riders created on the transport's first update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_payload: Option<(String, u32)>,
    /// An `OverlordContain` (a TransportContain whose first rider rides outside).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlord: Option<OverlordData>,
    /// A `HelixContain`: one portable structure rides outside as `portable_rider`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub helix: bool,
    /// A HelixContain's `PayloadTemplateName` list, created with the Helix.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helix_payload: Vec<String>,
    /// A HelixContain with `ShouldDrawPips = No` (the Spectre Gunships).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hides_pips: bool,
    /// A `RailedTransportContain`: riders come and go through its dock.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub railed: bool,
}

fn default_door_open_time() -> u32 {
    1
}

/// `OverlordContainModuleData` extras.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverlordData {
    /// `PayloadTemplateName`s, created and contained on creation.
    pub payload: Vec<String>,
    /// `ExperienceSinkForRider`: a portable rider's experience goes to the carrier.
    pub experience_sink: bool,
}

/// `GarrisonContainModuleData` extras and the host-read garrison points.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GarrisonData {
    /// Pristine FIREPOINTnn positions of the GARRISONED, DAMAGED GARRISONED and
    /// REALLYDAMAGED GARRISONED models.
    pub points: [Vec<[f32; 3]>; 3],
    /// `HealObjects` with `TimeForFullHeal` in frames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heal_frames: Option<f32>,
    /// GameData UnitDamagedThreshold / UnitReallyDamagedThreshold.
    pub thresholds: [f32; 2],
    /// `ImmuneToClearBuildingAttacks`: KILL_GARRISONED does not reach the riders.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub immune_to_clear: bool,
    /// `IsEnclosingContainer` (default yes): the Fire Base's riders stay in the
    /// world at its station points instead.
    #[serde(default = "enclosing_default")]
    pub enclosing: bool,
    /// Pristine STATIONnn positions of the GARRISONED model, at most ContainMax
    /// (host-read).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stations: Vec<[f32; 3]>,
    /// `MobileGarrison`: a mobile container keeps its riders at its position.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mobile: bool,
    /// `InitialRoster`: riders created with the container on its owner's default team.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<(String, u32)>,
}
fn enclosing_default() -> bool {
    true
}
/// A GarrisonGun drawable at an occupied garrison point: the gun barrel faces the
/// rider's target and shows its FIRING_A muzzle flash for MUZZLE_FLASH_LIFETIME
/// frames after the rider fires.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GarrisonGun {
    pub point: usize,
    pub position: [f32; 3],
    /// `setOrientation`, toward the target (0 until first oriented).
    pub angle: f32,
    /// `lastEffectFrame`: the frame the flash turned on, 0 when off.
    pub flash_frame: u32,
}
/// MUZZLE_FLASH_LIFETIME: LOGICFRAMES_PER_SECOND / 7.
const MUZZLE_FLASH_LIFETIME: u32 = 30 / 7;
/// MAX_GARRISON_POINTS.
const MAX_GARRISON_POINTS: usize = 40;

/// `OpenContain`/`TransportContain` runtime state.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ContainState {
    pub riders: Vec<u32>,
    pub extra_slots: i32,
    pub exit_not_busy: u32,
    pub which_exit: i32,
    pub door_close_countdown: u32,
    /// GarrisonContain: the rider at each garrison point (and its target) and the
    /// structure's original owner.
    pub points: Vec<Option<(u32, Option<u32>)>>,
    /// A non-enclosing garrison's m_stationPointList (world position, occupant),
    /// reloaded when `stations_loaded` (m_stationGarrisonPointsInitialized) is unset.
    pub stations: Vec<([f32; 3], Option<u32>)>,
    pub stations_loaded: bool,
    pub original_player: Option<u32>,
    /// m_originalTeam, recorded with `original_player`.
    pub original_team: Option<usize>,
    pub original_instance: Option<u32>,
    /// m_playerEnteredMask: the last rider's player and the one script pass that
    /// sees it. OpenContain::update clears the mask every frame, so an entry during
    /// the scripts shows to the rest of that pass, one during the object updates to
    /// the next frame's.
    #[serde(default)]
    pub entered: Option<(u32, u32)>,
    /// GarrisonContain's GarrisonGun effect drawables of an enclosing garrison, one
    /// per occupied point (`m_garrisonPointData[].effect`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guns: Vec<GarrisonGun>,
    /// OpenContain's m_conditionState for a watched carrier: the weapon, ATTACKING,
    /// damage and fire point state it last placed its riders under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition_state: Option<([WeaponCondition; 3], bool, body::BodyDamage, Option<usize>)>,
}

impl World {
    /// WeaponSet::getAbleToUseWeaponAgainstTarget(NULL, pos) for the firing
    /// passengers that groupAttackPosition checks before forwarding an order.
    pub(super) fn passenger_can_attack_position(&self, rider: u32, position: [f32; 3]) -> bool {
        if !self.passenger_may_fire(rider) {
            return false;
        }
        let Some(o) = self.object(rider) else {
            return false;
        };
        if self.total_anti_mask(o) & crate::weapon_set::ANTI_GROUND == 0 {
            return false;
        }
        let Some(range) = self.current_range(o) else {
            return false;
        };
        let mut origin = o.position;
        // Non-enclosing garrisons do not use fire points (WeaponSet::isWithinAttackRange).
        if let Some(ci) = o.contained_by.and_then(|id| self.index(id))
            && self
                .transport_data(ci)
                .is_some_and(|d| d.garrison.as_ref().is_some_and(|g| g.enclosing))
        {
            let Some(point) = self
                .closest_free_point(ci, position)
                .and_then(|i| self.garrison_point(ci, i))
            else {
                return false;
            };
            origin = point;
        }
        let (squared, _) =
            geometry::boundary_distance(origin, position, range.bounding_circle_radius, 0.0);
        geometry::within_range(
            squared,
            range.attack_range * self.range_bonus(rider),
            range.minimum_range,
        )
    }
    pub(super) fn transport_data(&self, index: usize) -> Option<std::sync::Arc<TransportData>> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::Transport { data, .. } => Some(data.clone()),
                _ => None,
            })
    }
    pub(super) fn transport_data_of(o: &Object) -> Option<&TransportData> {
        o.modules.iter().find_map(|m| match m {
            ModuleData::Transport { data, .. } => Some(&**data),
            _ => None,
        })
    }
    /// `getContainMax`: the transport's slot capacity (an Overlord's bunker's).
    pub fn contain_max(&self, id: u32) -> Option<i32> {
        let id = self.redirected_contain(id).unwrap_or(id);
        Some(self.transport_data(self.index(id)?)?.slots)
    }
    /// `ContainModuleInterface::getContainerPipsToShow` for `Drawable::drawContained`:
    /// (getContainMax, getContainCount + getExtraSlotsInUse, the INFANTRY riders).
    /// RiderChangeContain and a HelixContain without ShouldDrawPips show none, and
    /// an Overlord only its bunker's.
    pub fn container_pips(&self, id: u32) -> Option<(i32, i32, i32)> {
        let o = self.object(id)?;
        let data = Self::transport_data_of(o)?;
        if data.hides_pips {
            return None;
        }
        if data.overlord.is_some() {
            return self.container_pips(self.redirected_contain(id)?);
        }
        if !data.rider_change.is_empty() {
            return None;
        }
        let state = self.object(self.tunnel_primary(id))?.contain.as_ref()?;
        let infantry = state
            .riders
            .iter()
            .filter(|&&r| {
                self.object(r)
                    .is_some_and(|r| self.templates[r.template].is_kind_of("INFANTRY"))
            })
            .count() as i32;
        Some((
            data.slots,
            state.riders.len() as i32 + state.extra_slots,
            infantry,
        ))
    }
    /// The riders of a container, in contain-list order (`getContainedItemsList`).
    pub fn riders(&self, id: u32) -> Vec<u32> {
        self.object(self.contain_owner(id))
            .and_then(|o| o.contain.as_ref())
            .map_or(vec![], |c| c.riders.clone())
    }
    /// `clientVisibleContainedFlashAsSelected`: the riders that flash when `id` is
    /// selected. HelixContain flashes its portable structure; OverlordContain every
    /// portable structure in its own contain list; other contains none.
    pub fn flashed_riders(&self, id: u32) -> Vec<u32> {
        let Some(o) = self.object(id) else {
            return vec![];
        };
        let portable = |r: &u32| {
            self.object(*r)
                .is_some_and(|r| self.templates[r.template].is_kind_of("PORTABLE_STRUCTURE"))
        };
        match Self::transport_data_of(o) {
            Some(d) if d.helix => o.portable_rider.filter(portable).into_iter().collect(),
            Some(d) if d.overlord.is_some() => o
                .contain
                .iter()
                .flat_map(|c| c.riders.iter().copied())
                .filter(portable)
                .collect(),
            _ => vec![],
        }
    }
    /// `OverlordContain::getRedirectedContain`: a living Overlord whose first rider is
    /// a portable structure with a contain of its own (the Battle Bunker) passes its
    /// contain queries to that rider. `onDie` deactivates it.
    pub(super) fn redirected_contain(&self, id: u32) -> Option<u32> {
        let o = self.object(id)?;
        if Self::effectively_dead(o) {
            return None;
        }
        self.overlord_bunker(id)
    }
    /// An Overlord's first rider when it is a portable structure with a contain.
    fn overlord_bunker(&self, id: u32) -> Option<u32> {
        let o = self.object(id)?;
        Self::transport_data_of(o)?.overlord.as_ref()?;
        let rider = *o.contain.as_ref()?.riders.first()?;
        let r = self.object(rider)?;
        (self.templates[r.template].is_kind_of("PORTABLE_STRUCTURE")
            && Self::transport_data_of(r).is_some())
        .then_some(rider)
    }
    /// The container whose contain list answers for `id`: an Overlord's bunker, a
    /// tunnel network's primary tunnel, else itself.
    fn contain_owner(&self, id: u32) -> u32 {
        self.redirected_contain(id)
            .unwrap_or_else(|| self.tunnel_primary(id))
    }
    /// The container `rider` leaves when told to leave `container`: the redirected
    /// bunker it rides in, else `container`.
    fn exited_container(&self, container: u32, rider: u32) -> u32 {
        self.redirected_contain(container)
            .filter(|&b| self.contained_by(rider) == Some(b))
            .unwrap_or(container)
    }
    /// The player's TunnelTracker lives on their first living built tunnel; any other
    /// container is its own.
    fn tunnel_primary(&self, id: u32) -> u32 {
        let Some(o) = self.object(id) else {
            return id;
        };
        if !Self::transport_data_of(o).is_some_and(|d| d.tunnel.is_some()) {
            return id;
        }
        self.player_tunnels(o.actor.player)
            .first()
            .copied()
            .unwrap_or(id)
    }
    /// TunnelTracker::getCurNemesis's target checks: alive and not stealthed and
    /// undetected unless disguised.
    pub(super) fn nemesis_valid(&self, target: u32) -> bool {
        self.object(target).is_some_and(|o| {
            !(self.stealthed_undetected(target) && o.disguised.is_none())
                && !Self::effectively_dead(o)
        })
    }
    /// TunnelTracker::updateNemesis's target kinds.
    pub(super) fn nemesis_kind(&self, target: u32) -> bool {
        self.object(target).is_some_and(|o| {
            let t = &self.templates[o.template];
            ["VEHICLE", "STRUCTURE", "INFANTRY", "AIRCRAFT"]
                .iter()
                .any(|k| t.is_kind_of(k))
        })
    }
    /// `TunnelTracker::getCurNemesis`: forgotten after 4 seconds, or once dead or
    /// stealthed.
    fn cur_tunnel_nemesis(&mut self, player: u32) -> Option<u32> {
        let &(nemesis, stamp) = self.tunnel_nemesis.get(&player)?;
        if stamp + 4 * 30 < self.tick || !self.nemesis_valid(nemesis) {
            self.tunnel_nemesis.remove(&player);
            return None;
        }
        Some(nemesis)
    }
    /// `TunnelTracker::updateNemesis`: a new nemesis when there is none, else the
    /// current one's timestamp is refreshed.
    pub(super) fn update_tunnel_nemesis(&mut self, player: u32, target: u32) {
        match self.cur_tunnel_nemesis(player) {
            None if self.nemesis_kind(target) => {
                self.tunnel_nemesis.insert(player, (target, self.tick));
            }
            Some(n) if n == target => {
                self.tunnel_nemesis.insert(player, (n, self.tick));
            }
            _ => {}
        }
    }
    /// The player's TunnelTracker `m_tunnelIDs`: their living built tunnels, by ID.
    pub(super) fn player_tunnels(&self, player: u32) -> Vec<u32> {
        let mut tunnels: Vec<u32> = self
            .objects()
            .filter(|t| {
                t.actor.player == player
                    && Self::transport_data_of(t).is_some_and(|d| d.tunnel.is_some())
                    && !Self::effectively_dead(t)
                    && !t.sold
                    && !self.under_construction(t.actor.id)
                    && !self.pending_destroy.contains(&t.actor.id)
            })
            .map(|t| t.actor.id)
            .collect();
        tunnels.sort_unstable();
        tunnels
    }
    /// `TunnelContain::onDie` -> `TunnelTracker::onTunnelDestroyed`: the last tunnel takes
    /// its riders with it; otherwise they move to a remaining tunnel.
    fn tunnel_destroyed(&mut self, index: usize) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let Some(state) = self.objects[index].as_mut().unwrap().contain.take() else {
            return;
        };
        let primary = self.tunnel_primary(id);
        if primary == id {
            for rider in state.riders {
                self.queue_destroy(rider);
            }
            return;
        }
        let riders = state.riders.clone();
        if let Some(ci) = self.index(primary) {
            self.objects[ci].as_mut().unwrap().contain = Some(state);
        }
        for rider in riders {
            if let Some(ri) = self.index(rider) {
                self.objects[ri].as_mut().unwrap().contained_by = Some(primary);
            }
        }
    }
    /// `ContainModuleInterface::onSelling` (the tunnel's is `tunnel_sold`): a
    /// GarrisonContain removes everyone at once, then an OpenContain orders all riders
    /// out (`orderAllPassengersToExit`, CMD_FROM_AI).
    pub(super) fn contain_on_selling(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let Some(data) = Self::transport_data_of(o) else {
            return;
        };
        if data.tunnel.is_some() {
            self.tunnel_sold(index);
            return;
        }
        let id = o.actor.id;
        if data.garrison.is_some() {
            for rider in self.riders(id) {
                self.remove_from_contain(id, rider, false);
            }
        }
        self.order_all_passengers_to_exit(id);
    }
    /// `OpenContain::orderAllPassengersToExit(CMD_FROM_AI, FALSE)`.
    pub(super) fn order_all_passengers_to_exit(&mut self, id: u32) {
        for rider in self.riders(id) {
            self.command(
                rider,
                CommandSource::Ai,
                |ai, view, rng, effects, _, ctx| {
                    ai.exit_object(view, rider, rng, effects, ctx, id, CommandSource::Ai)
                },
            );
        }
    }
    /// `TransportContain::onCapture` (also RiderChangeContain, InternetHackContain and
    /// RailedTransportContain): on a change of owner the riders of a sniped
    /// (DISABLED_UNMANNED) vehicle are all put out at once, so the next one out does
    /// not recapture it; any other transport orders them all to exit.
    pub(super) fn transport_on_capture(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let Some(data) = Self::transport_data_of(o) else {
            return;
        };
        if data.garrison.is_some()
            || data.tunnel.is_some()
            || data.heal.is_some()
            || data.overlord.is_some()
            || data.helix
        {
            return;
        }
        let (id, unmanned) = (o.actor.id, o.unmanned);
        if unmanned {
            for rider in self.riders(id) {
                self.remove_from_contain(id, rider, false);
            }
        } else {
            self.order_all_passengers_to_exit(id);
        }
    }
    /// `TunnelContain::onSelling`: riders leave a last tunnel, else move to another.
    fn tunnel_sold(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        if !Self::transport_data_of(o).is_some_and(|d| d.tunnel.is_some()) {
            return;
        }
        let id = o.actor.id;
        if self.tunnel_primary(id) == id {
            // removeAllContained: each rider back at the tunnel's position.
            for rider in self.riders(id) {
                self.tunnel_removed(id, rider);
            }
        } else {
            self.tunnel_destroyed(index);
        }
    }
    /// `TunnelContain::removeFromContain`: `TunnelContain::onRemoving` puts the rider
    /// back at the position of `container`, the tunnel it leaves by, which plays the
    /// unload sounds.
    fn tunnel_removed(&mut self, container: u32, rider: u32) -> Option<[f32; 3]> {
        let primary = self.object(rider).and_then(|o| o.contained_by)?;
        self.remove_from_contain(primary, rider, false);
        if let Some(Notice::Removed { container: c, .. }) = self.notices.last_mut() {
            *c = container;
        }
        let from = self.object(container)?.position;
        self.set_position(rider, from).expect("tunnel position");
        Some(from)
    }
    /// `OpenContain::exitObjectViaDoor` for a tunnel (TunnelContain inherits it): out
    /// at the ExitStart bone, then aiFollowPath to ExitEnd twice.
    fn tunnel_exit(&mut self, container: u32, rider: u32) {
        let Some((end, mover)) = self.tunnel_exit_path(container, rider) else {
            return;
        };
        let path = vec![end, end];
        self.command(
            rider,
            CommandSource::Ai,
            |ai, view, rng, effects, _, ctx| {
                ai.follow_exit_path(view, rider, rng, effects, ctx, path, container, true, false)
            },
        );
        self.tunnel_exit_goal(mover, end);
    }
    /// `OpenContain::exitObjectInAHurry` (a tunnel guard leaving by `container`): out
    /// at the ExitStart bone and `doQuickExit` along to ExitEnd, leaving the rider's
    /// guard state in place.
    pub(super) fn exit_in_a_hurry(&mut self, container: u32, rider: u32) {
        let Some((end, mover)) = self.tunnel_exit_path(container, rider) else {
            return;
        };
        self.command(
            rider,
            CommandSource::Ai,
            |ai, view, rng, effects, _, ctx| {
                ai.quick_exit(view, rider, rng, effects, ctx, vec![end]);
                true
            },
        );
        self.tunnel_exit_goal(mover, end);
    }
    fn tunnel_exit_goal(&mut self, mover: Option<Mover>, end: [f32; 3]) {
        if let (Some(m), Some(finder)) = (mover, self.pathfinder.as_mut()) {
            let layer = finder.layer_for_destination(end);
            finder.update_goal(&m, end, layer);
        }
    }
    /// The two tunnel exits' shared start: removeFromContain, the rider placed at the
    /// ExitStart bone (getSingleLogicalBonePosition falls back on the tunnel's
    /// position) facing as the tunnel, and ExitEnd adjusted to a free destination,
    /// with collisions ignored for a second.
    fn tunnel_exit_path(
        &mut self,
        container: u32,
        rider: u32,
    ) -> Option<([f32; 3], Option<Mover>)> {
        let from = self.tunnel_removed(container, rider)?;
        let (ci, ri) = (self.index(container)?, self.index(rider)?);
        let data = self.transport_data(ci).unwrap();
        self.open_contain_door(ci, data.door_open_time);
        let layer = Self::object_layer(self.objects[ci].as_ref().unwrap());
        let angle = self
            .partition
            .as_ref()
            .unwrap()
            .entry(container)
            .unwrap()
            .angle;
        let n = data.exit_paths;
        let path_index = match self.objects[ci].as_mut().unwrap().contain.as_mut() {
            Some(state) if n > 1 => {
                let which = state.which_exit;
                state.which_exit = (state.which_exit % n) + 1;
                which as usize - 1
            }
            _ => 0,
        };
        let (sin, cos) = rgenerals_compat::numeric::sin_cos(angle);
        let world = |p: [f32; 3]| {
            [
                from[0] + p[0] * cos - p[1] * sin,
                from[1] + p[0] * sin + p[1] * cos,
                from[2] + p[2],
            ]
        };
        let (start, mut end) = data
            .exit_bones
            .get(path_index)
            .filter(|_| n > 0)
            .map_or((from, from), |&(s, e)| (world(s), world(e)));
        self.set_position(rider, start).expect("exit start");
        self.set_orientation(rider, angle)
            .expect("exit orientation");
        self.set_object_layer(ri, layer);
        let now = self.tick;
        let mover = self.mover(ri);
        let mut finder = self.pathfinder.take().unwrap();
        if let Some(fp) = self.footprint(ri) {
            finder.classify_object_footprint(&fp, true, now);
        }
        if let Some(m) = &mover {
            let mut m = *m;
            m.ignored_obstacle = 0;
            finder.adjust_to_possible_destination(&m, &UnitsView(self), start, &mut end);
        }
        self.pathfinder = Some(finder);
        self.set_ignore_collision_time(rider, 30);
        Some((end, mover))
    }
    /// `getContainCount` and OpenContain's `m_stealthUnitsContained` (riders of
    /// KINDOF_STEALTH_GARRISON).
    pub(super) fn stealth_garrison_counts(&self, id: u32) -> (usize, usize) {
        let riders = self.riders(id);
        let stealth = riders
            .iter()
            .filter(|&&r| {
                self.object(r)
                    .is_some_and(|o| self.templates[o.template].is_kind_of("STEALTH_GARRISON"))
            })
            .count();
        (riders.len(), stealth)
    }
    /// GarrisonContain's `m_hideGarrisonedStateFromNonallies` as
    /// `recalcApparentControllingPlayer` leaves it after every entry, exit and rider
    /// detection change: all riders STEALTH_GARRISON and the first not DETECTED.
    fn hides_garrison(&self, o: &Object) -> bool {
        let id = o.actor.id;
        let (count, stealth) = self.stealth_garrison_counts(id);
        Self::transport_data_of(o).is_some_and(|d| d.garrison.is_some())
            && count > 0
            && stealth == count
            && self
                .riders(id)
                .first()
                .and_then(|&r| self.object(r))
                .is_some_and(|r| self.tick >= r.detected_until)
    }
    /// `ContainModuleInterface::getApparentControllingPlayer`: a garrison that hides
    /// its stealthy riders looks like its original owner to players its owner is not
    /// allied with; other garrisons show their owner, other containers none.
    pub(super) fn apparent_controller(&self, o: &Object, observer: u32) -> Option<u32> {
        Self::transport_data_of(o)?.garrison.as_ref()?;
        let owner = o.actor.player;
        if self.hides_garrison(o)
            && let Some(original) = o.contain.as_ref().and_then(|c| c.original_player)
            && self.player_team_relationship(owner, observer)
                != crate::players::Relationship::Allies
        {
            return Some(original);
        }
        Some(owner)
    }
    /// The player `observer` (None: an observer, who sees the owner) takes the
    /// object's owner to be: a hidden stealth garrison's original owner.
    pub fn apparent_owner(&self, id: u32, observer: Option<u32>) -> Option<u32> {
        let o = self.object(id)?;
        Some(
            observer
                .and_then(|p| self.apparent_controller(o, p))
                .unwrap_or(o.actor.player),
        )
    }
    /// OBJECT_STATUS_DETECTED.
    pub fn detected(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| self.tick < o.detected_until)
    }
    /// ActionManager's `appearsToContainFriendlies`: `observer`'s team does not
    /// count the container's apparent owner (its default team) as an enemy.
    pub(super) fn appears_to_contain_friendlies(&self, o: &Object, observer: &Object) -> bool {
        self.apparent_controller(o, observer.actor.player)
            .is_some_and(|apparent| {
                self.team_relationship_to_player(observer, apparent)
                    != crate::players::Relationship::Enemies
            })
    }
    /// PartitionFilterStealthedAndUndetected's container case: an object whose riders
    /// are all STEALTH_GARRISON, the first undetected, under an apparent owner that
    /// is `observer`'s enemy, counts as stealthed.
    pub(super) fn stealth_garrisoned_for(&self, o: &Object, observer: u32) -> bool {
        let id = o.actor.id;
        let (count, stealth) = self.stealth_garrison_counts(id);
        count > 0
            && stealth == count
            && self
                .riders(id)
                .first()
                .and_then(|&r| self.object(r))
                .is_some_and(|r| self.tick >= r.detected_until)
            && self
                .apparent_controller(o, observer)
                .is_some_and(|apparent| {
                    self.player_team_relationship(observer, apparent)
                        == crate::players::Relationship::Enemies
                })
    }
    /// A garrisoned structure clear-building attacks reach: occupied and not
    /// `ImmuneToClearBuildingAttacks` (`ActiveBody::estimateDamage`).
    pub(super) fn clearable_garrison(&self, id: u32) -> bool {
        let Some(index) = self.index(id) else {
            return false;
        };
        self.transport_data(index)
            .is_some_and(|d| d.garrison.as_ref().is_some_and(|g| !g.immune_to_clear))
            && !self.riders(id).is_empty()
    }
    /// `ActiveBody::attemptDamage` DAMAGE_KILL_GARRISONED: the first `amount` (floored)
    /// living riders die, each kill scored for the damager.
    pub(super) fn kill_garrisoned(&mut self, damager: u32, victim: usize, amount: f32) {
        let id = self.objects[victim].as_ref().unwrap().actor.id;
        if !self.clearable_garrison(id) {
            return;
        }
        let kills = real_to_int_floor(amount).max(0) as usize;
        let living: Vec<u32> = self
            .riders(id)
            .into_iter()
            .filter(|&r| self.object(r).is_some_and(|o| !Self::effectively_dead(o)))
            .take(kills)
            .collect();
        for rider in living {
            if let Some(index) = self.index(rider) {
                self.score_the_kill(damager, index);
            }
            self.kill_object(rider);
            // recordClearedGarrisonedBuilding, for the rider's own player.
            if let Some(owner) = self.object(rider).map(|o| o.actor.player) {
                self.academy_cleared_garrison(owner);
            }
        }
    }
    /// `projectileHandleCollision`'s garrison hit kill: up to `count` living riders of
    /// the required (and none of the forbidden) kinds die, scored for the launcher.
    /// True when one died: the projectile is destroyed instead of detonating.
    pub(super) fn garrison_hit_kill(
        &mut self,
        launcher: u32,
        other: u32,
        spec: &crate::projectile::GarrisonHitKill,
    ) -> bool {
        if !self.clearable_garrison(other) {
            return false;
        }
        let mut killed = 0;
        for rider in self.riders(other) {
            if killed >= spec.count {
                break;
            }
            let Some(o) = self.object(rider) else {
                continue;
            };
            let t = &self.templates[o.template];
            if Self::effectively_dead(o)
                || !spec.required.iter().all(|k| t.is_kind_of(k))
                || spec.forbidden.iter().any(|k| t.is_kind_of(k))
            {
                continue;
            }
            if let Some(index) = self.index(rider) {
                self.score_the_kill(launcher, index);
            }
            self.kill_object(rider);
            killed += 1;
        }
        if killed > 0
            && let Some(fx) = &spec.fx
        {
            self.death_fx(other, fx, true);
        }
        if killed > 0
            && let Some(owner) = self.object(launcher).map(|o| o.actor.player)
        {
            self.academy_cleared_garrison(owner);
        }
        killed > 0
    }
    /// `BunkerBusterBehavior::bustTheBunker` (on death): without UpgradeRequired nothing
    /// happens. A remembered victim with a bustable container (garrison or tunnel;
    /// CaveContain is not ported) ejects each rider and hurts it by 100 of the
    /// occupant weapon's damage and death types, or kills them all without one. The
    /// shockwave weapon fires from the victim (or the missile) at its position.
    pub(super) fn bust_the_bunker(
        &mut self,
        id: u32,
        upgrade: Option<String>,
        shockwave: Option<String>,
        occupant_weapon: Option<String>,
        detonation_fx: Option<String>,
    ) {
        let Some(o) = self.object(id) else { return };
        if let Some(upgrade) = upgrade
            && !self
                .player_upgrades
                .get(&o.actor.player)
                .is_some_and(|s| s.completed.contains(&upgrade))
        {
            return;
        }
        let target = o.bunker_victim.filter(|&v| self.object(v).is_some());
        let fx_object = target.unwrap_or(id);
        if let Some(target) = target
            && self
                .object(target)
                .and_then(Self::transport_data_of)
                .is_some_and(|d| d.garrison.is_some() || d.tunnel.is_some())
        {
            let primary = self.tunnel_primary(target);
            match occupant_weapon.map(|w| self.retained.temp_weapons.get(&w).cloned()) {
                Some(Some(w)) => {
                    // harmAndForceExitAllContained.
                    for rider in self.riders(primary) {
                        self.remove_from_contain(primary, rider, true);
                        self.damage_from(rider, id, 100.0, w.damage_type, &w.death_type);
                    }
                }
                Some(None) => self.boundary(id, "weapon: occupant damage weapon is unsupported"),
                None => {
                    for rider in self.riders(primary) {
                        self.kill_object(rider);
                    }
                }
            }
        }
        if let Some(fx) = detonation_fx {
            self.death_fx(fx_object, &fx, true);
        }
        if let (Some(weapon), Some(at)) = (shockwave, self.object(fx_object).map(|o| o.position)) {
            self.fire_temp_weapon(&weapon, fx_object, at);
        }
    }
    /// The object has a GarrisonContain module.
    pub fn garrisonable(&self, id: u32) -> bool {
        self.object(id)
            .and_then(Self::transport_data_of)
            .is_some_and(|d| d.garrison.is_some())
    }
    pub fn contained_by(&self, id: u32) -> Option<u32> {
        self.object(id)?.contained_by
    }
    pub(super) fn under_construction_site(&self, id: u32) -> bool {
        self.under_construction(id)
    }
    pub(super) fn under_construction(&self, id: u32) -> bool {
        self.construction
            .as_ref()
            .and_then(|c| c.report.sites.get(&id))
            .is_some_and(|s| s.under_construction)
    }
    /// `TransportContain::isValidContainerFor` (with OpenContain's tests).
    pub(super) fn valid_container_for(
        &self,
        container: u32,
        rider: u32,
        check_capacity: bool,
    ) -> bool {
        let container = self.redirected_contain(container).unwrap_or(container);
        let (Some(c), Some(r)) = (self.object(container), self.object(rider)) else {
            return false;
        };
        let t = &self.templates[r.template];
        if self.is_parachute(container) {
            // ParachuteContain::isValidContainerFor: OpenContain's kind and relationship
            // tests (every relationship is allowed by default), a transport slot or
            // INFANTRY/PARACHUTABLE, and one rider at a time.
            let data = self.parachute_data(container);
            return data.allow_inside.iter().any(|k| t.is_kind_of(k))
                && !data.forbid_inside.iter().any(|k| t.is_kind_of(k))
                && (t.transport_slots != 0
                    || t.is_kind_of("INFANTRY")
                    || t.is_kind_of("PARACHUTABLE"))
                && self.riders(container).is_empty();
        }
        let Some(data) = self.transport_data(self.index(container).unwrap()) else {
            return false;
        };
        // HelixContain::isValidContainerFor: a portable structure while it has none.
        if data.helix && t.is_kind_of("PORTABLE_STRUCTURE") && c.portable_rider.is_none() {
            return true;
        }
        // TunnelTracker::isValidContainerFor: anything of the owner but aircraft.
        if data.tunnel.is_some() {
            let count = self.riders(container).len() as i32;
            return r.actor.player == c.actor.player
                && !t.is_kind_of("AIRCRAFT")
                && (!check_capacity || count < data.slots);
        }
        if !data.allow_inside.iter().any(|k| t.is_kind_of(k))
            || data.forbid_inside.iter().any(|k| t.is_kind_of(k))
        {
            return false;
        }
        // RiderChangeContain::isValidContainerFor never checks capacity: the new rider
        // kicks the old one out (`onContaining`).
        let check_capacity = check_capacity && data.rider_change.is_empty();
        let allowed = if self.allied(r, c) {
            data.allow_allies
        } else if self.hostile(r, c) {
            data.allow_enemies
        } else {
            data.allow_neutral
        };
        if !allowed {
            return false;
        }
        // OpenContain::isValidContainerFor has no capacity test.
        if data.heal.is_some() {
            return true;
        }
        if let Some(g) = &data.garrison {
            // GarrisonContain::isValidContainerFor.
            if c.actor.health <= 0.0 {
                return false;
            }
            let really_damaged = garrison_condition(c, g) == 2 && c.actor.health > 0.0;
            if really_damaged
                && !self.templates[c.template].is_kind_of("GARRISONABLE_UNTIL_DESTROYED")
            {
                return false;
            }
            if t.is_kind_of("NO_GARRISON") {
                return false;
            }
            let count = c.contain.as_ref().map_or(0, |s| s.riders.len());
            return !check_capacity || (count as i32) < data.slots;
        }
        if r.actor.player != c.actor.player {
            return false;
        }
        let slots = t.transport_slots;
        if slots == 0 {
            return false;
        }
        if !check_capacity {
            return true;
        }
        let state = c.contain.clone().unwrap_or_default();
        state.extra_slots + state.riders.len() as i32 + slots <= data.slots
    }
    /// `ActionManager::canGetHealedAt` for a player's click.
    pub fn can_get_healed_at(&self, id: u32, depot: u32) -> bool {
        self.can_get_healed_from(id, depot, CommandSource::Player)
    }
    /// `ActionManager::canGetHealedAt`.
    fn can_get_healed_from(&self, id: u32, depot: u32, source: CommandSource) -> bool {
        let (Some(o), Some(d)) = (self.object(id), self.object(depot)) else {
            return false;
        };
        self.allied(o, d)
            && !self.shrouded_for_action(id, depot, source)
            && !Self::effectively_dead(d)
            && !self.under_construction(id)
            && !self.under_construction(depot)
            && !d.sold
            && self.templates[o.template].is_kind_of("INFANTRY")
            && self.templates[d.template].is_kind_of("HEAL_PAD")
            && !(o.has_body && o.actor.health == o.max_health)
    }
    /// `privateGetHealed`: enter the heal pad when it can heal us.
    pub(super) fn get_healed(&mut self, id: u32, depot: u32, source: CommandSource) {
        if !self.can_get_healed_from(id, depot, source) {
            return;
        }
        let o = self.object(id).unwrap();
        let mobile = !self.templates[o.template].is_kind_of("IMMOBILE");
        self.command(id, source, |ai, view, rng, effects, _, ctx| {
            ai.enter_object(view, id, rng, effects, ctx, depot, mobile, source)
        });
    }
    /// `ActionManager::canEnterObject` for a transport.
    /// AIUpdateInterface canEnter as the right click evaluates it.
    pub fn can_enter(&self, id: u32, target: u32) -> bool {
        self.can_enter_object(id, target, true, CommandSource::Player)
    }
    pub(super) fn can_enter_object(
        &self,
        id: u32,
        target: u32,
        check_capacity: bool,
        source: CommandSource,
    ) -> bool {
        self.can_enter_object_mode(id, target, check_capacity, false, source)
    }
    pub fn can_combat_drop(&self, id: u32, target: u32) -> bool {
        self.can_enter_object_mode(id, target, false, true, CommandSource::Player)
    }
    fn can_enter_object_mode(
        &self,
        id: u32,
        target: u32,
        check_capacity: bool,
        combat: bool,
        source: CommandSource,
    ) -> bool {
        let (Some(o), Some(t)) = (self.object(id), self.object(target)) else {
            return false;
        };
        if id == target || Self::effectively_dead(t) || self.shrouded_for_action(id, target, source)
        {
            return false;
        }
        if self.under_construction(id) || self.under_construction(target) || t.sold {
            return false;
        }
        let (ot, tt) = (&self.templates[o.template], &self.templates[t.template]);
        if ot.is_kind_of("IGNORED_IN_GUI")
            || ot.is_kind_of("MOB_NEXUS")
            || tt.is_kind_of("IGNORED_IN_GUI")
        {
            return false;
        }
        // A microwave tank has soldered the doors shut.
        if t.subdued {
            return false;
        }
        if ot.is_kind_of("STRUCTURE") || ot.is_kind_of("IMMOBILE") {
            return false;
        }
        // Any infantry may take over an unmanned vehicle, unless REJECT_UNMANNED.
        if ot.is_kind_of("INFANTRY") && t.unmanned && !ot.is_kind_of("REJECT_UNMANNED") {
            return true;
        }
        // An airborne aircraft may land at its own player's airfield where it holds a
        // space, or (runway aircraft) finds a free one. One assigned to a carrier deck
        // may not while its world height is at most the deck height.
        if ot.is_kind_of("AIRCRAFT") && tt.is_kind_of("FS_AIRFIELD") {
            if o.on_deck && self.carrier_deck_height(id) >= o.position[2] {
                return false;
            }
            return self.height_above_terrain(o) > 0.0
                && o.actor.player == t.actor.player
                && self.parking_airfield(target).is_some()
                && (self.has_reserved_space(target, id)
                    || (!ot.is_kind_of("PRODUCED_AT_HELIPAD")
                        && self.can_reserve_space(target, id)));
        }
        // A pilot enters a vehicle by colliding with it, without any capacity.
        if self.would_like_to_collide(id, t) {
            return true;
        }
        // An Overlord's contain answers through its bunker.
        let target = self.redirected_contain(target).unwrap_or(target);
        let t = self.object(target).unwrap();
        let tt = &self.templates[t.template];
        let Some(data) = self.transport_data(self.index(target).unwrap()) else {
            return false;
        };
        // isHealContain: no point in healing at full health.
        if data.heal.is_some() && o.actor.health == o.max_health {
            return false;
        }
        if combat {
            return !tt.kind_of.iter().any(|k| k.starts_with("FS_"));
        }
        let mut check = check_capacity;
        if o.actor.player != t.actor.player {
            let (count, stealth) = self.stealth_garrison_counts(target);
            if count > stealth || tt.kind_of.iter().any(|k| k.starts_with("FS_")) {
                return false;
            }
            // Stealth-garrisoned: the riders will be put out, so no capacity check.
            if stealth > 0 {
                check = false;
            }
        }
        if check && ot.transport_slots == 0 {
            return false;
        }
        // RiderChangeContain::isValidContainerFor: listed riders only, never once scuttled.
        let data = self.transport_data(self.index(target).unwrap()).unwrap();
        if !data.rider_change.is_empty()
            && (t.scuttle_at.is_some()
                || !data.rider_change.iter().any(|r| {
                    r.0 == ot.name
                        || self
                            .template_index(&r.0)
                            .is_some_and(|t| self.templates[t].is_equivalent_to(ot))
                }))
        {
            return false;
        }
        self.valid_container_for(target, id, check)
    }
    /// `TransportContain::reserveDoorForExit` after `isExitBusy`.
    pub(super) fn exit_door(&self, id: u32, container: u32) -> Option<ai::ExitDoor> {
        let container = self.exited_container(container, id);
        let c = self.object(container)?;
        let data = self.transport_data(self.index(container)?)?;
        // OpenContain's door; a tunnel's riders are listed on the primary tunnel.
        if data.tunnel.is_some() {
            return Some(ai::ExitDoor::Open);
        }
        let state = c.contain.as_ref()?;
        if data.garrison.is_some() {
            // OpenContain: never busy, always DOOR_1.
            return Some(ai::ExitDoor::Open);
        }
        if c.ai.as_ref().is_some_and(|a| {
            a.is_chinook() && !a.chinook_landed() && !(a.chinook_dropping() && self.can_rappel(id))
        }) || (data.delay_exit_in_air && self.height_above_terrain(c) > 0.0)
        {
            return Some(ai::ExitDoor::Busy);
        }
        if self.tick < state.exit_not_busy {
            return Some(ai::ExitDoor::Busy);
        }
        // isSpecificRiderFreeToExit (TransportAIUpdate is always FREE_TO_EXIT): the
        // rider's AI checks its locomotor against the terrain at this position.
        let _ = id;
        Some(ai::ExitDoor::Ready(c.position, Self::object_layer(c)))
    }
    /// `OpenContain::onCollide` for a container touched by `other`.
    pub(super) fn contain_on_collide(&mut self, container: u32, other: u32) {
        let Some(o) = self.object(other) else { return };
        if o.ai.as_ref().and_then(Ai::enter_target) != Some(container) {
            return;
        }
        // Riders of another player are put out (a stealth garrison exposed), so no
        // two players share a container.
        let player = o.actor.player;
        for rider in self.riders(container) {
            let Some(ri) = self.index(rider) else {
                continue;
            };
            let r = self.objects[ri].as_ref().unwrap();
            if r.actor.player == player {
                continue;
            }
            let (stealthy, has_ai) = (
                self.templates[r.template].is_kind_of("STEALTH_GARRISON"),
                r.ai.is_some(),
            );
            if has_ai {
                if stealthy {
                    self.mark_detected(ri);
                }
                self.command(
                    rider,
                    CommandSource::Ai,
                    |ai, view, rng, effects, _, ctx| {
                        ai.exit_object(view, rider, rng, effects, ctx, container, CommandSource::Ai)
                    },
                );
            } else {
                // removeFromContain(rider, TRUE).
                if stealthy {
                    self.mark_detected(ri);
                }
                self.remove_from_contain(container, rider, false);
            }
        }
        if !self.valid_container_for(container, other, true) {
            return;
        }
        self.add_to_contain(container, other);
    }
    /// `OpenContain::addToContain` with `TransportContain::onContaining` and
    /// `Object::onContainedBy`.
    pub(super) fn add_to_contain(&mut self, container: u32, rider: u32) {
        let container = self.contain_owner(container);
        let (Some(ci), Some(ri)) = (self.index(container), self.index(rider)) else {
            return;
        };
        if self.objects[ri].as_ref().unwrap().contained_by.is_some() {
            return;
        }
        // OpenContain::addToContain: a booby-trapped container blows up on its rider.
        if self.check_and_detonate_booby_trap(container, Some(rider))
            && (self.dead_id(container) || self.dead_id(rider))
        {
            return;
        }
        // HelixContain::addToContain: the first portable structure is only told the
        // carrier is its container; it stays in the world, outside the contain list.
        if self.transport_data(ci).is_some_and(|d| d.helix)
            && self.templates[self.objects[ri].as_ref().unwrap().template]
                .is_kind_of("PORTABLE_STRUCTURE")
            && self.objects[ci].as_ref().unwrap().portable_rider.is_none()
        {
            self.objects[ci].as_mut().unwrap().portable_rider = Some(rider);
            self.objects[ri].as_mut().unwrap().contained_by = Some(container);
            self.update_helix_portable(ci);
            return;
        }
        let slots = self.templates[self.objects[ri].as_ref().unwrap().template].transport_slots;
        let state = self.objects[ci]
            .as_mut()
            .unwrap()
            .contain
            .get_or_insert_with(|| ContainState {
                which_exit: 1,
                ..Default::default()
            });
        state.riders.push(rider);
        state.extra_slots += slots - 1;
        let player = self.objects[ri].as_ref().unwrap().actor.player;
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        // The engine is out of the world while scripts run.
        let pass = self.tick + u32::from(self.scripts.is_some());
        state.entered = Some((player, pass));
        self.update_loaded_condition(ci);
        let enclosing = self.enclosing_container_for(container, rider);
        // addOrRemoveObjFromWorld(rider, false): out of the partition and the
        // pathfinder (AI groups are per command here, so leaveGroup has nothing to do).
        if enclosing && let Some(p) = &mut self.partition {
            if let Some(entry) = p.entry(rider) {
                let angle = entry.angle;
                self.objects[ri].as_mut().unwrap().angle = angle;
            }
            p.unregister(rider);
        }
        if enclosing && let (Some(mover), Some(finder)) = (self.mover(ri), self.pathfinder.as_mut())
        {
            finder.remove_pos(&mover);
            finder.remove_goal(&mover);
        }
        let o = self.objects[ri].as_mut().unwrap();
        o.held = true;
        o.contained_by = Some(container);
        o.contained_frame = self.tick;
        if self.is_parachute(container) {
            let c = &mut self.objects[ri].as_mut().unwrap().conditions;
            c.parachuting = false;
            c.freefall = true;
        }
        // Object::onContainedBy: relook (a garrison looks on, a transport does not).
        self.handle_shroud(rider);
        if self
            .transport_data(ci)
            .is_some_and(|d| d.garrison.is_some())
        {
            // GarrisonContain::onContaining: an enclosed rider sits at the structure's
            // position with the GARRISONED weapon bonus; the structure takes its owner.
            let position = self.objects[ci].as_ref().unwrap().position;
            let o = self.objects[ri].as_mut().unwrap();
            o.garrisoned = true;
            if enclosing {
                o.position = position;
                self.trigger_moved(ri);
            }
            let owner = self.objects[ri].as_ref().unwrap().actor.player;
            self.academy_garrisoned(owner);
            self.recalc_garrison_owner(ci);
        }
        if self.transport_data(ci).is_some_and(|d| d.tunnel.is_some()) {
            let player = self.objects[ri].as_ref().unwrap().actor.player;
            self.academy_entered_tunnel(player);
        }
        self.overlord_on_containing(ci, ri);
        // HelixContain::onContaining: passengers fire with the GARRISONED bonus.
        if self.transport_data(ci).is_some_and(|d| d.helix) {
            self.objects[ri].as_mut().unwrap().garrisoned = true;
        }
        // OverlordContain and HelixContain::onContaining: a stealthed carrier grants
        // stealth to a portable structure; its own StealthUpdate governs it after.
        if self
            .transport_data(ci)
            .is_some_and(|d| d.helix || d.overlord.is_some())
            && self.templates[self.objects[ri].as_ref().unwrap().template]
                .is_kind_of("PORTABLE_STRUCTURE")
            && self.objects[ci].as_ref().unwrap().stealthed
        {
            self.receive_grant(ri, true, 0);
        }
        self.redeploy_occupants(container);
        // RiderChangeContain::onContaining: once its payload exists, a bike evacuates
        // every rider instantly (aiEvacuateInstantly), the newcomer included since it is
        // already listed, without scuttling (m_containing). Each exits by the door and
        // goes idle when AIExitInstantlyState succeeds.
        let replacing = self
            .transport_data(ci)
            .is_some_and(|d| !d.rider_change.is_empty())
            && self.objects[ci].as_ref().unwrap().payload_created;
        if replacing {
            self.rider_containing = true;
            for r in self.riders(container) {
                self.remove_from_contain(container, r, false);
                self.idle_object(r);
            }
            self.rider_containing = false;
        }
        self.rider_changed(ci, ri, true);
        if replacing {
            // addToContain's onContainedBy still runs: the newcomer stands outside,
            // UNSELECTABLE and MASKED, believing the bike contains it.
            let o = self.objects[ri].as_mut().unwrap();
            o.contained_by = Some(container);
            o.contained_frame = self.tick;
            o.masked = true;
            o.unselectable = true;
        }
        self.let_riders_upgrade_weapon_set(ci);
        if self.transport_data(ci).is_some_and(|d| d.internet_hack) {
            self.hack_internet(rider, CommandSource::Ai);
        }
        // OBJECT_STATUS_UNSELECTABLE: the client drops it from the selection.
        for selection in self.selections.values_mut() {
            selection.retain(|&s| s != rider);
        }
        // OpenContain::onContaining's SoundEnter and doLoadSound (ParachuteContain
        // overrides onContaining).
        if !self.is_parachute(container) {
            self.notices.push(Notice::Contained {
                container,
                rider,
                sounds: !self.quiet_loads,
            });
        }
    }
    /// The contain modules' `onObjectCreated` payloads, while the new object is built
    /// (the payload takes the next IDs). Objects a setup places before the world has
    /// its partition get theirs on their first update instead.
    pub(super) fn create_contain_payloads(&mut self, index: usize) {
        let Some(data) = self.transport_data(index) else {
            return;
        };
        if self.partition.is_none() {
            return;
        }
        let id = self.objects[index].as_ref().unwrap().actor.id;
        // GarrisonContain::onObjectCreated: the InitialRoster.
        if let Some((unit, count)) = data.garrison.as_ref().and_then(|g| g.roster.as_ref())
            && !self.objects[index].as_ref().unwrap().payload_created
        {
            self.objects[index].as_mut().unwrap().payload_created = true;
            let o = self.objects[index].as_ref().unwrap();
            let (player, position) = (o.actor.player, o.position);
            self.quiet_loads = true;
            for _ in 0..*count {
                if let Some(rider) = self.new_payload_object(unit, player, position, 0.0) {
                    if self.valid_container_for(id, rider, true) {
                        self.add_to_contain(id, rider);
                    } else {
                        self.boundary(id, "contain: InitialRoster is not valid for its garrison");
                    }
                }
            }
            self.quiet_loads = false;
        }
        // OverlordContain and HelixContain::onObjectCreated -> createPayload.
        let payload = data
            .overlord
            .as_ref()
            .map_or(&data.helix_payload, |o| &o.payload);
        if (data.overlord.is_some() || data.helix)
            && !self.objects[index].as_ref().unwrap().payload_created
        {
            self.objects[index].as_mut().unwrap().payload_created = true;
            let o = self.objects[index].as_ref().unwrap();
            let (player, position, angle) = (o.actor.player, o.position, o.angle);
            self.quiet_loads = true;
            for unit in payload {
                if let Some(rider) = self.new_payload_object(unit, player, position, angle) {
                    if self.valid_container_for(id, rider, true) {
                        self.add_to_contain(id, rider);
                    } else {
                        self.boundary(id, "contain: payload is not valid for its carrier");
                    }
                }
            }
            self.quiet_loads = false;
        }
    }
    /// `TransportContain::update` and its OpenContain door timer.
    pub(super) fn update_transport(&mut self, index: usize) -> u32 {
        let data = self.transport_data(index).unwrap();
        // HelixContain::update: the portable structure takes the carrier's position
        // and heading before TransportContain's update.
        if data.helix {
            self.update_helix_portable(index);
        }
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let c = self.objects[index].as_mut().unwrap();
        if let Some(state) = &mut c.contain
            && state.door_close_countdown > 0
        {
            state.door_close_countdown -= 1;
            if state.door_close_countdown == 0 {
                c.conditions.contain_door_open = Some(false);
            }
        }
        // TransportContain::update: createPayload once. A Helix or Overlord marks its
        // payload created with its own list instead.
        if let Some((unit, count)) = &data.initial_payload
            && !data.helix
            && data.overlord.is_none()
            && !self.objects[index].as_ref().unwrap().payload_created
        {
            let o = self.objects[index].as_ref().unwrap();
            let (player, position) = (o.actor.player, o.position);
            self.quiet_loads = true;
            for _ in 0..*count {
                if let Some(rider) = self.new_payload_object(unit, player, position, 0.0)
                    && self.can_enter(rider, id)
                {
                    self.add_to_contain(id, rider);
                }
            }
            self.quiet_loads = false;
            // m_payloadCreated is set after the payload is contained.
            self.objects[index].as_mut().unwrap().payload_created = true;
        }
        self.create_contain_payloads(index);
        // OpenContain::monitorConditionChanges: new model conditions redeploy the
        // riders. Only a carrier whose fire points turn with its turret or move with
        // its condition state's model is watched (elsewhere the same pose gives the
        // same points), on the conditions that change while it stands: its weapons'
        // firing states, ATTACKING, damage state and fire point state.
        if data.turret_pivot.is_some() || !data.fire_point_states.is_empty() {
            let o = self.objects[index].as_ref().unwrap();
            let key = (
                o.conditions.weapons,
                o.conditions.attacking,
                self.damage_state(o),
                self.fire_point_state(o, &data),
            );
            let state = self.objects[index]
                .as_mut()
                .unwrap()
                .contain
                .get_or_insert_with(|| ContainState {
                    which_exit: 1,
                    ..Default::default()
                });
            if state.condition_state != Some(key) {
                state.condition_state = Some(key);
                self.redeploy_occupants(id);
            }
        }
        // TunnelContain::update: TunnelTracker::healObjects, per tunnel, as the source.
        if let Some(frames) = data.tunnel {
            let now = self.tick;
            for rider in self.riders(id) {
                let Some(ri) = self.index(rider) else {
                    continue;
                };
                let o = self.objects[ri].as_ref().unwrap();
                let amount = if (now - o.contained_frame) as f32 >= frames {
                    o.max_health
                } else {
                    o.max_health / frames
                };
                self.heal_object(ri, amount, id);
            }
            // An enemy that hit this tunnel within the last second becomes the nemesis.
            let o = self.objects[index].as_ref().unwrap();
            if let Some(source) = o.last_damage_source
                && o.last_damage_frame + 30 > now
                && let Some(attacker) = self.object(source)
                && self.hostile(o, attacker)
            {
                let player = o.actor.player;
                self.update_tunnel_nemesis(player, source);
            }
            return SLEEP_NONE;
        }
        // HealContain::update: doHeal each rider; a fully healed one leaves by DOOR_1.
        if let Some(frames) = data.heal {
            let now = self.tick;
            for rider in self.riders(id) {
                let Some(ri) = self.index(rider) else {
                    continue;
                };
                let o = self.objects[ri].as_ref().unwrap();
                let done = now - o.contained_frame >= frames;
                let amount = if done {
                    o.max_health
                } else {
                    o.max_health / frames as f32
                };
                self.heal_object(ri, amount, id);
                if done {
                    self.exit_via_door(id, rider);
                }
            }
            return SLEEP_NONE;
        }
        if let Some(g) = &data.garrison {
            // GarrisonContain::update: dead riders leave, points follow the targets,
            // riders heal.
            for rider in self.riders(id) {
                let dead = self.object(rider).is_some_and(Self::effectively_dead);
                if dead {
                    self.remove_from_contain(id, rider, false);
                    // HUGE_FRAME_IN_FUTURE: never marked during its death.
                    if let Some(ri) = self.index(rider) {
                        self.objects[ri].as_mut().unwrap().occlusion_safe = self.tick + 30 * 1000;
                    }
                }
            }
            self.match_garrison_points(index);
            if let Some(frames) = g.heal_frames {
                let now = self.tick;
                for rider in self.riders(id) {
                    let Some(ri) = self.index(rider) else {
                        continue;
                    };
                    let o = self.objects[ri].as_ref().unwrap();
                    let amount = if (now - o.contained_frame) as f32 >= frames {
                        o.max_health
                    } else {
                        o.max_health / frames
                    };
                    self.heal_object(ri, amount, id);
                }
            }
            // moveObjectsWithMe while Object::isMobile.
            let c = self.objects[index].as_ref().unwrap();
            if g.mobile
                && !self.templates[c.template].is_kind_of("IMMOBILE")
                && !c.disabled(self.tick)
            {
                let position = c.position;
                for rider in self.riders(id) {
                    let _ = self.set_position(rider, position);
                }
            }
            return SLEEP_NONE;
        }
        if data.health_regen != 0.0 {
            for rider in self.riders(id) {
                let Some(ri) = self.index(rider) else {
                    continue;
                };
                let o = self.objects[ri].as_ref().unwrap();
                if o.actor.health < o.max_health {
                    let regen = o.max_health * data.health_regen / 100.0 * (1.0 / 30.0);
                    self.heal_object(ri, regen, id);
                }
            }
        }
        SLEEP_NONE
    }
    /// `OpenContain::exitObjectViaDoor` (DOOR_1).
    pub(super) fn exit_via_door(&mut self, container: u32, rider: u32) {
        let container = self.exited_container(container, rider);
        let (Some(ci), Some(ri)) = (self.index(container), self.index(rider)) else {
            return;
        };
        let data = self.transport_data(ci).unwrap();
        if data.garrison.is_some() {
            self.garrison_exit(ci, ri);
            return;
        }
        if data.tunnel.is_some() {
            self.tunnel_exit(container, rider);
            return;
        }
        // RailedTransportContain::exitObjectViaDoor asks its own module (not the
        // object) for the dock interface, finds none and lets no one out.
        if data.railed {
            return;
        }
        // removeFromContain: back into the world at the container's position.
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        let Some(slot) = state.riders.iter().position(|&r| r == rider) else {
            return;
        };
        state.riders.remove(slot);
        self.update_loaded_condition(ci);
        self.open_contain_door(ci, data.door_open_time);
        let c = self.objects[ci].as_ref().unwrap();
        let (container_position, container_template) = (c.position, c.template);
        let container_angle = self
            .partition
            .as_ref()
            .unwrap()
            .entry(container)
            .unwrap()
            .angle;
        let template = self.objects[ri].as_ref().unwrap().template;
        let immobile = self.templates[template].is_kind_of("IMMOBILE");
        let angle = self.objects[ri].as_ref().unwrap().angle;
        let geometry = self.retained.geometries[template];
        let position = self.objects[ri].as_ref().unwrap().position;
        self.partition
            .as_mut()
            .unwrap()
            .register(rider, position, angle, geometry, immobile)
            .expect("re-registered rider");
        self.set_position(rider, container_position)
            .expect("container position");
        let layer = Self::object_layer(self.objects[ci].as_ref().unwrap());
        self.set_object_layer(ri, layer);
        // TransportContain::onRemoving.
        let now = self.tick;
        let slots = self.templates[template].transport_slots;
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        state.extra_slots -= slots - 1;
        state.exit_not_busy = now + data.exit_delay;
        let o = self.objects[ri].as_mut().unwrap();
        o.held = false;
        o.contained_by = None;
        self.rider_changed(ci, ri, false);
        self.let_riders_upgrade_weapon_set(ci);
        // Object::onRemovedFrom: relook from outside.
        self.handle_shroud(rider);
        // ResetMoodCheckTimeOnExit: wakeUpAndAttemptToTarget acts only on an idle AI,
        // and the rider is still in AI_EXIT.
        // GoAggressiveOnExit: AI_AGGRESSIVE (it only matters to computer players).
        if data.go_aggressive
            && let Some(ai) = self.objects[ri].as_mut().unwrap().ai.as_mut()
        {
            ai.set_attitude(ai::AI_AGGRESSIVE);
        }
        // Exit paths: ExitStartNN/ExitEndNN bones, cycling 1..n.
        let n = data.exit_paths;
        if n <= 0 {
            if let Some(fp) = self.footprint(ri)
                && let Some(finder) = self.pathfinder.as_mut()
            {
                finder.classify_object_footprint(&fp, true, now);
            }
            return;
        }
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        let path_index = if n > 1 {
            let which = state.which_exit;
            state.which_exit = (state.which_exit % n) + 1;
            which as usize - 1
        } else {
            0
        };
        let Some(&(start, end)) = data.exit_bones.get(path_index) else {
            self.boundary(
                container,
                "transport: exit path bones missing from the model",
            );
            return;
        };
        let world = |p: [f32; 3]| {
            let (s, c) = rgenerals_compat::numeric::sin_cos(container_angle);
            [
                container_position[0] + p[0] * c - p[1] * s,
                container_position[1] + p[0] * s + p[1] * c,
                container_position[2] + p[2],
            ]
        };
        let (start, mut end) = (world(start), world(end));
        self.set_position(rider, start).expect("exit start");
        self.set_orientation(rider, container_angle)
            .expect("exit orientation");
        // Matching the transport's layer keeps the exit spot off the ground below a deck.
        self.set_object_layer(ri, layer);
        let _ = container_template;
        let mover = self.mover(ri);
        let mut finder = self.pathfinder.take().unwrap();
        if let Some(fp) = self.footprint(ri) {
            finder.classify_object_footprint(&fp, true, now);
        }
        if let Some(m) = &mover {
            finder.update_pos(m, start);
        }
        // An idle vehicle container gives its cell back to the pathfinder.
        let idle_vehicle = self.objects[ci]
            .as_ref()
            .unwrap()
            .ai
            .as_ref()
            .is_some_and(|a| a.state() == Some(ai::AI_IDLE))
            && self.templates[self.objects[ci].as_ref().unwrap().template].is_kind_of("VEHICLE");
        if idle_vehicle && let Some(cm) = self.mover(ci) {
            finder.remove_pos(&cm);
            finder.update_pos(&cm, container_position);
            let layer = finder.layer_for_destination(container_position);
            finder.update_goal(&cm, container_position, layer);
        }
        if let Some(m) = &mover {
            let mut m = *m;
            m.ignored_obstacle = 0;
            finder.adjust_to_possible_destination(&m, &UnitsView(self), start, &mut end);
        }
        self.pathfinder = Some(finder);
        // The units often come out at the same position: ignore collisions briefly.
        self.set_ignore_collision_time(rider, 30);
        let path = vec![end, end];
        self.command(
            rider,
            CommandSource::Ai,
            |ai, view, rng, effects, _, ctx| {
                ai.follow_exit_path(view, rider, rng, effects, ctx, path, container, true, false)
            },
        );
        if let (Some(m), Some(finder)) = (mover, self.pathfinder.as_mut()) {
            let layer = finder.layer_for_destination(end);
            finder.update_goal(&m, end, layer);
        }
    }
    /// PartitionFilterRejectBuildings' `getContain() && isAbleToAttack()` for a
    /// structure (a garrison with soldiers inside, a Tunnel Network's gun).
    pub(super) fn garrison_can_attack(&self, o: &Object) -> bool {
        Self::transport_data_of(o).is_some() && self.is_able_to_attack(o)
    }
    /// `TransportContain::isPassengerAllowedToFire(id)`: infantry riders of an
    /// uncontained container that lets passengers fire.
    pub(super) fn passenger_may_fire(&self, rider: u32) -> bool {
        let Some(container) = self.object(rider).map(|r| r.contained_by) else {
            return false;
        };
        container.is_none_or(|c| self.passenger_may_fire_in(c, rider))
    }
    /// `isPassengerAllowedToFire(rider)` of `container`'s contain.
    pub(super) fn passenger_may_fire_in(&self, container: u32, rider: u32) -> bool {
        let Some(r) = self.object(rider) else {
            return false;
        };
        let Some(ci) = self.index(container) else {
            return false;
        };
        if self.objects[ci]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::HelixPortable { .. }))
        {
            let c = self.objects[ci].as_ref().unwrap();
            return c.portable_rider == Some(rider) && c.contained_by.is_none();
        }
        let Some(data) = self.transport_data(ci) else {
            return false;
        };
        if data.garrison.is_some() {
            // GarrisonContain::isPassengerAllowedToFire: never while DISABLED_SUBDUED
            // (a Microwave Tank's building disabler).
            return !self.objects[ci].as_ref().unwrap().subdued;
        }
        let c = self.objects[ci].as_ref().unwrap();
        if data.helix {
            // HelixContain::isPassengerAllowedToFire: never from a contained carrier;
            // the portable structure always, infantry by TransportContain's rule.
            return c.contained_by.is_none()
                && (c.portable_rider == Some(rider)
                    || self.templates[r.template].is_kind_of("INFANTRY")
                        && (data.passengers_fire || c.passengers_fire_upgrade));
        }
        if data.overlord.is_some() {
            // OverlordContain::isPassengerAllowedToFire: infantry or portable structures
            // of an uncontained carrier, then OpenContain's flag.
            let t = &self.templates[r.template];
            return (t.is_kind_of("INFANTRY") || t.is_kind_of("PORTABLE_STRUCTURE"))
                && c.contained_by.is_none()
                && (data.passengers_fire || c.passengers_fire_upgrade);
        }
        if !self.templates[r.template].is_kind_of("INFANTRY") {
            return false;
        }
        // TransportContain::isPassengerAllowedToFire: a bunker riding an Overlord or a
        // Helix asks its carrier.
        if let Some(carrier) = c.contained_by
            && self
                .object(carrier)
                .and_then(Self::transport_data_of)
                .is_some_and(|d| d.overlord.is_some() || d.helix)
        {
            return self.passenger_may_fire_in(carrier, rider);
        }
        (data.passengers_fire || c.passengers_fire_upgrade) && c.contained_by.is_none()
    }
    /// `OpenContain::redeployOccupants`: riders, last first, take the next fire
    /// point (cycling), or the container's position without fire points.
    pub(super) fn redeploy_occupants(&mut self, container: u32) {
        let Some(ci) = self.index(container) else {
            return;
        };
        // OverlordContain redirects its count but not getContainList: the Overlord
        // places its own riders (the bunker), not the bunker's.
        let riders = if self
            .transport_data(ci)
            .is_some_and(|d| d.overlord.is_some())
        {
            let o = self.objects[ci].as_ref().unwrap();
            o.contain.as_ref().map_or(vec![], |c| c.riders.clone())
        } else {
            self.riders(container)
        };
        if riders.is_empty() {
            return;
        }
        if self
            .transport_data(ci)
            .is_some_and(|d| d.garrison.is_some())
        {
            // GarrisonContain::redeployOccupants keeps riders on their points; a
            // non-enclosing garrison forgets its stations and assigns them afresh.
            if let Some(state) = self.objects[ci].as_mut().unwrap().contain.as_mut() {
                state.stations_loaded = false;
            }
            self.match_garrison_points(ci);
            return;
        }
        let c = self.objects[ci].as_ref().unwrap();
        let points =
            self.transport_data(ci)
                .map_or(vec![], |d| match self.fire_point_state(c, &d) {
                    Some(i) => d.fire_point_states[i].1.clone(),
                    None => d.fire_points.clone(),
                });
        let position = c.position;
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(container))
            .map_or(c.angle, |e| e.angle);
        let (s, cs) = rgenerals_compat::numeric::sin_cos(angle);
        // getSingleLogicalBonePositionOnTurret: a fire point in the turret turns
        // about the turret bone by the logic turret angle.
        let pivot = self.transport_data(ci).and_then(|d| d.turret_pivot);
        let turret = match pivot {
            Some(_) => c.ai.as_ref().and_then(Ai::turret_angle).unwrap_or(0.0),
            None => 0.0,
        };
        let (ts, tc) = rgenerals_compat::numeric::sin_cos(turret);
        let mut next = 0;
        for rider in riders.into_iter().rev() {
            let at = if points.is_empty() {
                position
            } else {
                let mut p = points[next];
                if let Some([x, y, _]) = pivot {
                    let (dx, dy) = (p[0] - x, p[1] - y);
                    p[0] = x + dx * tc - dy * ts;
                    p[1] = y + dx * ts + dy * tc;
                }
                next = (next + 1) % points.len();
                [
                    position[0] + p[0] * cs - p[1] * s,
                    position[1] + p[0] * s + p[1] * cs,
                    position[2] + p[2],
                ]
            };
            if !self.enclosing_container_for(container, rider) {
                // setTransformMatrix: the rider in the world takes the carrier's
                // heading, turned with the turret when it rides there.
                let _ = self.set_orientation(rider, angle + turret);
                let _ = self.set_position(rider, at);
            } else if let Some(ri) = self.index(rider) {
                self.objects[ri].as_mut().unwrap().position = at;
                self.trigger_moved(ri);
            }
        }
    }
    /// The fire point state `findBestInfo` picks for the carrier's held model
    /// conditions (None: the default state's fire points).
    fn fire_point_state(&self, o: &Object, data: &TransportData) -> Option<usize> {
        if data.fire_point_states.is_empty() {
            return None;
        }
        let held = self.held_conditions(o);
        crate::weapon_set::best_state(
            data.fire_point_states.iter().map(|(c, _)| c.as_slice()),
            &held,
        )
    }
    /// `ContainModule::isEnclosingContainerFor`: an Overlord's first rider (its
    /// portable structure) rides outside, in the world; every other rider is enclosed.
    /// A GarrisonContain answers its `IsEnclosingContainer` for every rider.
    pub(super) fn enclosing_container_for(&self, container: u32, rider: u32) -> bool {
        let Some(c) = self.object(container) else {
            return true;
        };
        // HelixContain::isEnclosingContainerFor: never its portable structure.
        if c.portable_rider == Some(rider) {
            return false;
        }
        let data = Self::transport_data_of(c);
        if let Some(g) = data.as_ref().and_then(|d| d.garrison.as_ref()) {
            return g.enclosing;
        }
        !(data.is_some_and(|d| d.overlord.is_some())
            && c.contain.as_ref().and_then(|s| s.riders.first()) == Some(&rider))
    }
    /// Whether a contained object's drawable is hidden (`addOrRemoveObjFromWorld`).
    pub fn enclosed(&self, id: u32) -> bool {
        self.object(id)
            .and_then(|o| o.contained_by)
            .is_some_and(|c| self.enclosing_container_for(c, id))
    }
    /// `OverlordContain::onContaining`: a portable structure gives its experience to
    /// the carrier, and one with its own contain (the Battle Bunker) takes the
    /// carrier's contain queries from then on (`redirected_contain`).
    fn overlord_on_containing(&mut self, ci: usize, ri: usize) {
        let Some(overlord) = self.transport_data(ci).and_then(|d| d.overlord.clone()) else {
            return;
        };
        let r = self.objects[ri].as_ref().unwrap();
        let t = &self.templates[r.template];
        if !t.is_kind_of("PORTABLE_STRUCTURE") {
            return;
        }
        let carrier = self.objects[ci].as_ref().unwrap().actor.id;
        if overlord.experience_sink {
            self.objects[ri].as_mut().unwrap().experience_sink = Some(carrier);
        }
    }
    /// `OpenContain::onDie` (its DieMux already applied): the damage share for
    /// riders, killRidersWhoAreNotFreeToExit, then removeAllContained, which
    /// scatters the riders of a dead container.
    pub(super) fn contain_on_die(&mut self, index: usize) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let data = self.transport_data(index).unwrap();
        if data.tunnel.is_some() {
            self.tunnel_destroyed(index);
            return;
        }
        // OverlordContain::onDie: deactivate the redirection and kill the bunker,
        // whose own onDie hurts and frees its riders.
        if data.overlord.is_some()
            && let Some(bunker) = self.overlord_bunker(id)
        {
            self.kill_object(bunker);
        }
        // HelixContain::onDie: the portable structure dies with the carrier.
        if data.helix
            && let Some(rider) = self.objects[index].as_ref().unwrap().portable_rider
        {
            self.kill_object(rider);
        }
        self.damage_contained(index, data.damage_percent, data.burned_death);
        if data.garrison.is_none() && data.heal.is_none() {
            for rider in self.riders(id) {
                if !self.rider_free_to_exit(id, rider) {
                    if data.destroy_riders_not_free {
                        // TheGameLogic->destroyObject: at the end of the update when
                        // the container dies during one (a shot).
                        if self.destroy(rider).is_err() {
                            self.queue_destroy(rider);
                        }
                    } else {
                        self.kill_object(rider);
                    }
                }
            }
        }
        for rider in self.riders(id) {
            self.remove_from_contain(id, rider, true);
        }
    }
    /// OpenContain::processDamageToContained, shared by transports and parachutes.
    pub(super) fn damage_contained(&mut self, index: usize, percent: f32, burned_death: bool) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if percent > 0.0 {
            // processDamageToContained: UNRESISTABLE, BURNED (or NORMAL) death.
            let death = if burned_death { "BURNED" } else { "NORMAL" };
            for rider in self.riders(id) {
                let Some(ri) = self.index(rider) else {
                    continue;
                };
                let amount = self.objects[ri].as_ref().unwrap().max_health * percent;
                if let Some(hit) =
                    self.hit(ri, amount, crate::damage_types::DamageType::Unresistable)
                {
                    let mut events = vec![];
                    self.finish_hit(id, ri, hit, death, &mut |e| events.push(e));
                    self.deferred_events.extend(events);
                }
                let o = self.objects[ri].as_ref().unwrap();
                if !Self::effectively_dead(o) && percent == 1.0 {
                    self.kill_object(rider);
                }
            }
        }
    }
    /// TransportContain::isSpecificRiderFreeToExit.
    pub(super) fn rider_free_to_exit(&self, container: u32, rider: u32) -> bool {
        let Some(c) = self.object(container) else {
            return false;
        };
        // RailedTransportContain::isSpecificRiderFreeToExit.
        if Self::transport_data_of(c).is_some_and(|d| d.railed) {
            return !self.railed_dock_closed(container);
        }
        if c.ai.as_ref().is_some_and(|a| {
            a.is_chinook()
                && !a.chinook_landed()
                && !(a.chinook_dropping() && self.can_rappel(rider))
        }) {
            return false;
        }
        if self
            .index(container)
            .and_then(|i| self.mover(i))
            .is_some_and(|m| m.airborne)
        {
            return true;
        }
        let Some(m) = self.index(rider).and_then(|i| self.mover(i)) else {
            return false;
        };
        self.pathfinder.as_ref().is_some_and(|p| {
            p.valid_movement_terrain_on(Self::object_layer(c), m.surfaces, c.position)
        })
    }
    /// `removeFromContainViaIterator` with TransportContain::onRemoving; a dead
    /// container scatters the rider.
    /// TransportContain::onRemoving's KeepContainerVelocityOnExit: the rider gets the
    /// container's velocity times its own mass as a motive force. The exit pitch rate
    /// is presentation here.
    fn keep_container_velocity(&mut self, container: u32, rider: u32, pitch_rate: f32) {
        let velocity = match self.physics.get(&container) {
            Some((_, p)) => p.snapshot().velocity,
            None => return,
        };
        let Some(angle) = self.object(rider).map(|o| o.angle) else {
            return;
        };
        let now = self.tick;
        if let Some((_, physics)) = self.physics.get_mut(&rider) {
            let mass = physics.definition().mass;
            let _ = physics.apply_motive_force(
                velocity.map(|v| v * mass),
                [
                    rgenerals_compat::numeric::cos(angle),
                    rgenerals_compat::numeric::sin(angle),
                ],
                now,
            );
            let rate = physics.definition().center_of_mass_offset * pitch_rate;
            physics.set_pitch_rate(rate);
        }
    }
    pub(super) fn remove_from_contain(&mut self, container: u32, rider: u32, scatter: bool) {
        let container = self.exited_container(container, rider);
        let (Some(ci), Some(ri)) = (self.index(container), self.index(rider)) else {
            return;
        };
        // A ParachuteContain has no transport data.
        let data = self.transport_data(ci);
        let parachute = self.is_parachute(container);
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        let Some(slot) = state.riders.iter().position(|&r| r == rider) else {
            return;
        };
        state.riders.remove(slot);
        self.update_loaded_condition(ci);
        if parachute {
            let c = &mut self.objects[ri].as_mut().unwrap().conditions;
            c.freefall = false;
            c.parachuting = false;
        }
        let enclosing = self.enclosing_container_for(container, rider);
        let c = self.objects[ci].as_ref().unwrap();
        let container_position = c.position;
        let template = self.objects[ri].as_ref().unwrap().template;
        let immobile = self.templates[template].is_kind_of("IMMOBILE");
        let o = self.objects[ri].as_ref().unwrap();
        let (angle, position) = (o.angle, o.position);
        let geometry = self.retained.geometries[template];
        let p = self.partition.as_mut().unwrap();
        if p.entry(rider).is_none() {
            p.register(rider, position, angle, geometry, immobile)
                .expect("re-registered rider");
        }
        if let Some(fp) = self.footprint(ri)
            && let Some(finder) = self.pathfinder.as_mut()
        {
            finder.classify_object_footprint(&fp, true, self.tick);
        }
        if enclosing {
            self.set_position(rider, container_position)
                .expect("container position");
        }
        // The rider takes the container's layer (a bridge deck).
        let layer = Self::object_layer(self.objects[ci].as_ref().unwrap());
        self.set_object_layer(ri, layer);
        let now = self.tick;
        let slots = self.templates[template].transport_slots;
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        state.extra_slots -= slots - 1;
        state.exit_not_busy = now + data.as_ref().map_or(0, |d| d.exit_delay);
        let o = self.objects[ri].as_mut().unwrap();
        o.held = false;
        o.contained_by = None;
        // TransportContain::onRemoving: a rider leaves at the ExitBone
        // (convertBonePosToWorldPos), such as a B-52's or cargo plane's bomb bay.
        if let Some(offset) = data.as_ref().and_then(|d| d.exit_bone_offset) {
            let transform = self.object_transform(container).unwrap_or_else(|| {
                let c = self.objects[ci].as_ref().unwrap();
                crate::matrix::Matrix::from_yaw(c.position, c.angle)
            });
            let v = transform.rotate_vector(offset);
            let t = transform.translation();
            let at = std::array::from_fn(|k| t[k] + v[k]);
            let _ = self.set_position(rider, at);
        }
        if data.as_ref().is_some_and(|d| d.orient_like_container) {
            let angle = self.objects[ci].as_ref().unwrap().angle;
            let _ = self.set_orientation(rider, angle);
        }
        if let Some(d) = data.as_ref().filter(|d| d.keep_velocity) {
            self.keep_container_velocity(container, rider, d.exit_pitch_rate);
        }
        if parachute {
            self.wake_falling_rider(rider, false);
            self.parachute_on_removing(container, rider);
        }
        self.rider_changed(ci, ri, false);
        self.let_riders_upgrade_weapon_set(ci);
        self.handle_shroud(rider);
        if data.as_ref().is_some_and(|d| d.garrison.is_some()) {
            self.garrison_on_removing(ci, ri);
        }
        if data.as_ref().is_some_and(|d| d.go_aggressive)
            && let Some(ai) = self.objects[ri].as_mut().unwrap().ai.as_mut()
        {
            ai.set_attitude(ai::AI_AGGRESSIVE);
        }
        if scatter {
            self.scatter_to_nearby_position(ci, ri);
        }
        if data.as_ref().is_some_and(|d| d.railed) {
            self.railed_contain_removed(container);
        }
        // doUnloadSound and OpenContain::onRemoving's SoundExit and SoundFallingFromPlane.
        if !parachute {
            self.notices.push(Notice::Removed { container, rider });
        }
    }
    /// TransportContain::onContaining/onRemoving. OpenContain subclasses such as
    /// garrisons, tunnels and hospitals never set LOADED.
    fn update_loaded_condition(&mut self, ci: usize) {
        if self
            .transport_data(ci)
            .is_some_and(|d| d.garrison.is_none() && d.tunnel.is_none() && d.heal.is_none())
        {
            let o = self.objects[ci].as_mut().unwrap();
            o.conditions.loaded = o.contain.as_ref().is_some_and(|s| !s.riders.is_empty());
        }
    }
    fn open_contain_door(&mut self, ci: usize, frames: u32) {
        let o = self.objects[ci].as_mut().unwrap();
        // A non-primary tunnel keeps no contain state (its TunnelTracker's riders live
        // on the primary tunnel).
        let Some(contain) = o.contain.as_mut() else {
            return;
        };
        contain.door_close_countdown = frames;
        if frames != 0 {
            o.conditions.contain_door_open = Some(true);
        }
    }
    /// `OpenContain::scatterToNearbyPosition` (two logic draws).
    fn scatter_to_nearby_position(&mut self, ci: usize, ri: usize) {
        let angle = self.random.logic.real(0.0, 2.0 * std::f32::consts::PI);
        let c = self.objects[ci].as_ref().unwrap();
        let container_position = c.position;
        let template = c.template;
        let min_radius = self.bounding_circle_radius(template).unwrap_or(0.0);
        let max_radius = min_radius + min_radius / 2.0;
        let distance = self.random.logic.real(min_radius, max_radius);
        let mut at = [
            distance * rgenerals_compat::numeric::cos(angle) + container_position[0],
            distance * rgenerals_compat::numeric::sin(angle) + container_position[1],
            0.0,
        ];
        let layer = Self::object_layer(self.objects[ci].as_ref().unwrap());
        at[2] = self
            .terrain
            .as_ref()
            .map_or(0.0, |t| t.layer_height(at[0], at[1], layer));
        let rider = self.objects[ri].as_ref().unwrap().actor.id;
        self.set_orientation(rider, angle)
            .expect("scatter orientation");
        if self.objects[ri].as_ref().unwrap().ai.is_some() {
            let container = self.objects[ci].as_ref().unwrap().actor.id;
            self.command(
                rider,
                CommandSource::Ai,
                |ai, view, rng, effects, _, ctx| {
                    ai.scatter_move(view, rider, rng, effects, ctx, container, at)
                },
            );
        } else {
            self.set_position(rider, at).expect("scatter position");
        }
    }
    /// `recalcApparentControllingPlayer`: the structure belongs to its first rider's
    /// player while occupied, else to its original owner.
    fn recalc_garrison_owner(&mut self, ci: usize) {
        let first = self.objects[ci]
            .as_ref()
            .unwrap()
            .contain
            .as_ref()
            .and_then(|s| s.riders.first().copied());
        let owner = first.and_then(|r| self.object(r)).map(|o| o.actor.player);
        // setTeam(controller's default team) while occupied, else m_originalTeam.
        let team = owner.and_then(|p| self.players.as_ref()?.player(p).map(|p| p.default_team));
        let c = self.objects[ci].as_mut().unwrap();
        let state = c.contain.get_or_insert_with(Default::default);
        if state.original_player.is_none() {
            state.original_player = Some(c.actor.player);
            state.original_team = c.team;
            state.original_instance = c.team_instance;
        }
        match owner {
            Some(player) => {
                c.actor.player = player;
                c.team = team;
                c.set_team_instance(
                    team.filter(|_| self.teams.is_some()).map(|t| t as u32),
                    &mut self.team_joins,
                );
            }
            None => {
                if let Some(original) = state.original_player {
                    c.actor.player = original;
                    c.team = state.original_team;
                    let instance = state.original_instance;
                    c.set_team_instance(instance, &mut self.team_joins);
                }
            }
        }
    }
    /// GarrisonContain::onRemoving.
    fn garrison_on_removing(&mut self, ci: usize, ri: usize) {
        let rider = self.objects[ri].as_ref().unwrap().actor.id;
        if self
            .transport_data(ci)
            .is_some_and(|d| d.garrison.as_ref().is_some_and(|g| g.enclosing))
        {
            self.remove_from_garrison_point(ci, rider);
        } else {
            // removeObjectFromStationPoint, then down to the ground (patch 1.01).
            if let Some(state) = self.objects[ci].as_mut().unwrap().contain.as_mut() {
                for station in &mut state.stations {
                    if station.1 == Some(rider) {
                        station.1 = None;
                    }
                }
            }
            let mut at = self.objects[ri].as_ref().unwrap().position;
            at[2] = self.ground_height(at[0], at[1]);
            let _ = self.set_position(rider, at);
        }
        let o = self.objects[ri].as_mut().unwrap();
        o.garrisoned = false;
        // No marker while the unit walks out of the building.
        o.occlusion_safe = self.tick + OCCLUSION_DELAY;
        let c = self.objects[ci].as_mut().unwrap();
        let state = c.contain.as_mut().unwrap();
        if state.riders.is_empty()
            && let Some(original) = state.original_player.take()
        {
            c.actor.player = original;
            c.team = state.original_team.take();
            let instance = state.original_instance.take();
            c.set_team_instance(instance, &mut self.team_joins);
        }
        self.recalc_garrison_owner(ci);
    }
    /// `removeObjectFromGarrisonPoint`: back to the structure's position.
    fn remove_from_garrison_point(&mut self, ci: usize, rider: u32) {
        let c = self.objects[ci].as_mut().unwrap();
        let position = c.position;
        let Some(state) = c.contain.as_mut() else {
            return;
        };
        let Some(i) = state
            .points
            .iter()
            .position(|p| p.is_some_and(|(o, _)| o == rider))
        else {
            return;
        };
        state.points[i] = None;
        // Destroy the point's gun barrel drawable.
        state.guns.retain(|g| g.point != i);
        if let Some(ri) = self.index(rider) {
            self.objects[ri].as_mut().unwrap().position = position;
            self.trigger_moved(ri);
        }
    }
    /// The world position of garrison point `i` for the structure's damage state.
    pub(super) fn garrison_point(&self, ci: usize, i: usize) -> Option<[f32; 3]> {
        let c = self.objects[ci].as_ref().unwrap();
        let data = self.transport_data(ci)?;
        let g = data.garrison.as_ref()?;
        let condition = garrison_condition(c, g);
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(c.actor.id))
            .map_or(c.angle, |e| e.angle);
        let (s, cs) = rgenerals_compat::numeric::sin_cos(angle);
        // Points beyond the model's FIREPOINT count stay at the structure's position.
        Some(g.points[condition].get(i).map_or(c.position, |p| {
            [
                c.position[0] + p[0] * cs - p[1] * s,
                c.position[1] + p[0] * s + p[1] * cs,
                c.position[2] + p[2],
            ]
        }))
    }
    /// `findClosestFreeGarrisonPointIndex`.
    pub(super) fn closest_free_point(&self, ci: usize, target: [f32; 3]) -> Option<usize> {
        let state = self.objects[ci].as_ref().unwrap().contain.as_ref()?;
        let mut best: Option<(usize, f32)> = None;
        for i in 0..MAX_GARRISON_POINTS {
            if state.points.get(i).copied().flatten().is_some() {
                continue;
            }
            let p = self.garrison_point(ci, i)?;
            let d = [target[0] - p[0], target[1] - p[1], target[2] - p[2]];
            let distance = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if best.is_none_or(|(_, b)| distance < b) {
                best = Some((i, distance));
            }
        }
        best.map(|(i, _)| i)
    }
    /// `putObjectAtGarrisonPoint`.
    fn put_at_garrison_point(&mut self, ci: usize, rider: u32, target: Option<u32>, i: usize) {
        let Some(at) = self.garrison_point(ci, i) else {
            return;
        };
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        if state.points.len() < MAX_GARRISON_POINTS {
            state.points.resize(MAX_GARRISON_POINTS, None);
        }
        state.points[i] = Some((rider, target));
        // The GarrisonGun drawable, for an enclosing garrison only.
        let enclosing = self
            .transport_data(ci)
            .and_then(|d| d.garrison.as_ref().map(|g| g.enclosing))
            .unwrap_or(false);
        if enclosing {
            let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
            state.guns.retain(|g| g.point != i);
            state.guns.push(GarrisonGun {
                point: i,
                position: at,
                angle: 0.0,
                flash_frame: 0,
            });
        }
        if let Some(ri) = self.index(rider) {
            self.objects[ri].as_mut().unwrap().position = at;
            self.trigger_moved(ri);
        }
    }
    /// `matchObjectsToGarrisonPoints` (enclosing): drop riders that stopped
    /// attacking or whose goal left their range, place attackers at the free point
    /// closest to their victim, then move them to closer free points as targets move.
    fn match_garrison_points(&mut self, ci: usize) {
        if self
            .transport_data(ci)
            .is_some_and(|d| d.garrison.as_ref().is_some_and(|g| !g.enclosing))
        {
            self.position_at_stations(ci);
            return;
        }
        let container = self.objects[ci].as_ref().unwrap().actor.id;
        let occupied: Vec<(usize, u32)> = self.objects[ci]
            .as_ref()
            .unwrap()
            .contain
            .as_ref()
            .map_or(vec![], |s| {
                s.points
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| p.map(|(o, _)| (i, o)))
                    .collect()
            });
        for (_, rider) in occupied {
            let victim = self.object(rider).and_then(|o| o.actor.target);
            let attacking = self
                .object(rider)
                .and_then(|o| o.ai.as_ref())
                .is_some_and(Ai::attacking);
            let in_range =
                victim.is_none_or(|v| self.query(rider, v).is_some_and(|q| q.within_range));
            if !attacking || !in_range {
                self.remove_from_garrison_point(ci, rider);
            }
        }
        for rider in self.riders(container) {
            let victim = self.object(rider).and_then(|o| o.actor.target);
            let placed = self.objects[ci]
                .as_ref()
                .unwrap()
                .contain
                .as_ref()
                .is_some_and(|s| s.points.iter().any(|p| p.is_some_and(|(o, _)| o == rider)));
            if placed {
                continue;
            }
            let Some(at) = victim
                .and_then(|id| self.object(id).map(|v| v.position))
                .or_else(|| self.object(rider)?.ai.as_ref()?.position_target())
            else {
                continue;
            };
            if let Some(i) = self.closest_free_point(ci, at) {
                self.put_at_garrison_point(ci, rider, victim, i);
            }
        }
        self.update_garrison_guns(ci);
        // trackTargets.
        for rider in self.riders(container) {
            let state = self.objects[ci].as_ref().unwrap().contain.as_ref().unwrap();
            let Some(ours) = state
                .points
                .iter()
                .position(|p| p.is_some_and(|(o, _)| o == rider))
            else {
                continue;
            };
            let victim = self.object(rider).and_then(|o| o.actor.target);
            let Some(target) = victim
                .and_then(|id| self.object(id).map(|v| v.position))
                .or_else(|| self.object(rider)?.ai.as_ref()?.position_target())
            else {
                continue;
            };
            let Some(new) = self.closest_free_point(ci, target) else {
                continue;
            };
            let current = self.object(rider).unwrap().position;
            let new_point = self.garrison_point(ci, new).unwrap();
            let d2 = |a: [f32; 3]| {
                let d = [target[0] - a[0], target[1] - a[1], target[2] - a[2]];
                d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
            };
            if d2(new_point) < d2(current) {
                self.remove_from_garrison_point(ci, rider);
                self.put_at_garrison_point(ci, rider, victim, new);
            }
            // Orient the effect at the rider's former point toward the target (none
            // after a move: that drawable was destroyed).
            let at = self.object(rider).unwrap().position;
            let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
            if let Some(gun) = state.guns.iter_mut().find(|g| g.point == ours) {
                gun.angle = rgenerals_compat::numeric::atan2(target[1] - at[1], target[0] - at[0]);
            }
        }
    }
    /// `GarrisonContain::updateEffects`: a rider that fired last frame from a point
    /// flashes its gun (not with a poison weapon); flashes end after
    /// MUZZLE_FLASH_LIFETIME frames.
    fn update_garrison_guns(&mut self, ci: usize) {
        let now = self.tick;
        let container = self.objects[ci].as_ref().unwrap().actor.id;
        for rider in self.riders(container) {
            let Some(o) = self.object(rider) else {
                continue;
            };
            if o.last_shot() != Some(now.wrapping_sub(1)) {
                continue;
            }
            let poison = o
                .weapons(&self.templates)
                .and_then(|d| d.slot(o.current_slot()))
                .is_none_or(|w| w.damage_type == crate::damage_types::DamageType::Poison);
            let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
            let Some(point) = state
                .points
                .iter()
                .position(|p| p.is_some_and(|(r, _)| r == rider))
            else {
                continue;
            };
            if let Some(gun) = state.guns.iter_mut().find(|g| g.point == point)
                && !poison
            {
                gun.flash_frame = now;
            }
        }
        let Some(state) = self.objects[ci].as_mut().unwrap().contain.as_mut() else {
            return;
        };
        for gun in &mut state.guns {
            if gun.flash_frame != 0 && now - gun.flash_frame > MUZZLE_FLASH_LIFETIME {
                gun.flash_frame = 0;
            }
        }
    }
    /// The GarrisonGun drawables of an enclosing garrison.
    pub fn garrison_guns(&self, id: u32) -> &[GarrisonGun] {
        self.object(id)
            .and_then(|o| o.contain.as_ref())
            .map_or(&[], |s| s.guns.as_slice())
    }
    /// `positionObjectsAtStationGarrisonPoints`: each rider stays at its station; one
    /// without a station takes the first vacancy and moves there on the next call.
    fn position_at_stations(&mut self, ci: usize) {
        let container = self.objects[ci].as_ref().unwrap().actor.id;
        let Some(loaded) = self.objects[ci]
            .as_ref()
            .unwrap()
            .contain
            .as_ref()
            .map(|s| s.stations_loaded)
        else {
            return;
        };
        if !loaded {
            // loadStationGarrisonPoints: the pristine bones in the world, unoccupied.
            let c = self.objects[ci].as_ref().unwrap();
            let angle = self
                .partition
                .as_ref()
                .and_then(|p| p.entry(container))
                .map_or(c.angle, |e| e.angle);
            let (s, cs) = rgenerals_compat::numeric::sin_cos(angle);
            let position = c.position;
            let stations = self
                .transport_data(ci)
                .and_then(|d| d.garrison.as_ref().map(|g| g.stations.clone()))
                .unwrap_or_default()
                .into_iter()
                .map(|p| {
                    let at = [
                        position[0] + p[0] * cs - p[1] * s,
                        position[1] + p[0] * s + p[1] * cs,
                        position[2] + p[2],
                    ];
                    (at, None)
                })
                .collect();
            let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
            state.stations = stations;
            state.stations_loaded = true;
        }
        for rider in self.riders(container) {
            let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
            if let Some((at, _)) = state.stations.iter().find(|s| s.1 == Some(rider)) {
                let at = *at;
                let _ = self.set_position(rider, at);
            } else if let Some(vacant) = state.stations.iter_mut().find(|s| s.1.is_none()) {
                // pickAStationForMe.
                vacant.1 = Some(rider);
            }
        }
    }
    /// GarrisonContain::exitObjectViaDoor (EVAC_BURST_FROM_CENTER, or to one side).
    fn garrison_exit(&mut self, ci: usize, ri: usize) {
        let container = self.objects[ci].as_ref().unwrap().actor.id;
        let rider = self.objects[ri].as_ref().unwrap().actor.id;
        self.remove_from_contain(container, rider, false);
        let c = self.objects[ci].as_ref().unwrap();
        let mut start = c.position;
        let angle = self
            .partition
            .as_ref()
            .unwrap()
            .entry(container)
            .map_or(c.angle, |e| e.angle);
        let major = self.retained.geometries[c.template].major;
        let surfaces = self
            .retained
            .move_specs
            .get(self.objects[ri].as_ref().unwrap().template)
            .and_then(Option::as_ref)
            .map(|m| m.surfaces);
        if let (Some(surfaces), Some(finder)) = (surfaces, self.pathfinder.as_ref()) {
            let valid = |p: [f32; 3]| finder.valid_movement_terrain(surfaces, p);
            if !valid(start) {
                start[0] -= major * rgenerals_compat::numeric::cos(angle);
                start[1] -= major * rgenerals_compat::numeric::sin(angle);
                if !valid(start) {
                    start[0] += 2.0 * major * rgenerals_compat::numeric::cos(angle);
                    start[1] += 2.0 * major * rgenerals_compat::numeric::sin(angle);
                    if !valid(start) {
                        start = c.position;
                    }
                }
            }
        }
        let c = self.objects[ci].as_ref().unwrap();
        let (position, evac) = (c.position, c.evac);
        let mut end;
        if evac == 1 || evac == 2 {
            // EVAC_TO_LEFT / EVAC_TO_RIGHT: out of a doorway pocket on that side,
            // walking ten half-widths away.
            let side = if evac == 1 { 1.0 } else { -1.0 };
            let (length, width) = (major, self.retained.geometries[c.template].minor);
            let rng = &mut self.random.logic;
            let door = [
                rng.real(-length / 4.0, length / 4.0),
                rng.real(width / 2.0, width * 2.0) * side,
            ];
            let walk = [rng.real(-length, length), width * 10.0 * side];
            let (cos, sin) = (
                rgenerals_compat::numeric::cos(angle),
                rgenerals_compat::numeric::sin(angle),
            );
            let place = |v: [f32; 2]| {
                [
                    position[0] + v[0] * cos - v[1] * sin,
                    position[1] + v[0] * sin + v[1] * cos,
                    position[2],
                ]
            };
            (start, end) = (place(door), place(walk));
            self.set_position(rider, start).expect("garrison exit");
        } else {
            start[2] = self.ground_height(start[0], start[1]);
            // A non-enclosed rider walks away from its station instead.
            if self.enclosing_container_for(container, rider) {
                self.set_position(rider, start).expect("garrison exit");
            }
            end = start;
        }
        self.set_orientation(rider, angle)
            .expect("garrison exit orientation");
        let mover = self.mover(ri);
        let now = self.tick;
        let mut finder = self.pathfinder.take().unwrap();
        if let Some(fp) = self.footprint(ri) {
            finder.classify_object_footprint(&fp, true, now);
        }
        if let Some(m) = &mover {
            finder.update_pos(m, start);
            finder.adjust_to_possible_destination(m, &UnitsView(self), start, &mut end);
        }
        self.pathfinder = Some(finder);
        if mover.is_some() {
            self.set_ignore_collision_time(rider, 30);
        }
        let path = vec![end];
        self.command(
            rider,
            CommandSource::Ai,
            |ai, view, rng, effects, _, ctx| {
                ai.follow_exit_path(view, rider, rng, effects, ctx, path, container, true, false)
            },
        );
        if let (Some(m), Some(finder)) = (mover, self.pathfinder.as_mut()) {
            let layer = finder.layer_for_destination(end);
            finder.update_goal(&m, end, layer);
        }
        self.recalc_garrison_owner(ci);
    }
    /// `ActiveBody::attemptHealing`.
    pub(super) fn heal_object(&mut self, index: usize, amount: f32, source: u32) {
        self.heal(index, amount, source);
    }
    /// `TransportContain::letRidersUpgradeWeaponSet`: with ArmedRidersUpgradeMyWeaponSet,
    /// WEAPONSET_PLAYER_UPGRADE holds while an infantry rider carries a damage weapon
    /// that is not a contact weapon (`isContactWeapon`: AttackRange * 1.05 under one
    /// pathfind cell).
    fn let_riders_upgrade_weapon_set(&mut self, ci: usize) {
        if !self
            .transport_data(ci)
            .is_some_and(|d| d.armed_riders_upgrade)
        {
            return;
        }
        let c = self.objects[ci].as_ref().unwrap();
        let riders = c.contain.as_ref().map_or(&[][..], |s| &s.riders[..]);
        let armed = riders.iter().filter_map(|&r| self.object(r)).any(|r| {
            self.templates[r.template].is_kind_of("INFANTRY")
                && r.weapons(&self.templates).is_some_and(|d| {
                    (0..3).filter_map(|slot| d.slot(slot)).any(|w| {
                        w.range.as_ref().is_some_and(|range| {
                            range.attack_range * 1.05 >= crate::pathfinding::CELL_SIZE
                        }) && w.damage > 0.0
                    })
                })
        });
        let flag = crate::weapon_set::WEAPONSET_PLAYER_UPGRADE;
        self.set_weapon_set_flag(ci, flag, armed);
    }
    /// `RiderChangeContain::onContaining` / `onRemoving`: the rider's weapon set and
    /// command set go to the bike; a rider leaving a live bike scuttles it.
    fn rider_changed(&mut self, ci: usize, ri: usize, entering: bool) {
        let Some(data) = self
            .transport_data(ci)
            .filter(|d| !d.rider_change.is_empty())
        else {
            return;
        };
        // isEquivalentTo, as RiderChangeContain matches its riders.
        let template = self.objects[ri].as_ref().unwrap().template;
        let Some((_, n, commands, locomotor_set)) = data
            .rider_change
            .iter()
            .find(|r| {
                self.template_index(&r.0)
                    .is_some_and(|t| self.equivalent(t, template))
            })
            .cloned()
        else {
            return;
        };
        let c = self.objects[ci].as_ref().unwrap();
        if !entering && Self::effectively_dead(c) {
            // The rider of a dead bike is deleted, not killed (the bike's OCLs show it).
            let rider = self.objects[ri].as_ref().unwrap().actor.id;
            self.queue_destroy(rider);
            return;
        }
        let flag = crate::weapon_set::WEAPONSET_RIDER1 + n - 1;
        if !entering {
            // TransportContain::onRemoving runs before the weapon set flag clears.
            self.transfer_snipe_timer(ri, ci, ri);
        }
        self.set_weapon_set_flag(ci, flag, entering);
        if entering {
            // TransportContain::onContaining, after the bike takes the rider's set.
            self.transfer_snipe_timer(ri, ri, ci);
            self.objects[ci].as_mut().unwrap().command_set_override = Some(commands);
            // chooseLocomotorSet: a Terrorist slows the bike to its SET_SLUGGISH.
            let _ = self.choose_set(ci, locomotor_set);
            // A stealthed bike is revealed for its StealthDelay as the rider mounts.
            if self.objects[ci].as_ref().unwrap().stealthed {
                self.mark_detected(ci);
            }
            // The bike takes the rider's veterancy; the rider's resets.
            let level = self.objects[ri].as_ref().unwrap().level;
            self.set_veterancy_level_with(ci, level, false, false);
            self.set_experience_and_level(ri, 0);
        } else {
            // The rider takes the bike's veterancy back; the bike's resets.
            let level = self.objects[ci].as_ref().unwrap().level;
            self.set_veterancy_level_with(ri, level, false, false);
            self.set_experience_and_level(ci, 0);
            // A rider replaced by a new one does not scuttle the bike.
            if self.rider_containing {
                return;
            }
            let c = self.objects[ci].as_mut().unwrap();
            c.unselectable = true;
            c.scuttle_at = Some(self.tick + data.scuttle_delay);
            // A stopped bike becomes IMMOBILE: it refuses every later move.
            if let Some(m) = c.ai.as_mut().and_then(|a| a.motion_mut())
                && !m.is_moving()
            {
                m.immobile = true;
            }
        }
    }
    /// TransportContain's Patch 1.01 fix: a hero salvager (Jarmen Kell) riding a cliff
    /// jumper (the Combat Bike) carries his secondary weapon's timer between them
    /// (`Weapon::transferNextShotStatsFrom`: the next shot frame and reload status),
    /// so mounting never resets the snipe's reload.
    fn transfer_snipe_timer(&mut self, ri: usize, from: usize, to: usize) {
        let bike_index = if from == ri { to } else { from };
        let (Some(rider), Some(bike)) =
            (self.objects[ri].as_ref(), self.objects[bike_index].as_ref())
        else {
            return;
        };
        if !self.templates[bike.template].is_kind_of("CLIFF_JUMPER")
            || !self.templates[rider.template].is_kind_of("HERO")
            || !self.templates[rider.template].is_kind_of("SALVAGER")
        {
            return;
        }
        let has = |i: usize| {
            let o = self.objects[i].as_ref().unwrap();
            o.weapons(&self.templates)
                .is_some_and(|d| d.weapon(1).is_some())
        };
        if !has(from) || !has(to) {
            return;
        }
        let slot = self.objects[from].as_ref().unwrap().slots[0];
        let target = &mut self.objects[to].as_mut().unwrap().slots[0];
        target.ready_at = slot.ready_at;
        target.reloading = slot.reloading;
    }
    /// RiderChangeContain::update: a scuttled bike dies (TOPPLED) after its delay.
    pub(super) fn update_scuttle(&mut self) {
        let now = self.tick;
        let due: Vec<u32> = self
            .objects()
            .filter(|o| o.scuttle_at.is_some_and(|at| at <= now) && !Self::effectively_dead(o))
            .map(|o| o.actor.id)
            .collect();
        for id in due {
            self.kill_object(id);
        }
    }
}

/// `findConditionIndex`: pristine, damaged, or really damaged/rubble garrison points.
fn garrison_condition(c: &Object, g: &GarrisonData) -> usize {
    let ratio = c.actor.health / c.max_health;
    if ratio > g.thresholds[0] {
        0
    } else if ratio > g.thresholds[1] {
        1
    } else {
        2
    }
}
