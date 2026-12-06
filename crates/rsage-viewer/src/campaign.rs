//! CampaignManager (CampaignManager.cpp): Campaign.ini's campaigns and missions, the
//! current mission and the hand-off to the next one.
use rsage_assets::data::{Catalog, Value};

/// One `Mission` of a campaign (names lowercased, as `newMission` stores them).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mission {
    pub name: String,
    /// The map path, lowercased with forward slashes.
    pub map: String,
    pub next: String,
}
/// One `Campaign`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Campaign {
    pub name: String,
    pub first: String,
    pub missions: Vec<Mission>,
}
impl Campaign {
    /// Campaign::getNextMission: the first mission without one, else the current
    /// mission's NextMission (none at the campaign's end).
    pub fn next_mission(&self, current: Option<&Mission>) -> Option<&Mission> {
        let name = match current {
            None => &self.first,
            Some(m) => &m.next,
        }
        .to_ascii_lowercase();
        if name.is_empty() {
            return None;
        }
        self.missions.iter().find(|m| m.name == name)
    }
}

/// TheCampaignManager: the campaigns, the current one and its mission.
#[derive(Debug, Clone, Default)]
pub struct Manager {
    pub campaigns: Vec<Campaign>,
    pub campaign: Option<usize>,
    pub mission: Option<usize>,
    pub difficulty: rsage_sim::scripts::Difficulty,
    /// `m_currentRankPoints`: the local player's skill points at the last score screen.
    pub rank_points: i32,
}
impl Manager {
    /// CampaignManager::init over Campaign.ini (INI_LOAD_OVERWRITE): a redefined
    /// campaign or mission replaces the earlier one.
    pub fn load(catalog: &Catalog) -> Self {
        let mut campaigns: Vec<Campaign> = vec![];
        for block in catalog.of_kind("Campaign") {
            let name = block.name().to_ascii_lowercase();
            campaigns.retain(|c| c.name != name);
            let mut campaign = Campaign {
                name,
                ..Default::default()
            };
            for e in &block.fields {
                match (e.token.as_str(), &e.value) {
                    ("FirstMission", Value::Str(s)) => campaign.first = s.to_ascii_lowercase(),
                    ("Mission", Value::Block { args, fields }) => {
                        let name = args
                            .first()
                            .cloned()
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                        campaign.missions.retain(|m| m.name != name);
                        let mut mission = Mission {
                            name,
                            ..Default::default()
                        };
                        for f in fields {
                            let Value::Str(s) = &f.value else { continue };
                            match f.token.as_str() {
                                "Map" => {
                                    mission.map = s.replace('\\', "/").to_ascii_lowercase();
                                }
                                "NextMission" => mission.next = s.to_ascii_lowercase(),
                                _ => {}
                            }
                        }
                        campaign.missions.push(mission);
                    }
                    _ => {}
                }
            }
            campaigns.push(campaign);
        }
        Self {
            campaigns,
            ..Default::default()
        }
    }
    /// CampaignManager::setCampaign: its first mission, or nothing for an unknown
    /// campaign (which also resets the difficulty).
    pub fn set_campaign(&mut self, name: &str) {
        let name = name.to_ascii_lowercase();
        self.campaign = self.campaigns.iter().position(|c| c.name == name);
        self.mission = None;
        match self.campaign {
            Some(c) => self.mission = self.mission_index(c, None),
            None => self.difficulty = Default::default(),
        }
    }
    fn mission_index(&self, campaign: usize, current: Option<usize>) -> Option<usize> {
        let c = &self.campaigns[campaign];
        let next = c.next_mission(current.map(|m| &c.missions[m]))?;
        c.missions.iter().position(|m| m == next)
    }
    pub fn current_campaign(&self) -> Option<&Campaign> {
        self.campaign.map(|c| &self.campaigns[c])
    }
    pub fn current_mission(&self) -> Option<&Mission> {
        let c = self.current_campaign()?;
        self.mission.map(|m| &c.missions[m])
    }
    /// getCurrentMap: empty without a mission.
    pub fn current_map(&self) -> &str {
        self.current_mission().map_or("", |m| m.map.as_str())
    }
    /// gotoNextMission.
    pub fn goto_next_mission(&mut self) {
        let (Some(c), Some(m)) = (self.campaign, self.mission) else {
            return;
        };
        self.mission = self.mission_index(c, Some(m));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived CampaignManager: names are lowercased, a redefined mission
    /// replaces the earlier one, and the missions chain through NextMission to an
    /// empty map at the end.
    #[test]
    fn campaigns_chain_missions_to_the_end() {
        let mut catalog = Catalog::empty();
        catalog
            .load_file(
                b"Campaign USA\n  FirstMission Mission01\n  Mission Mission01\n    Map Maps\\MD_USA01\\MD_USA01.map\n    NextMission Mission02\n  END\n  Mission Mission02\n    Map Maps\\Old\\Old.map\n  END\n  Mission MISSION02\n    Map Maps\\MD_USA02\\MD_USA02.map\n  END\nEND\n",
                "data/ini/campaign.ini",
            )
            .unwrap();
        let mut manager = Manager::load(&catalog);
        manager.set_campaign("usa");
        assert_eq!(manager.current_map(), "maps/md_usa01/md_usa01.map");
        manager.goto_next_mission();
        assert_eq!(manager.current_map(), "maps/md_usa02/md_usa02.map");
        manager.goto_next_mission();
        assert_eq!(manager.current_map(), "");
        manager.set_campaign("nope");
        assert!(manager.current_campaign().is_none());
    }
}
