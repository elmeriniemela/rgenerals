//! Selling structures: `MSG_SELL` -> `AIGroup::groupSell` -> `BuildAssistant::sellObject`
//! and the per-frame `BuildAssistant::update` countdown. See docs/CONSTRUCTION.md.
use super::*;

/// BuildAssistant.cpp: FRAMES_TO_ALLOW_SCAFFOLD and TOTAL_FRAMES_TO_SELL_OBJECT.
const FRAMES_TO_ALLOW_SCAFFOLD: u32 = 45;
const TOTAL_FRAMES_TO_SELL_OBJECT: f32 = 90.0;

/// One `ObjectSellInfo`.
#[derive(Debug, Clone)]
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
        self.tunnel_sold(index);
        // OBJECT_STATUS_UNSELECTABLE: deselect for every player.
        for selection in self.selections.values_mut() {
            selection.retain(|&object| object != id);
        }
        self.cancel_all_production(id);
        self.boundary(
            id,
            "sell: contain, parking places, mines and the scaffold model are not ported",
        );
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
                if let Some(c) = &mut self.construction {
                    let cost = c.specs[template].cost.max(0) as f32;
                    let value = (cost * c.rules.sell_percentage) as u32;
                    if let Some(p) = c.report.players.get_mut(&player) {
                        p.money = p.money.wrapping_add(value);
                    }
                }
                self.cancel_all_production(entry.id);
                self.queue_destroy(entry.id);
                self.sell_list.retain(|s| s.id != entry.id);
            }
        }
    }
}
