//! CampaignManager (CampaignManager.cpp): Campaign.ini's campaigns and missions, the
//! current mission and the hand-off to the next one.
use rgenerals_assets::data::{Catalog, Value};
use serde::{Deserialize, Serialize};

/// CampaignManager::xfer (version 5) as a save keeps it: the campaign and mission
/// names, the rank points, the difficulty and, for a challenge, the chosen general's
/// PlayerTemplate (TheChallengeGameInfo's slot and `getCurrentPlayerTemplateNum`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub campaign: String,
    pub mission: String,
    pub rank_points: i32,
    pub difficulty: rgenerals_sim::scripts::Difficulty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge_template: Option<String>,
}

/// One `Mission` of a campaign (names lowercased, as `newMission` stores them).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mission {
    pub name: String,
    /// The map path, lowercased with forward slashes.
    pub map: String,
    pub next: String,
    /// `GeneralName`: a challenge mission's opponent, a persona's BioNameString.
    pub general: String,
    /// `IntroMovie` (`m_movieLabel`): the load screen's Video.ini label.
    pub movie: String,
}
/// One `Campaign`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Campaign {
    pub name: String,
    pub first: String,
    pub missions: Vec<Mission>,
    /// `IsChallengeCampaign`.
    pub challenge: bool,
    /// `CampaignNameLabel`: the mission save description's campaign name.
    pub label: String,
    /// `FinalVictoryMovie`: what the score screen plays once the last mission is won.
    pub final_movie: String,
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

/// One `GeneralPersonaN` of ChallengeMode.ini (ChallengeGenerals::parseGeneralPersona).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Persona {
    pub template: String,
    pub starts_enabled: bool,
    /// BioNameString, BioRankString, BioBranchString and BioStrategyString: the lines
    /// ChallengeMenu's repurposed bio windows type out.
    pub bio: [String; 4],
    pub portrait_small: String,
    /// BioPortraitLarge: MultiplayerLoadScreen's LocalGeneralPortrait.
    pub portrait_large: String,
    pub defeated_image: String,
    pub victorious_image: String,
    pub defeated: String,
    pub victorious: String,
    pub preview_sound: String,
    pub win_sound: String,
    pub loss_sound: String,
    /// TauntSound1-3 (`getRandomTauntSound`).
    pub taunts: [String; 3],
    pub campaign: String,
    /// PortraitMovieLeftName, PortraitMovieRightName and NameSound: ChallengeLoadScreen's
    /// portrait movies and announcer line.
    pub portrait_movies: [String; 2],
    pub name_sound: String,
}
/// `NUM_GENERALS`.
pub const GENERALS: usize = 12;
/// TheChallengeGenerals: ChallengeMode.ini's personas by position (INI_LOAD_OVERWRITE:
/// a later field wins).
pub fn personas(catalog: &Catalog) -> Vec<Persona> {
    let mut out = vec![Persona::default(); GENERALS];
    for block in catalog.of_kind("ChallengeGenerals") {
        for e in &block.fields {
            let Some(i) = e
                .token
                .strip_prefix("GeneralPersona")
                .and_then(|d| d.parse::<usize>().ok())
                .filter(|&i| i < GENERALS)
            else {
                continue;
            };
            let Value::Block { fields, .. } = &e.value else {
                continue;
            };
            let p = &mut out[i];
            for f in fields {
                if f.token == "StartsEnabled" {
                    p.starts_enabled = matches!(f.value, Value::Bool(true));
                    continue;
                }
                let Some(s) = f.value.str().map(str::to_owned) else {
                    continue;
                };
                match f.token.as_str() {
                    "PlayerTemplate" => p.template = s,
                    "BioNameString" => p.bio[0] = s,
                    "BioRankString" => p.bio[1] = s,
                    "BioBranchString" => p.bio[2] = s,
                    "BioStrategyString" => p.bio[3] = s,
                    "BioPortraitSmall" => p.portrait_small = s,
                    "BioPortraitLarge" => p.portrait_large = s,
                    "TauntSound1" => p.taunts[0] = s,
                    "TauntSound2" => p.taunts[1] = s,
                    "TauntSound3" => p.taunts[2] = s,
                    "DefeatedImage" => p.defeated_image = s,
                    "VictoriousImage" => p.victorious_image = s,
                    "DefeatedString" => p.defeated = s,
                    "VictoriousString" => p.victorious = s,
                    "PreviewSound" => p.preview_sound = s,
                    "WinSound" => p.win_sound = s,
                    "LossSound" => p.loss_sound = s,
                    "Campaign" => p.campaign = s,
                    "PortraitMovieLeftName" => p.portrait_movies[0] = s,
                    "PortraitMovieRightName" => p.portrait_movies[1] = s,
                    "NameSound" => p.name_sound = s,
                    _ => {}
                }
            }
        }
    }
    out
}

