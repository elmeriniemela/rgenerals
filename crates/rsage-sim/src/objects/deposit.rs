//! `AutoDepositUpdate`: a captured oil derrick pays its owner on a timer, plus a one-time
//! capture bonus. See docs/PRODUCTION.md.
use super::*;

/// AutoDepositUpdate's `m_depositOnFrame`, `m_awardInitialCaptureBonus` and
/// `m_initialized`.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Deposit {
    pub on_frame: u32,
    pub award: bool,
    pub initialized: bool,
}
impl Deposit {
    /// The constructor: the first deposit is one period after creation.
    pub(super) fn new(now: u32, frames: Option<u32>) -> Self {
        Self {
            on_frame: frames.map_or(0, |f| now + f),
            ..Self::default()
        }
    }
}

impl World {
    /// `Object::isNeutralControlled`: the map's neutral player (empty side name).
    pub(super) fn neutral_controlled(&self, player: u32) -> bool {
        self.players
            .as_ref()
            .map_or(player == MAP_PLAYER_BASE, |r| {
                r.player(player).is_none_or(|p| p.name.is_empty())
            })
    }
    /// `Money::deposit` with `ScoreKeeper::addMoneyEarned(earned)`.
    fn deposit_money(&mut self, player: u32, amount: i32, earned: i32) {
        if let Some(p) = self
            .construction
            .as_mut()
            .and_then(|c| c.report.players.get_mut(&player))
        {
            p.money = p.money.wrapping_add(amount as u32);
            p.earned = p.earned.wrapping_add(earned as u32);
        }
        if amount > 0 {
            self.academy_income(player);
        }
    }
    /// `Player::becomingTeamMember(obj, true)` for a non-neutral player:
    /// `AutoDepositUpdate::awardInitialCaptureBonus` restarts the deposit period and pays
    /// the bonus once, if the first period had already passed.
    pub(super) fn award_capture_bonus(&mut self, index: usize, player: u32) {
        let o = self.objects[index].as_ref().unwrap();
        let Some((frames, bonus)) = o.modules.iter().find_map(|m| match m {
            ModuleData::AutoDeposit {
                frames,
                capture_bonus,
                ..
            } => Some((*frames, *capture_bonus)),
            _ => None,
        }) else {
            return;
        };
        if self.neutral_controlled(player) {
            return;
        }
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        o.deposit.on_frame = now + frames;
        if !o.deposit.award || bonus <= 0 {
            return;
        }
        o.deposit.award = false;
        let (object, at) = (o.actor.id, o.position);
        self.deposit_money(player, bonus, bonus);
        self.notices.push(Notice::Cash {
            object,
            player,
            amount: bonus,
            position: [at[0], at[1], at[2] + 10.0],
            scatter: None,
            stealth: false,
            color: None,
            lose: false,
        });
    }
    /// `AutoDepositUpdate::update`: every period a complete, non-neutral object pays
    /// `DepositAmount` plus the first `UpgradedBoost` when the cached upgrade is
    /// complete (the score counts only the base amount). The first period arms the
    /// capture bonus.
    pub(super) fn update_auto_deposit(&mut self, index: usize, slot: usize) -> u32 {
        let ModuleData::AutoDeposit {
            frames,
            amount,
            actual_money,
            boost,
            ..
        } = &self.objects[index].as_ref().unwrap().modules[slot]
        else {
            unreachable!()
        };
        let (frames, amount, actual_money, boost) =
            (*frames, *amount, *actual_money, boost.clone());
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        if now < o.deposit.on_frame {
            return SLEEP_NONE;
        }
        if !o.deposit.initialized {
            o.deposit.award = true;
            o.deposit.initialized = true;
        }
        o.deposit.on_frame = now + frames;
        let (id, player) = (o.actor.id, o.actor.player);
        if self.neutral_controlled(player) || amount <= 0 || self.under_construction_site(id) {
            return SLEEP_NONE;
        }
        // getUpgradedSupplyBoost caches the first pair's template across objects.
        // Keep the cache per simulation so independent worlds remain isolated.
        if self.deposit_upgrade.is_none() {
            self.deposit_upgrade = boost.first().map(|(name, _)| name.clone());
        }
        let completed = self.player_upgrades.get(&player);
        let extra = self
            .deposit_upgrade
            .as_ref()
            .filter(|upgrade| completed.is_some_and(|s| s.completed.contains(*upgrade)))
            .and_then(|_| boost.first())
            .map_or(0, |(_, amount)| *amount);
        if actual_money {
            self.deposit_money(player, amount + extra, amount);
        }
        let o = self.objects[index].as_ref().unwrap();
        let at = o.position;
        let scatter = self.templates[o.template]
            .is_kind_of("STRUCTURE")
            .then_some(id);
        self.notices.push(Notice::Cash {
            object: id,
            player,
            amount: amount + extra,
            position: [at[0], at[1], at[2] + 10.0],
            scatter,
            stealth: true,
            color: None,
            lose: false,
        });
        SLEEP_NONE
    }
}
