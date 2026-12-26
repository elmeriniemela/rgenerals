//! `AcademyStats`: what each player did, as the skirmish score screen's War School
//! advice reads it. The client-side counts (drag selections, control groups and
//! double click guard orders) and the advice itself live in the game client. See
//! docs/OBJECTS.md#war-school-advice.
use super::*;

const LOGICFRAMES_PER_SECOND: u32 = 30;

/// The logic's AcademyStats of one player. Never-recorded original members (guard
/// use, recovered vehicles) are not kept, nor the mine counts, which only the dead
/// mine tip reads; their tips read them as zero.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AcademyStats {
    /// `!m_firstUpdate`: the first update recorded the objects owned then.
    pub started: bool,
    /// `m_unknownSide`: the side is not USA, China or GLA (no advice).
    pub unknown_side: bool,
    pub spent_cash_before_supply_center: bool,
    pub supply_centers_built: u32,
    pub researched_radar: bool,
    pub peons_built: u32,
    pub structures_captured: u32,
    pub generals_points_spent: u32,
    pub special_powers_used: u32,
    pub structures_garrisoned: u32,
    pub idle_building_units_max_frames: u32,
    pub last_unit_built_frame: u32,
    pub upgrades_purchased: u32,
    pub power_out_max_frames: u32,
    pub oldest_power_out_frame: u32,
    pub had_power_last_check: bool,
    pub gatherers_built: u32,
    pub heroes_built: u32,
    pub had_strategy_center: bool,
    pub chose_strategy: bool,
    pub secondary_income_built: u32,
    pub cleared_garrisoned_buildings: u32,
    pub built_barracks_within_five_minutes: bool,
    pub built_war_factory_within_ten_minutes: bool,
    pub built_tech_structure_within_fifteen_minutes: bool,
    pub last_income_frame: u32,
    pub max_frames_between_income: u32,
    pub disguisable_vehicles_built: u32,
    pub had_tunnel_network: bool,
    pub units_entered_tunnel_network: u32,
    pub salvage_collected: u32,
    pub vehicles_disguised: u32,
    pub firestorms_created: u32,
    /// The neutral player's (MAP_PLAYER_BASE) count of vehicles any player sniped.
    pub vehicles_sniped: u32,
}

/// `AcademyStats::init`'s fallback supply center cost: `findDozerCommandSet` writes
/// only its own copy of the command set pointer, so the template is never found.
const SUPPLY_CENTER_COST: u32 = 1000;

