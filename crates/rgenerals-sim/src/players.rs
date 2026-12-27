//! Player and Team records as a skirmish start builds them (PlayerList::newGame,
//! Player::initFromDict, TeamFactory::initFromSides). The host derives them from the
//! map sides, the lobby slots and the skirmish script file; the world places every
//! object in a team; team behavior lives in `objects::teams`.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relationship {
    Neutral,
    Allies,
    Enemies,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Human,
    Computer,
}
fn playable() -> bool {
    true
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Player {
    /// The world's player ID (scenario slot number, or MAP_PLAYER_BASE + map side).
    pub id: u32,
    /// Player::m_playerName: the side's `playerName`, qualified for a skirmish AI
    /// (its skirmish side's name plus the start index).
    pub name: String,
    /// The side's `playerName` (Player::m_playerNameKey).
    pub key: String,
    /// Player::m_playerDisplayName: a named human lobby slot's `GameSlot::getName`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub faction: String,
    /// PlayerTemplate Side.
    pub side: String,
    /// PlayerTemplate BaseSide (USA, China, GLA).
    #[serde(default)]
    pub base_side: String,
    /// PlayerTemplate BeaconName.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beacon: Option<String>,
    /// PlayerTemplate PlayableSide.
    #[serde(default = "playable")]
    pub playable: bool,
    pub kind: Kind,
    /// A skirmish AI (setPlayerType(PLAYER_COMPUTER, true)).
    #[serde(default)]
    pub skirmish: bool,
    /// Player::getPlayerDifficulty (lobby Easy/Hard/Brutal = Easy/Normal/Hard).
    #[serde(default)]
    pub difficulty: crate::scripts::Difficulty,
    /// Lobby start position (0-based, `multiplayerStartIndex`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_index: Option<u32>,
    /// Index into `Registry::teams` of "team" + `name`.
    pub default_team: usize,
}
impl Player {
    /// `Player::isPlayerObserver`: PlayerTemplate FactionObserver (IsObserver).
    pub fn is_observer(&self) -> bool {
        self.faction == "FactionObserver"
    }
}
/// A TeamPrototype; singleton prototypes have their one team from the start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Team {
    pub name: String,
    /// Owning player ID.
    pub owner: u32,
    pub singleton: bool,
    /// TeamTemplateInfo m_initialTeamAttitude (`teamAggressiveness`, AI_NORMAL 0).
    #[serde(default)]
    pub attitude: i8,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    /// In PlayerList order: neutral first, then each named side.
    pub players: Vec<Player>,
    /// In TeamFactory::initFromSides order.
    pub teams: Vec<Team>,
    /// PlayerList::newGame's directed player relationship maps. An absent row
    /// retains the simple player-ID rules for synthetic worlds without lobby data.
    #[serde(default)]
    pub relationships: BTreeMap<u32, BTreeMap<u32, Relationship>>,
    /// PlayerList::newGame's local player when a lobby slot names it
    /// (`multiplayerIsLocal`); otherwise the first human player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<u32>,
    /// A Generals' Challenge game (`Campaign::m_isChallengeCampaign`): scripts read
    /// "ThePlayer" and "teamThePlayer" as the local player and its default team.
    #[serde(default)]
    pub challenge: bool,
    /// A single-player game (`GameLogic::isInSinglePlayerGame`): a campaign mission
    /// or a challenge, which apply the solo difficulty bonuses.
    #[serde(default)]
    pub single_player: bool,
    /// MultiplayerSettings MaxBeaconsPerPlayer.
    #[serde(default)]
    pub max_beacons: u32,
}
impl Registry {
    pub fn relationship(&self, from: u32, to: u32) -> Option<Relationship> {
        self.relationships
            .get(&from)
            .map(|row| row.get(&to).copied().unwrap_or(Relationship::Neutral))
    }
    pub fn player(&self, id: u32) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }
    pub fn team(&self, name: &str) -> Option<usize> {
        self.teams.iter().position(|t| t.name == name)
    }
    /// Every player's default team exists, is a singleton and is owned by it;
    /// every team owner is a player; names are unique.
    pub fn validate(&self) -> Result<(), String> {
        for (i, t) in self.teams.iter().enumerate() {
            if self.teams[..i].iter().any(|u| u.name == t.name) {
                return Err(format!("duplicate team {}", t.name));
            }
            if self.player(t.owner).is_none() {
                return Err(format!("team {} has no owner", t.name));
            }
        }
        for (i, p) in self.players.iter().enumerate() {
            if self.players[..i].iter().any(|q| q.id == p.id) {
                return Err(format!("duplicate player {}", p.id));
            }
            let t = self
                .teams
                .get(p.default_team)
                .ok_or_else(|| format!("player {} has no default team", p.name))?;
            // A map's duplicate side (a mod's shell map) shares the default team of the
            // first player of its name, which TeamFactory gave the team.
            let first = self.players[..i].iter().find(|q| q.name == p.name);
            let owner = first.map_or(p.id, |q| q.id);
            if t.owner != owner || !t.singleton || t.name != format!("team{}", p.name) {
                return Err(format!("invalid default team for player {}", p.name));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn registry() -> Registry {
        let player = |id, name: &str, default_team| Player {
            id,
            name: name.into(),
            key: name.into(),
            display_name: None,
            faction: String::new(),
            side: String::new(),
            base_side: String::new(),
            beacon: None,
            playable: true,
            kind: Kind::Computer,
            skirmish: false,
            difficulty: Default::default(),
            start_index: None,
            default_team,
        };
        let team = |name: &str, owner| Team {
            name: name.into(),
            owner,
            singleton: true,
            attitude: 0,
        };
        Registry {
            players: vec![player(1000, "", 0), player(1, "player0", 1)],
            teams: vec![team("team", 1000), team("teamplayer0", 1)],
            ..Default::default()
        }
    }
    #[test]
    fn validate_requires_owned_singleton_default_teams() {
        assert_eq!(registry().validate(), Ok(()));
        let mut r = registry();
        r.teams[1].owner = 1000;
        assert!(r.validate().is_err());
        let mut r = registry();
        r.teams[1].singleton = false;
        assert!(r.validate().is_err());
        let mut r = registry();
        r.teams[1].owner = 7;
        assert_eq!(r.validate(), Err("team teamplayer0 has no owner".into()));
        let mut r = registry();
        r.teams.push(r.teams[0].clone());
        assert_eq!(r.validate(), Err("duplicate team team".into()));
    }
}