/// TheCampaignManager: the campaigns, the current one and its mission.
#[derive(Debug, Clone, Default)]
pub struct Manager {
    pub campaigns: Vec<Campaign>,
    pub campaign: Option<usize>,
    pub mission: Option<usize>,
    pub difficulty: rgenerals_sim::scripts::Difficulty,
    /// `m_currentRankPoints`: the local player's skill points at the last score screen.
    pub rank_points: i32,
}
impl Manager {
    /// CampaignManager::getRankPoints: every campaign and Generals' Challenge mission
    /// starts at rank 0 whatever `m_currentRankPoints` holds, since the maps were not
    /// designed with rank persistence in mind.
    pub fn start_rank_points(&self) -> i32 {
        0
    }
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
                    ("IsChallengeCampaign", Value::Bool(b)) => campaign.challenge = *b,
                    ("CampaignNameLabel", Value::Str(s)) => campaign.label = s.clone(),
                    ("FinalVictoryMovie", Value::Str(s)) => campaign.final_movie = s.clone(),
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
                                "GeneralName" => mission.general = s.clone(),
                                "IntroMovie" => mission.movie = s.clone(),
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
    /// The xfer of a save: None outside a campaign.
    pub fn state(&self, challenge_template: Option<String>) -> Option<State> {
        let c = self.current_campaign()?;
        Some(State {
            campaign: c.name.clone(),
            mission: self
                .current_mission()
                .map_or_else(String::new, |m| m.name.clone()),
            rank_points: self.rank_points,
            difficulty: self.difficulty,
            challenge_template: challenge_template.filter(|_| c.challenge),
        })
    }
    /// The xfer's load: setCampaignAndMission (setCampaign without a mission; an
    /// unknown campaign leaves the current one), the rank points and difficulty.
    pub fn restore(&mut self, state: &State) {
        self.rank_points = state.rank_points;
        self.difficulty = state.difficulty;
        if state.mission.is_empty() {
            self.set_campaign(&state.campaign);
            return;
        }
        let name = state.campaign.to_ascii_lowercase();
        if let Some(c) = self.campaigns.iter().position(|c| c.name == name) {
            let mission = state.mission.to_ascii_lowercase();
            self.campaign = Some(c);
            self.mission = self.campaigns[c]
                .missions
                .iter()
                .position(|m| m.name == mission);
        }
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

    /// Source-derived CampaignManager::xfer: a save's campaign, mission, rank points
    /// and difficulty come back through setCampaignAndMission.
    #[test]
    fn a_saved_campaign_state_restores_its_mission() {
        let mut catalog = Catalog::empty();
        catalog
            .load_file(
                b"Campaign USA\n  FirstMission M1\n  Mission M1\n    Map Maps\\A\\A.map\n    NextMission M2\n  END\n  Mission M2\n    Map Maps\\B\\B.map\n  END\nEND\n",
                "data/ini/campaign.ini",
            )
            .unwrap();
        let mut manager = Manager::load(&catalog);
        assert_eq!(manager.state(None), None);
        manager.set_campaign("usa");
        manager.goto_next_mission();
        manager.rank_points = 120;
        manager.difficulty = rgenerals_sim::scripts::Difficulty::Hard;
        let state = manager.state(Some("FactionAmerica".into())).unwrap();
        assert_eq!(state.mission, "m2");
        assert_eq!(state.challenge_template, None);
        let mut loaded = Manager::load(&catalog);
        loaded.restore(&state);
        assert_eq!(loaded.current_map(), "maps/b/b.map");
        assert_eq!(loaded.rank_points, 120);
        assert_eq!(loaded.state(None), Some(state));
    }
}
