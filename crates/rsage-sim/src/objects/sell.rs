//! Selling structures: `MSG_SELL` -> `AIGroup::groupSell` -> `BuildAssistant::sellObject`
//! and the per-frame `BuildAssistant::update` countdown. See docs/CONSTRUCTION.md.
use super::*;

/// BuildAssistant.cpp: FRAMES_TO_ALLOW_SCAFFOLD and TOTAL_FRAMES_TO_SELL_OBJECT.
const FRAMES_TO_ALLOW_SCAFFOLD: u32 = 45;
const TOTAL_FRAMES_TO_SELL_OBJECT: f32 = 90.0;

/// One `ObjectSellInfo`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct SellInfo {
    id: u32,
    frame: u32,
    /// The object's construction percent while it is being sold.
    percent: f32,
}

impl World {
    /// The structures being sold: (object, construction percent), newest first.
    pub fn selling(&self) -> Vec<(u32, f32)> {
        self.sell_list.iter().map(|s| (s.id, s.percent)).collect()
    }
    /// Object::getConstructionPercent: complete objects use -1, sold objects use
    /// BuildAssistant's current countdown even if they have no dozer site record.
    pub fn construction_percent(&self, id: u32) -> f32 {
        self.sell_list
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.percent)
            .or_else(|| {
                self.construction
                    .as_ref()?
                    .report
                    .sites
                    .get(&id)
                    .map(|s| s.percent)
            })
            .unwrap_or(-1.0)
    }
    /// `BuildAssistant::sellObject`.
    pub(super) fn sell_object(&mut self, id: u32) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_ref().unwrap();
        if !self.templates[o.template].is_kind_of("STRUCTURE")
            || self.sell_list.iter().any(|s| s.id == id)
        {
            return;
        }
        // Just below complete so the countdown can start.
        self.set_construction_percent(id, 99.9);
        self.sell_list.insert(
            0,
            SellInfo {
                id,
                frame: self.tick,
                percent: 99.9,
            },
        );
        self.objects[index].as_mut().unwrap().sold = true;
        // OBJECT_STATUS_UNSELECTABLE: deselect for every player.
        for selection in self.selections.values_mut() {
            selection.retain(|&object| object != id);
        }
        self.cancel_all_production(id);
        self.contain_on_selling(index);
        // "Tell it to stop attacking or anything else it is doing."
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
        let o = self.objects[index].as_ref().unwrap();
        if o.modules
            .iter()
            .any(|m| matches!(m, ModuleData::ParkingPlace { .. }))
        {
            self.kill_all_parked_units(id);
        }
        // Mines this structure produced are destroyed right away.
        let mines: Vec<u32> = self
            .objects()
            .filter(|m| m.producer == id && self.templates[m.template].is_kind_of("MINE"))
            .map(|m| m.actor.id)
            .collect();
        for mine in mines {
            self.queue_destroy(mine);
        }
    }
    fn set_construction_percent(&mut self, id: u32, percent: f32) {
        if let Some(site) = self
            .construction
            .as_mut()
            .and_then(|c| c.report.sites.get_mut(&id))
        {
            site.percent = percent;
        }
        if let Some(s) = self.sell_list.iter_mut().find(|s| s.id == id) {
            s.percent = percent;
        }
    }
    /// `BuildAssistant::update`: count the scaffold down, then refund and destroy.
    pub(super) fn update_sell(&mut self) {
        let now = self.tick;
        let entries: Vec<SellInfo> = self.sell_list.clone();
        for entry in entries {
            let Some(index) = self.index(entry.id) else {
                self.sell_list.retain(|s| s.id != entry.id);
                continue;
            };
            if now - entry.frame >= FRAMES_TO_ALLOW_SCAFFOLD {
                let percent = entry.percent - 100.0 / TOTAL_FRAMES_TO_SELL_OBJECT;
                self.set_construction_percent(entry.id, percent);
            }
            let percent = self
                .sell_list
                .iter()
                .find(|s| s.id == entry.id)
                .map_or(entry.percent, |s| s.percent);
            if percent <= -50.0 {
                let o = self.objects[index].as_ref().unwrap();
                let (player, template) = (o.actor.player, o.template);
                // A RefundValue overrides the SellPercentage of calcCostToBuild.
                let cost = self.build_cost(player, template) as f32;
                if let Some(c) = &mut self.construction {
                    let value = match c.specs[template].refund {
                        0 => (cost * c.rules.sell_percentage) as u32,
                        refund => refund,
                    };
                    if let Some(p) = c.report.players.get_mut(&player) {
                        p.money = p.money.wrapping_add(value);
                    }
                    if value > 0 {
                        self.academy_income(player);
                    }
                }
                self.cancel_all_production(entry.id);
                self.queue_destroy(entry.id);
                self.sell_list.retain(|s| s.id != entry.id);
            }
        }
    }
}