impl World {
    /// The player's AcademyStats.
    pub fn academy(&self, player: u32) -> Option<&AcademyStats> {
        self.academy.get(&player)
    }
    /// `AcademyStats::init` on first use.
    fn academy_mut(&mut self, player: u32) -> &mut AcademyStats {
        let unknown = self
            .players
            .as_ref()
            .and_then(|r| r.player(player))
            .is_none_or(|p| {
                !["USA", "China", "GLA"]
                    .iter()
                    .any(|s| p.base_side.eq_ignore_ascii_case(s))
            });
        self.academy.entry(player).or_insert_with(|| AcademyStats {
            unknown_side: unknown,
            ..AcademyStats::default()
        })
    }
    /// `AcademyStats::update`, from `Player::update` every frame (its next-update test
    /// is reversed, so it never waits): the first update records the objects owned
    /// then; running below the supply center cost before any is built; power outages.
    pub(super) fn update_academy(&mut self, player: u32) {
        let now = self.tick;
        if self.academy_mut(player).unknown_side {
            return;
        }
        if !self.academy_mut(player).started {
            let owned: Vec<u32> = self
                .objects()
                .filter(|o| o.actor.player == player)
                .map(|o| o.actor.id)
                .collect();
            for id in owned {
                self.academy_production(player, id);
            }
        }
        let report = self
            .construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .map(|p| (p.money, p.sufficient()));
        let a = self.academy_mut(player);
        if let Some((money, power)) = report {
            if a.supply_centers_built == 0
                && !a.spent_cash_before_supply_center
                && money < SUPPLY_CENTER_COST
            {
                a.spent_cash_before_supply_center = true;
            }
            if power != a.had_power_last_check {
                if power {
                    let frames = now.wrapping_sub(a.oldest_power_out_frame);
                    a.power_out_max_frames = a.power_out_max_frames.max(frames);
                } else {
                    a.oldest_power_out_frame = now;
                }
                a.had_power_last_check = power;
            }
        }
        a.started = true;
    }
    /// `AcademyStats::recordProduction`: a unit trained or a structure finished (and
    /// at the first update, everything owned).
    pub(super) fn academy_production(&mut self, player: u32, id: u32) {
        let Some(o) = self.object(id) else { return };
        let t = &self.templates[o.template];
        let kind = |k: &str| t.is_kind_of(k);
        let now = self.tick;
        let (supply, dozer, harvester, hero, strategy) = (
            kind("FS_SUPPLY_CENTER"),
            kind("DOZER"),
            kind("HARVESTER"),
            kind("HERO"),
            kind("FS_STRATEGY_CENTER"),
        );
        let military = (kind("INFANTRY") || kind("VEHICLE")) && !dozer && !harvester;
        let income = kind("MONEY_HACKER") || kind("FS_BLACK_MARKET") || kind("FS_SUPPLY_DROPZONE");
        let (barracks, factory, tech, disguiser) = (
            kind("FS_BARRACKS"),
            kind("FS_WARFACTORY"),
            kind("FS_ADVANCED_TECH"),
            kind("DISGUISER"),
        );
        let tunnel = Self::transport_data_of(o).is_some_and(|d| d.tunnel.is_some());
        let a = self.academy_mut(player);
        a.had_tunnel_network |= tunnel;
        a.supply_centers_built += u32::from(supply);
        a.peons_built += u32::from(dozer);
        if military {
            let idle = now.wrapping_sub(a.last_unit_built_frame);
            a.idle_building_units_max_frames = a.idle_building_units_max_frames.max(idle);
            a.last_unit_built_frame = now;
        }
        a.gatherers_built += u32::from(harvester);
        a.heroes_built += u32::from(hero);
        a.had_strategy_center |= strategy;
        a.secondary_income_built += u32::from(income);
        a.built_barracks_within_five_minutes |= barracks && now <= 300 * LOGICFRAMES_PER_SECOND;
        a.built_war_factory_within_ten_minutes |= factory && now <= 600 * LOGICFRAMES_PER_SECOND;
        a.built_tech_structure_within_fifteen_minutes |=
            tech && now <= 900 * LOGICFRAMES_PER_SECOND;
        a.disguisable_vehicles_built += u32::from(disguiser);
    }
    /// `ProductionUpdate`'s recordProduction for the producer's player.
    pub(super) fn academy_unit_produced(&mut self, producer: u32, id: u32) {
        if let Some(player) = self.object(producer).map(|o| o.actor.player) {
            self.academy_production(player, id);
        }
    }
    /// `AcademyStats::recordUpgrade`: an ACT_UPGRADE_RADAR upgrade; a researched (not
    /// granted) one counts as purchased.
    pub(super) fn academy_upgrade(&mut self, player: u32, upgrade: &str, granted: bool) {
        let radar = self
            .retained
            .upgrades
            .get(upgrade)
            .is_some_and(|u| u.academy_radar);
        let a = self.academy_mut(player);
        a.researched_radar |= radar;
        a.upgrades_purchased += u32::from(!granted);
    }
    /// `AcademyStats::recordSpecialPowerUsed`: an ACT_SUPERPOWER power.
    pub(super) fn academy_special_power(&mut self, player: u32, power: &str) {
        let superpower = self
            .retained
            .special_powers
            .get(power)
            .is_some_and(|p| p.academy_superpower);
        self.academy_mut(player).special_powers_used += u32::from(superpower);
    }
    /// `AcademyStats::recordIncome` (any deposit above zero). Its frame difference
    /// runs backwards (`m_lastIncomeFrame - now`), so any later income wraps it high.
    pub(super) fn academy_income(&mut self, player: u32) {
        let now = self.tick;
        let a = self.academy_mut(player);
        let delta = a.last_income_frame.wrapping_sub(now);
        a.max_frames_between_income = a.max_frames_between_income.max(delta);
        a.last_income_frame = now;
    }
    pub(super) fn academy_capture(&mut self, player: u32) {
        self.academy_mut(player).structures_captured += 1;
    }
    pub(super) fn academy_generals_points(&mut self, player: u32, points: i32) {
        let a = self.academy_mut(player);
        a.generals_points_spent = a.generals_points_spent.wrapping_add(points as u32);
    }
    pub(super) fn academy_garrisoned(&mut self, player: u32) {
        self.academy_mut(player).structures_garrisoned += 1;
    }
    pub(super) fn academy_cleared_garrison(&mut self, player: u32) {
        self.academy_mut(player).cleared_garrisoned_buildings += 1;
    }
    /// TunnelContain::onContaining, for the rider's player.
    pub(super) fn academy_entered_tunnel(&mut self, player: u32) {
        self.academy_mut(player).units_entered_tunnel_network += 1;
    }
    /// SalvageCrateCollide::executeCrateBehavior, whatever it granted.
    pub(super) fn academy_salvage(&mut self, player: u32) {
        self.academy_mut(player).salvage_collected += 1;
    }
    /// StealthUpdate::changeVisualDisguise to a disguise.
    pub(super) fn academy_disguised(&mut self, player: u32) {
        self.academy_mut(player).vehicles_disguised += 1;
    }
    /// FirestormDynamicGeometryInfoUpdate's first effects, for the firestorm's player.
    pub(super) fn academy_firestorm(&mut self, player: u32) {
        self.academy_mut(player).firestorms_created += 1;
    }
    /// ActiveBody's KILL_PILOT on a vehicle: recorded for the neutral player whoever
    /// sniped it.
    pub(super) fn academy_vehicle_sniped(&mut self) {
        self.academy_mut(MAP_PLAYER_BASE).vehicles_sniped += 1;
    }
    pub(super) fn academy_battle_plan(&mut self, player: u32) {
        self.academy_mut(player).chose_strategy = true;
    }
}
