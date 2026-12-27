//! One source-backed typed template/module-data catalog for both hosts.
use crate::factory;
use rgenerals_assets::data::{Catalog, Entry, Things, Value};
use rgenerals_assets::{Error, Result, vfs::VirtualFileSystem};
use rgenerals_sim::objects::{DrawData, ThingTemplate};
use std::collections::BTreeMap;

/// One InGameUI `RadiusDecalTemplate` (SHADOW_ALPHA_DECAL radius cursor).
pub type RadiusCursor = rgenerals_sim::objects::RadiusDecalTemplate;
/// `RadiusDecalTemplate::parseRadiusDecalTemplate`'s fields.
pub fn radius_decal(fields: &[Entry]) -> RadiusCursor {
    let mut decal = RadiusCursor::default();
    for f in fields {
        match (f.token.as_str(), &f.value) {
            ("Texture", Value::Str(t)) => decal.texture = format!("{}.tga", t.to_ascii_lowercase()),
            ("OpacityMin", Value::Real(v)) => decal.opacity[0] = *v,
            ("OpacityMax", Value::Real(v)) => decal.opacity[1] = *v,
            ("OpacityThrobTime", Value::UInt(v)) => decal.throb = *v,
            ("Color", Value::Ints(c)) if c.len() >= 3 => {
                decal.color = (c[..3] != [0, 0, 0] || c.get(3).is_some_and(|a| *a != 0))
                    .then(|| [c[0] as u8, c[1] as u8, c[2] as u8])
            }
            ("OnlyVisibleToOwningPlayer", Value::Bool(v)) => decal.owner_only = *v,
            // Shadow::setOpacity and the decal shader test SHADOW_ALPHA_DECAL first.
            ("Style", Value::Flags(f)) => {
                decal.additive = f.iter().any(|s| s == "SHADOW_ADDITIVE_DECAL")
                    && !f.iter().any(|s| s == "SHADOW_ALPHA_DECAL")
            }
            _ => {}
        }
    }
    decal
}
/// The last `token` block's RadiusDecalTemplate (the default when absent).
pub fn radius_decal_field(fields: &[Entry], token: &str) -> RadiusCursor {
    match fields.iter().rfind(|e| e.token == token).map(|e| &e.value) {
        Some(Value::Block { fields, .. }) => radius_decal(fields),
        _ => RadiusCursor::default(),
    }
}

/// Stock definitions loaded once through the original INI tables, plus the
/// simulation templates built from them on demand by the object factory.
/// GlobalData's camera controls: MinCameraHeight and MaxCameraHeight, CameraAdjustSpeed,
/// EnforceMaxCameraHeight, KeyboardCameraRotateSpeed, Horizontal and
/// VerticalScrollSpeedFactor, KeyboardDefaultScrollSpeedFactor and ScrollAmountCutoff
/// (the scroll speed above which W3DView keeps the camera height), with GlobalData's
/// defaults.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraControl {
    pub heights: [f32; 2],
    pub adjust_speed: f32,
    pub enforce_max: bool,
    pub rotate_speed: f32,
    pub scroll_speed: [f32; 2],
    pub default_scroll: f32,
    pub scroll_cutoff: f32,
}
impl Default for CameraControl {
    fn default() -> Self {
        Self {
            heights: [100.0, 300.0],
            adjust_speed: 0.1,
            enforce_max: true,
            rotate_speed: 0.1,
            scroll_speed: [1.0, 1.0],
            default_scroll: 0.5,
            scroll_cutoff: 10.0,
        }
    }
}
/// Presentation data of the original control bar; never enters the simulation.
#[derive(Debug, Clone, Default)]
pub struct ControlBar {
    /// Template name -> its `CommandSet` name.
    pub set_names: BTreeMap<String, String>,
    /// Every `CommandSet` by its own name, for CommandSetUpgrade's overrides.
    pub named_sets: BTreeMap<String, Vec<(usize, String)>>,
    /// Per player template name: the Rank 1, 3 and 8 PURCHASE_SCIENCE sets.
    pub purchase_sets: BTreeMap<String, Vec<Vec<(usize, String)>>>,
    /// Per player template name: its special power shortcut bar.
    pub shortcut_bars: BTreeMap<String, ShortcutBar>,
    /// Button name -> translated label, with the `&` hotkey mark.
    pub labels: BTreeMap<String, String>,
    /// Button name -> translated `PurchasedLabel` and `ConflictingLabel`.
    pub purchased_labels: BTreeMap<String, String>,
    pub conflicting_labels: BTreeMap<String, String>,
    /// Upgrade name -> translated `DisplayName` (UPGRADE:UpgradeComplete's name).
    pub upgrade_names: BTreeMap<String, String>,
    /// SpecialPower name -> translated `GUI:<name>` (the superweapon countdown's name).
    pub power_names: BTreeMap<String, String>,
    /// SpecialPowers with `PublicTimer` (InGameUI's superweapon countdowns).
    pub public_timers: std::collections::BTreeSet<String>,
    /// Button name -> stock MappedImage name.
    pub button_images: BTreeMap<String, String>,
    /// Stock mapped image definitions, retained as presentation-only fields.
    pub images: BTreeMap<String, Vec<Entry>>,
    /// Stock MouseCursor definitions, used only by the graphical host.
    pub cursors: BTreeMap<String, Vec<Entry>>,
    /// Template name -> auxiliary scaffold draw's complete condition/transition states.
    pub scaffolds: BTreeMap<String, DrawData>,
    /// Plain auxiliary draw modules other than scaffolds.
    pub additional_draws: BTreeMap<String, Vec<DrawData>>,
    /// The `GarrisonGun` template's draw modules (gun barrel, muzzle flash), drawn
    /// at an enclosing garrison's occupied points.
    pub garrison_gun: Vec<DrawData>,
    /// Template name -> translated `DisplayName`.
    pub names: BTreeMap<String, String>,
    /// Template name -> `SelectPortrait`, `ButtonImage` and its `UpgradeCameo1..5` (slot, upgrade).
    pub portraits: BTreeMap<String, String>,
    pub template_images: BTreeMap<String, String>,
    pub upgrade_cameos: BTreeMap<String, Vec<(usize, String)>>,
    /// Upgrade name -> `ButtonImage` (production queue cameo).
    pub upgrade_images: BTreeMap<String, String>,
    /// Button name -> translated `DescriptLabel` and `ButtonBorderType`.
    pub descriptions: BTreeMap<String, String>,
    pub borders: BTreeMap<String, String>,
    /// Science name -> translated `DisplayName` and `Description`
    /// (`ScienceStore::getNameAndDescription`).
    pub sciences: BTreeMap<String, (String, String)>,
    /// Button name -> `RadiusCursorType` (a TheRadiusCursorNames entry).
    pub radius_cursor_types: BTreeMap<String, String>,
    /// TheRadiusCursorNames entry -> InGameUI's `*RadiusCursor` RadiusDecalTemplate.
    pub radius_cursors: BTreeMap<String, RadiusCursor>,
    /// Weapon name -> PrimaryDamageRadius, ScatterRadius plus ScatterTargetScalar, and
    /// ContinueAttackRange: the weapon-radius cursors' radii (`setRadiusCursor`).
    pub weapon_radii: BTreeMap<String, [f32; 3]>,
    /// Template name -> nonzero `PlacementViewAngle` (radians): the facing of a
    /// structure being placed until a drag turns it (`InGameUI::placeBuildAvailable`).
    pub placement_angles: BTreeMap<String, f32>,
    /// PlayerTemplate name -> `Side`.
    pub sides: BTreeMap<String, String>,
    /// PlayerTemplate name -> `EnabledImage` and `FlagWaterMark` (the observer
    /// command bar's player buttons and info window flag).
    pub enabled_images: BTreeMap<String, String>,
    pub flag_watermarks: BTreeMap<String, String>,
    /// Player template name -> translated `DisplayName` (the diplomacy window's side).
    pub faction_names: BTreeMap<String, String>,
    /// Side -> its `ControlBarScheme` with the largest `ScreenCreationRes`
    /// (`setControlBarSchemeByPlayerTemplate`).
    pub schemes: BTreeMap<String, Vec<Entry>>,
    /// The stock control bar, generals' promotion and build tooltip window layouts.
    pub windows: Vec<rgenerals_assets::wnd::Window>,
    /// HeaderTemplate name -> its font (`HeaderTemplateManager`).
    pub header_fonts: BTreeMap<String, rgenerals_assets::wnd::Font>,
    /// Language.ini's font descriptions (`DefaultWindowFont`, `TooltipFontName`,
    /// `DrawableCaptionFont`, `DrawGroupInfoFont`, ...).
    pub language_fonts: BTreeMap<String, rgenerals_assets::wnd::Font>,
    /// Language.ini `ResolutionFontAdjustment` (`GlobalLanguage::adjustFontSize`).
    pub font_adjustment: f32,
    /// Lowercased `generals.csf` label -> text (`TheGameText`).
    pub text: BTreeMap<String, String>,
    /// Template name -> `RadarPriority` index (`RadarPriorityNames`; absent is
    /// RADAR_PRIORITY_INVALID).
    pub radar_priorities: BTreeMap<String, i32>,
    /// `WaterTransparency` `RadarWaterColor` (0-255).
    pub radar_water: Option<[i32; 3]>,
    /// W3DRadar's color for each terrain bridge, in TerrainLogic order, and whether
    /// it is a road bridge (always working: its GenericBridge object is immortal).
    pub radar_bridges: Vec<([i32; 3], bool)>,
    /// GameData `CameraPitch` and `CameraYaw` (degrees) and `CameraHeight`, which
    /// `W3DView::init` turns into the camera offset (GlobalData defaults 0).
    pub camera: [f32; 3],
    /// Mouse.ini `DragTolerance` (pixels a side), `DragTolerance3D` (camera feet) and
    /// `DragToleranceMS`: what a press may move or last and still be a click.
    pub drag_tolerance: [f32; 3],
    /// Mouse.ini's tooltip settings.
    pub tooltip: MouseTooltip,
    /// TheMetaMap's records in lookup order (`MetaMap::getMetaMapRec` puts each new
    /// meta type first; a later definition of one updates it in place).
    pub meta_map: Vec<MetaMapRec>,
    /// DrawGroupInfo.ini (TheDrawGroupInfo).
    pub draw_group: DrawGroupInfo,
    /// GameData's camera height range, speeds and scroll factors.
    pub camera_control: CameraControl,
    /// GlobalData infantry directional light scales, morning through night.
    pub infantry_light: [f32; 4],
    /// W3DModelDraw modules opting out of dynamic object lighting.
    pub no_dynamic_lights: std::collections::BTreeSet<String>,
    /// `MultiplayerColor` name -> `RGBColor` (0-255), the skirmish house colors.
    pub multiplayer_colors: BTreeMap<String, [i32; 3]>,
    /// Each lobby player's house color (its slot's `MultiplayerColor`).
    pub house_colors: BTreeMap<u32, [i32; 3]>,
    /// Each player's night color (m_nightColor), which models wear on night maps.
    pub night_house_colors: BTreeMap<u32, [i32; 3]>,
    /// GameData `MoveHintName`, the move order's ground marker model.
    pub move_hint: Option<String>,
    /// GameData `DownwindAngle` (GlobalData default -0.785): the rally flag's facing.
    pub downwind_angle: f32,
    /// GameData `SelectionFlashSaturationFactor` (GlobalData default 0.5).
    pub selection_flash_saturation: f32,
    /// GameData `SelectionFlashHouseColor`: selection flashes the owner's color
    /// instead of white.
    pub selection_flash_house_color: bool,
    /// Button name -> `CursorName` and `InvalidCursorName`.
    pub button_cursors: BTreeMap<String, (String, String)>,
    /// Stock `Animation` (Anim2DTemplate) definitions, retained as presentation-only
    /// fields: the drawable icons' frames.
    pub anims: BTreeMap<String, Vec<Entry>>,
    /// Template name -> its CrateCollide ExecuteAnimation, ExecuteAnimationTime
    /// (seconds) and ExecuteAnimationZRise (per second).
    pub crate_animations: BTreeMap<String, (String, f32, f32)>,
    /// GameData LevelGainAnimationName, LevelGainAnimationTime (seconds) and
    /// LevelGainAnimationZRise.
    pub level_gain_animation: Option<(String, f32, f32)>,
    /// GameData GetHealedAnimationName, GetHealedAnimationTime (seconds) and
    /// GetHealedAnimationZRise.
    pub healed_animation: Option<(String, f32, f32)>,
    /// The textures of the logic's RadiusDecalTemplates: SpectreGunshipUpdate's
    /// AttackAreaDecal and TargetingReticleDecal, and DeliverPayload's DeliveryDecal.
    pub decal_textures: std::collections::BTreeSet<String>,
    /// GameData `AmmoPipWorldOffset` (X, Y, Z) and `AmmoPipScreenOffset` (X, Y).
    pub ammo_pip_offsets: ([f32; 3], [f32; 2]),
    /// GameData `ContainerPipWorldOffset` and `ContainerPipScreenOffset`.
    pub container_pip_offsets: ([f32; 3], [f32; 2]),
    /// InGameUI.ini's message, superweapon countdown and floating text fields.
    pub in_game_ui: InGameUi,
    /// `TheLanguageFilter` over `langdata.dat`.
    pub language_filter: rgenerals_assets::langdata::LanguageFilter,
    /// GameLOD.ini's StaticGameLOD blocks by level name.
    pub static_lods: BTreeMap<String, Vec<Entry>>,
}
/// The InGameUI fields the HUD's text uses, with the constructor's defaults. Colors are
/// RGBA, positions display pixels or fractions, times and speeds per logic frame.
#[derive(Debug, Clone)]
pub struct InGameUi {
    pub message_colors: [[u8; 4]; 2],
    pub message_position: [i32; 2],
    pub message_font: rgenerals_assets::wnd::Font,
    pub message_delay_ms: i32,
    pub superweapon_position: [f32; 2],
    pub superweapon_flash: f32,
    pub superweapon_flash_color: [u8; 4],
    pub superweapon_normal_font: rgenerals_assets::wnd::Font,
    pub superweapon_ready_font: rgenerals_assets::wnd::Font,
    pub floating_timeout: u32,
    pub floating_move_up: f32,
    pub floating_vanish: f32,
    pub caption_color: [u8; 4],
    /// DrawableCaptionColor: a beacon's caption text.
    pub drawable_caption_color: [u8; 4],
    /// MilitaryCaptionPosition, in 800x600 pixels.
    pub caption_position: [i32; 2],
    pub caption_title_font: rgenerals_assets::wnd::Font,
    pub caption_font: rgenerals_assets::wnd::Font,
    /// Language.ini MilitaryCaptionSpeed (frames a letter after the first) and
    /// MilitaryCaptionDelayMS (before the first letter of a line).
    pub caption_speed: i32,
    pub caption_delay_ms: i32,
    pub timer_position: [f32; 2],
    /// NamedTimerCountdownFlashDuration, in logic frames.
    pub timer_flash: f32,
    pub timer_flash_color: [u8; 4],
    pub timer_normal_font: rgenerals_assets::wnd::Font,
    pub timer_ready_font: rgenerals_assets::wnd::Font,
    pub timer_normal_color: [u8; 4],
    pub timer_ready_color: [u8; 4],
    pub popup_color: [u8; 4],
}
impl Default for InGameUi {
    fn default() -> Self {
        let arial = |bold| rgenerals_assets::wnd::Font {
            name: "Arial".into(),
            size: 10,
            bold,
        };
        Self {
            message_colors: [[255, 255, 255, 255], [180, 180, 180, 255]],
            message_position: [10, 10],
            message_font: arial(false),
            message_delay_ms: 5000,
            superweapon_position: [0.7, 0.7],
            superweapon_flash: 1.0,
            superweapon_flash_color: [0, 0, 0, 0],
            superweapon_normal_font: arial(false),
            superweapon_ready_font: arial(false),
            floating_timeout: 0,
            floating_move_up: 0.0,
            floating_vanish: 0.0,
            caption_color: [200, 200, 30, 255],
            drawable_caption_color: [255, 255, 255, 255],
            caption_position: [10, 380],
            caption_title_font: rgenerals_assets::wnd::Font {
                name: "Courier".into(),
                size: 12,
                bold: true,
            },
            caption_font: rgenerals_assets::wnd::Font {
                name: "Courier".into(),
                size: 12,
                bold: false,
            },
            caption_speed: 0,
            caption_delay_ms: 750,
            timer_position: [0.05, 0.7],
            timer_flash: 1.0,
            timer_flash_color: [0, 255, 255, 255],
            timer_normal_font: arial(false),
            timer_ready_font: arial(false),
            timer_normal_color: [255, 255, 0, 255],
            timer_ready_color: [255, 0, 255, 255],
            popup_color: [255; 4],
        }
    }
}
/// Window layouts the control bar loads (`ControlBar::init`, `GeneralsExpPoints`,
/// `ControlBarPopupDescription`), the options and quit menus and the diplomacy window.
/// In game the quit menu's confirmation boxes (`QuitMessageBoxYesNo`,
/// `MessageBoxYesNo`) and the end-of-game windows (`doVictory`, `doDefeat`,
/// `doLocalDefeat`) load too, as do the quit menu's save/load popup, a replay's
/// QuitNoSave.wnd and the scripts' InGamePopupMessage.wnd. A network game adds
/// InGameChat.wnd, DisconnectScreen.wnd and CRCMismatch.wnd. InGameUI::init's
/// `createReplayControl` loads ReplayControl.wnd.
const LAYOUTS: [&str; 19] = [
    "window/menus/quitmenu.wnd",
    "window/ingamechat.wnd",
    "window/menus/disconnectscreen.wnd",
    "window/menus/crcmismatch.wnd",
    "window/ingamepopupmessage.wnd",
    "window/menus/quitnosave.wnd",
    "window/menus/popupsaveload.wnd",
    "window/diplomacy.wnd",
    "window/controlbar.wnd",
    "window/generalsexppoints.wnd",
    "window/controlbarpopupdescription.wnd",
    "window/menus/optionsmenu.wnd",
    "window/menus/messagebox.wnd",
    "window/menus/quitmessagebox.wnd",
    "window/menus/victorious.wnd",
    "window/menus/defeat.wnd",
    "window/menus/localdefeat.wnd",
    "window/menus/observerquit.wnd",
    "window/replaycontrol.wnd",
];
/// The shell's layouts: Shell::showShellMap(FALSE)'s BlankWindow backdrop, the main
/// menu, the skirmish lobby and map list, the LAN lobby, game options and map list,
/// the score screen with its replay save popup, the load and replay menus, the
/// credits, the challenge menu, the load screens, the options menu and both message
/// boxes, with the LAN lobby's game info window and NetworkDirectConnect.
pub const SHELL_LAYOUTS: [&str; 23] = [
    "window/menus/blankwindow.wnd",
    "window/menus/mainmenu.wnd",
    "window/menus/skirmishgameoptionsmenu.wnd",
    "window/menus/skirmishmapselectmenu.wnd",
    "window/menus/lanlobbymenu.wnd",
    "window/menus/langameoptionsmenu.wnd",
    "window/menus/lanmapselectmenu.wnd",
    "window/menus/gameinfowindow.wnd",
    "window/menus/networkdirectconnect.wnd",
    "window/menus/scorescreen.wnd",
    "window/menus/popupreplay.wnd",
    "window/menus/saveload.wnd",
    "window/menus/replaymenu.wnd",
    "window/menus/creditsmenu.wnd",
    "window/menus/challengemenu.wnd",
    "window/menus/multiplayerloadscreen.wnd",
    "window/menus/maptransferscreen.wnd",
    "window/menus/singleplayerloadscreen.wnd",
    "window/menus/challengeloadscreen.wnd",
    "window/menus/shellgameloadscreen.wnd",
    "window/menus/optionsmenu.wnd",
    "window/menus/messagebox.wnd",
    "window/menus/quitmessagebox.wnd",
];
pub struct Store {
    pub(crate) catalog: Catalog,
    things: Things,
    globals: factory::Globals,
    templates: BTreeMap<String, ThingTemplate>,
    /// GameLogic `m_superweaponRestriction` (the lobby's superweapon limit, 0 or 1):
    /// the `MaxSimultaneousOfType` of `DeterminedBySuperweaponRestriction` templates.
    pub superweapon_restriction: u32,
}
/// Mouse.ini's tooltip fields (`Mouse::setCursorTooltip`, `Mouse::drawTooltip`).
#[derive(Debug, Clone)]
pub struct MouseTooltip {
    /// TooltipTextColor, TooltipHighlightColor, TooltipShadowColor,
    /// TooltipBackgroundColor and TooltipBorderColor.
    pub text: [u8; 4],
    pub highlight: [u8; 4],
    pub shadow: [u8; 4],
    pub background: [u8; 4],
    pub border: [u8; 4],
    /// TooltipDelayTime and TooltipFillTime, in milliseconds.
    pub delay: u32,
    pub fill: u32,
    /// TooltipWidth: the word wrap's share of the display width.
    pub width: f32,
    /// TooltipAnimateBackground: the box grows with the highlight.
    pub animate_background: bool,
    /// UseTooltipAltTextColor, UseTooltipAltBackColor and AdjustTooltipAltColor: a
    /// tooltip given a color (an object's) uses it, brightened for text and halved
    /// for the back when adjusted.
    pub alt_text: bool,
    pub alt_back: bool,
    pub adjust_alt: bool,
    /// TooltipFontName, TooltipFontSize and TooltipFontIsBold, which Language.ini's
    /// TooltipFontName replaces when it names one.
    pub font: rgenerals_assets::wnd::Font,
}
impl Default for MouseTooltip {
    /// The Mouse constructor.
    fn default() -> Self {
        MouseTooltip {
            text: [220, 220, 220, 255],
            highlight: [255, 255, 0, 255],
            shadow: [0, 0, 0, 255],
            background: [20, 20, 0, 127],
            border: [0, 0, 0, 255],
            delay: 50,
            fill: 50,
            width: 15.0,
            animate_background: true,
            alt_text: false,
            alt_back: false,
            adjust_alt: false,
            font: rgenerals_assets::wnd::Font {
                name: "Times New Roman".into(),
                size: 12,
                bold: false,
            },
        }
    }
}
impl MouseTooltip {
    fn load(catalog: &Catalog) -> MouseTooltip {
        let mut t = MouseTooltip::default();
        for e in catalog.of_kind("Mouse").flat_map(|b| &b.fields) {
            let color = match &e.value {
                Value::Ints(v) if v.len() == 4 => Some([v[0], v[1], v[2], v[3]].map(|c| c as u8)),
                _ => None,
            };
            let int = match &e.value {
                Value::Int(v) => Some(*v),
                _ => None,
            };
            let flag = match &e.value {
                Value::Bool(b) => Some(*b),
                _ => None,
            };
            let slot = match e.token.as_str() {
                "TooltipTextColor" => Some(&mut t.text),
                "TooltipHighlightColor" => Some(&mut t.highlight),
                "TooltipShadowColor" => Some(&mut t.shadow),
                "TooltipBackgroundColor" => Some(&mut t.background),
                "TooltipBorderColor" => Some(&mut t.border),
                _ => None,
            };
            if let (Some(slot), Some(color)) = (slot, color) {
                *slot = color;
            }
            match (e.token.as_str(), &e.value) {
                ("TooltipDelayTime", _) => t.delay = int.map_or(t.delay, |v| v.max(0) as u32),
                ("TooltipFillTime", _) => t.fill = int.map_or(t.fill, |v| v.max(1) as u32),
                ("TooltipWidth", Value::Real(v)) => t.width = *v,
                ("TooltipAnimateBackground", _) => t.animate_background = flag.unwrap_or(false),
                ("UseTooltipAltTextColor", _) => t.alt_text = flag.unwrap_or(false),
                ("UseTooltipAltBackColor", _) => t.alt_back = flag.unwrap_or(false),
                ("AdjustTooltipAltColor", _) => t.adjust_alt = flag.unwrap_or(false),
                ("TooltipFontName", Value::Str(name)) => t.font.name = name.clone(),
                ("TooltipFontSize", _) => t.font.size = int.map_or(t.font.size, |v| v as u32),
                ("TooltipFontIsBold", _) => t.font.bold = flag.unwrap_or(false),
                _ => {}
            }
        }
        t
    }
}
/// TheDrawGroupInfo: how `Drawable::drawUIText` draws a control group numeral.
#[derive(Debug, Clone)]
pub struct DrawGroupInfo {
    /// `UsePlayerColor`: the owner's color instead of `ColorForText`.
    pub use_player_color: bool,
    /// `ColorForText` and `ColorForTextDropShadow`.
    pub colors: [[u8; 4]; 2],
    /// `DropShadowOffsetX`/`Y` pixels.
    pub shadow_offset: [i32; 2],
    /// `DrawPositionX`/`Y`: `Pixel` offsets (true) or `Percent` of the health box
    /// width (false), from its top left corner.
    pub position: [(bool, f32); 2],
    /// `FontName`, `FontSize` and `FontIsBold`, which Language.ini's
    /// `DrawGroupInfoFont` replaces when it names one (`GameClient::init`).
    pub font: rgenerals_assets::wnd::Font,
}
impl Default for DrawGroupInfo {
    /// The DrawGroupInfo constructor.
    fn default() -> Self {
        DrawGroupInfo {
            use_player_color: true,
            colors: [[255, 255, 255, 255], [0, 0, 0, 255]],
            shadow_offset: [-1, -1],
            position: [(false, -0.05), (true, -10.0)],
            font: rgenerals_assets::wnd::Font {
                name: "Arial".into(),
                size: 10,
                bold: false,
            },
        }
    }
}
impl DrawGroupInfo {
    fn load(catalog: &Catalog) -> DrawGroupInfo {
        let mut info = DrawGroupInfo::default();
        for e in catalog.of_kind("DrawGroupInfo").flat_map(|b| &b.fields) {
            let int = match &e.value {
                Value::Int(v) => Some(*v),
                _ => None,
            };
            let color = match &e.value {
                Value::Ints(v) if v.len() == 4 => Some([v[0], v[1], v[2], v[3]].map(|c| c as u8)),
                _ => None,
            };
            match (e.token.as_str(), &e.value) {
                ("UsePlayerColor", Value::Bool(b)) => info.use_player_color = *b,
                ("ColorForText", _) => info.colors[0] = color.unwrap_or(info.colors[0]),
                ("ColorForTextDropShadow", _) => info.colors[1] = color.unwrap_or(info.colors[1]),
                ("FontName", Value::Str(name)) => info.font.name = name.clone(),
                ("FontSize", _) => info.font.size = int.map_or(info.font.size, |v| v as u32),
                ("FontIsBold", Value::Bool(b)) => info.font.bold = *b,
                ("DropShadowOffsetX", _) => info.shadow_offset[0] = int.unwrap_or(0),
                ("DropShadowOffsetY", _) => info.shadow_offset[1] = int.unwrap_or(0),
                ("DrawPositionXPixel", _) => info.position[0] = (true, int.unwrap_or(0) as f32),
                ("DrawPositionYPixel", _) => info.position[1] = (true, int.unwrap_or(0) as f32),
                ("DrawPositionXPercent", Value::Real(v)) => info.position[0] = (false, *v),
                ("DrawPositionYPercent", Value::Real(v)) => info.position[1] = (false, *v),
                _ => {}
            }
        }
        info
    }
}
/// A CommandMap.ini record: the meta event a key and modifier transition sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaMapRec {
    /// The meta type name (`SELECT_ALL`, `BEGIN_FORCEATTACK`, ...).
    pub meta: String,
    /// The `Key` name (`KEY_Q`); `KEY_NONE` matches a modifier-only change.
    pub key: String,
    /// `Transition = UP` (else DOWN; DOUBLEDOWN matches nothing, as in the original).
    pub up: bool,
    /// `Modifiers` as [`MOD_CTRL`] | [`MOD_ALT`] | [`MOD_SHIFT`].
    pub modifiers: u8,
    /// `UseableIn` GAME.
    pub game: bool,
    /// `UseableIn` SHELL.
    pub shell: bool,
}
pub const MOD_CTRL: u8 = 1;
pub const MOD_ALT: u8 = 2;
pub const MOD_SHIFT: u8 = 4;
impl MetaMapRec {
    /// `MetaMap::parseMetaMap` over every CommandMap block in load order.
    pub fn load(catalog: &Catalog) -> Vec<MetaMapRec> {
        let mut map: Vec<MetaMapRec> = Vec::new();
        for block in catalog.of_kind("CommandMap") {
            let meta = block.name().to_ascii_uppercase();
            let index = match map.iter().position(|m| m.meta == meta) {
                Some(i) => i,
                None => {
                    map.insert(
                        0,
                        MetaMapRec {
                            meta,
                            key: "KEY_NONE".into(),
                            up: false,
                            modifiers: 0,
                            game: false,
                            shell: false,
                        },
                    );
                    0
                }
            };
            let rec = &mut map[index];
            for e in &block.fields {
                let word = match &e.value {
                    Value::Tokens(t) => t.first().map(|t| t.to_ascii_uppercase()),
                    Value::Str(t) => Some(t.to_ascii_uppercase()),
                    _ => None,
                };
                match (e.token.as_str(), word) {
                    ("Key", Some(key)) => rec.key = key,
                    ("Transition", Some(t)) => rec.up = t == "UP",
                    ("Modifiers", Some(m)) => {
                        rec.modifiers = m.split('_').fold(0, |bits, part| {
                            bits | match part {
                                "CTRL" => MOD_CTRL,
                                "ALT" => MOD_ALT,
                                "SHIFT" => MOD_SHIFT,
                                _ => 0,
                            }
                        });
                    }
                    ("UseableIn", _) => {
                        let names: Vec<String> = match &e.value {
                            Value::Flags(f) | Value::Tokens(f) => {
                                f.iter().map(|f| f.to_ascii_uppercase()).collect()
                            }
                            _ => Vec::new(),
                        };
                        rec.game = names.iter().any(|n| n == "GAME");
                        rec.shell = names.iter().any(|n| n == "SHELL");
                    }
                    _ => {}
                }
            }
        }
        map
    }
}
/// `SpecialPowerShortcutWinName`, `SpecialPowerShortcutButtonCount` and the slots of
/// `SpecialPowerShortcutCommandSet` (`ControlBar::initSpecialPowershortcutBar`).
#[derive(Debug, Clone, Default)]
pub struct ShortcutBar {
    pub layout: String,
    pub count: usize,
    pub slots: Vec<(usize, String)>,
}
/// Exit-path (start, end) bone pairs and fire-point positions of a container model.
pub type ContainBones = (Vec<([f32; 3], [f32; 3])>, Vec<[f32; 3]>);
/// Garrison FIREPOINT positions per damage state and the STATION positions.
pub type GarrisonBones = ([Vec<[f32; 3]>; 3], Vec<[f32; 3]>);

impl Store {
    pub fn new(vfs: &VirtualFileSystem) -> Result<Self> {
        let catalog = Catalog::load(vfs)?;
        Self::from_catalog(catalog)
    }
    /// The retail definitions with `map`'s map.ini over them.
    pub fn for_map(vfs: &VirtualFileSystem, map: Option<&str>) -> Result<Self> {
        let mut catalog = Catalog::load(vfs)?;
        if let Some(map) = map {
            catalog.load_map_overrides(vfs, map)?;
        }
        Self::from_catalog(catalog)
    }
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
    pub fn from_catalog(catalog: Catalog) -> Result<Self> {
        let things = Things::build(&catalog)?;
        let globals = factory::Globals::new(&catalog);
        Ok(Self {
            catalog,
            things,
            globals,
            templates: Default::default(),
            superweapon_restriction: 0,
        })
    }
    /// GameData veterancy tables (`WeaponBonus`, `HealthBonus_*`).
    pub fn veterancy_rules(&self) -> Result<rgenerals_sim::veterancy::Rules> {
        factory::veterancy_rules(&self.catalog)
    }
    /// Every thing template name, in ThingFactory creation order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.things.templates.iter().map(|t| t.name.as_str())
    }
    /// startNewGame's per-template spawn classification (None: no ThingTemplate).
    pub fn spawn_class(&self, name: &str) -> Result<Option<SpawnClass>> {
        let Some(thing) = self.things.get(name) else {
            return Ok(None);
        };
        let fence = match thing.field("FenceWidth") {
            None => 0.0,
            Some(Value::Real(v)) => *v,
            _ => return Err(Error("unsupported FenceWidth".into())),
        };
        let bridge = matches!(thing.field("IsBridge"), Some(Value::Bool(true)));
        Ok(Some(SpawnClass {
            bridge,
            wall: thing.is_kind_of("WALK_ON_TOP_OF_WALL"),
            optimized_tree: thing.is_kind_of("OPTIMIZED_TREE"),
            prop: thing.is_kind_of("PROP"),
            fluff: thing.is_kind_of("CLEARED_BY_BUILD") && fence == 0.0,
            shrubbery: thing.is_kind_of("SHRUBBERY"),
        }))
    }
    /// The templates whose KindOf holds `kind` (`ThingTemplate::isKindOf`).
    pub fn names_of_kind(&self, kind: &str) -> std::collections::HashSet<String> {
        (self.things.templates.iter())
            .filter(|t| t.is_kind_of(kind))
            .map(|t| t.name.clone())
            .collect()
    }
    pub fn contains(&self, name: &str) -> bool {
        self.things.get(name).is_some()
    }
    pub fn partition_cell_size(&self) -> f32 {
        self.globals.partition_cell_size
    }
    pub fn supply_box_value(&self) -> u32 {
        self.globals.supply_box_value
    }
    pub fn body_rules(&self) -> rgenerals_sim::objects::body::BodyRules {
        rgenerals_sim::objects::body::BodyRules {
            damaged: self.globals.damage_thresholds[0],
            really_damaged: self.globals.damage_thresholds[1],
            movement_penalty: self.globals.movement_penalty,
        }
    }
    /// SupplyCenterDockUpdate / SupplyWarehouseDockUpdate / RepairDockUpdate module data with the
    /// drawable's pristine dock bones (DockStart/DockAction/DockEnd/DockWaiting01..).
    pub fn dock_spec(
        &self,
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
        template: &rgenerals_sim::objects::ThingTemplate,
    ) -> Result<Option<std::sync::Arc<rgenerals_sim::supply::DockSpec>>> {
        use rgenerals_sim::supply::{DockKind, DockSpec};
        let thing = self.thing(&template.name)?;
        let Some((module, kind)) =
            thing
                .behaviors
                .iter()
                .find_map(|m| match m.module.name.as_str() {
                    "SupplyCenterDockUpdate" => Some((m, DockKind::Center)),
                    "SupplyWarehouseDockUpdate" => Some((m, DockKind::Warehouse)),
                    "RepairDockUpdate" => Some((m, DockKind::Repair)),
                    "RailedTransportDockUpdate" => Some((m, DockKind::Railed)),
                    _ => None,
                })
        else {
            return Ok(None);
        };
        let fields = &module.module.fields;
        let last = |token: &str| {
            fields
                .iter()
                .rev()
                .find(|e| e.token == token)
                .map(|e| &e.value)
        };
        let int = |token, default| match last(token) {
            Some(Value::Int(v)) => *v,
            _ => default,
        };
        let boolean = |token, default| match last(token) {
            Some(Value::Bool(v)) => *v,
            _ => default,
        };
        let approach_positions = int("NumberApproachPositions", 0);
        let ignore_docking_bones = thing.is_kind_of("IGNORE_DOCKING_BONES");
        // Pile models (W3DSupplyDraw: ZBSmalPile, ...) carry no dock bones, which
        // the installed supply test checks.
        let bones = match &template.draw {
            Some(draw) => rgenerals_assets::w3d::pristine_bones(
                vfs,
                &format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase()),
            )?,
            None => vec![],
        };
        let bone = |name: &str| bones.iter().find(|(n, _)| n == name).map(|(_, p)| *p);
        let mut waiting = vec![];
        if approach_positions != -1 {
            // getPristineBonePositions("DockWaiting", 1, ...): consecutive numbered bones.
            for i in 1..=99 {
                match bone(&format!("dockwaiting{i:02}")) {
                    Some(p) if (waiting.len() as i32) < approach_positions.min(64) => {
                        waiting.push(p)
                    }
                    _ => break,
                }
            }
        }
        let g = self.geometry(&template.name)?;
        Ok(Some(std::sync::Arc::new(DockSpec {
            kind,
            approach_positions,
            passthrough: boolean("AllowsPassthrough", true),
            starting_boxes: int("StartingBoxes", 1),
            delete_when_empty: boolean("DeleteWhenEmpty", false),
            ignore_docking_bones,
            enter: bone("dockstart").unwrap_or([0.0; 3]),
            dock: bone("dockaction").unwrap_or([0.0; 3]),
            exit: bone("dockend").unwrap_or([0.0; 3]),
            waiting,
            major_radius: g.major,
            bounding_radius: if g.shape == rgenerals_sim::partition::Shape::Box {
                (g.major * g.major + g.minor * g.minor).sqrt()
            } else {
                g.major
            },
            // parseDurationReal; the default heals in one frame.
            full_heal_frames: crate::factory::real(fields, "TimeForFullHeal", 1.0),
            grant_stealth: match last("GrantTemporaryStealth") {
                Some(Value::UInt(v)) => *v,
                _ => 0,
            },
            pull_frames: match last("PullInsideDuration") {
                Some(Value::UInt(v)) => *v,
                _ => 0,
            },
            push_frames: match last("PushOutsideDuration") {
                Some(Value::UInt(v)) => *v,
                _ => 0,
            },
            tolerance: crate::factory::real(fields, "ToleranceDistance", 50.0),
        })))
    }
    /// SupplyTruckAIUpdateModuleData of a SupplyTruckAIUpdate or ChinookAIUpdate.
    pub fn truck_spec(&self, name: &str) -> Result<Option<rgenerals_sim::supply::TruckSpec>> {
        let thing = self.thing(name)?;
        let Some(m) = thing.behaviors.iter().find(|m| {
            matches!(
                m.module.name.as_str(),
                "SupplyTruckAIUpdate" | "ChinookAIUpdate" | "WorkerAIUpdate"
            )
        }) else {
            return Ok(None);
        };
        let last = |token: &str| {
            m.module
                .fields
                .iter()
                .rev()
                .find(|e| e.token == token)
                .map(|e| &e.value)
        };
        let frames = |token| match last(token) {
            Some(Value::UInt(v)) => *v,
            _ => 0,
        };
        Ok(Some(rgenerals_sim::supply::TruckSpec {
            max_boxes: match last("MaxBoxes") {
                Some(Value::Int(v)) => *v,
                _ => 0,
            },
            center_delay: frames("SupplyCenterActionDelay"),
            warehouse_delay: frames("SupplyWarehouseActionDelay"),
            scan_distance: last("SupplyWarehouseScanDistance")
                .and_then(Value::real)
                .unwrap_or(100.0),
            worker: m.module.name == "WorkerAIUpdate",
            boost: match last("UpgradedSupplyBoost") {
                Some(Value::Int(v)) => *v,
                _ => 0,
            },
            boost_upgrade: match m.module.name.as_str() {
                "ChinookAIUpdate" => Some(rgenerals_sim::supply::BoostUpgrade::AmericaSupplyLines),
                "WorkerAIUpdate" => Some(rgenerals_sim::supply::BoostUpgrade::GlaWorkerShoes),
                _ => None,
            },
        }))
    }
    /// ProductionUpdate + exit module data. Producers with more than one door animation
    /// or an exit module other than the supply-center/default exits have no spec.
    pub fn production_spec(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
    ) -> Result<Option<rgenerals_sim::production::Spec>> {
        use rgenerals_sim::production::{Doors, Exit};
        let thing = self.thing(name)?;
        let module = |class: &str| thing.behaviors.iter().find(|m| m.module.name == class);
        let spawn_rally = module("DefaultProductionExitUpdate").filter(|m| {
            m.module
                .fields
                .iter()
                .rev()
                .find(|e| e.token == "UseSpawnRallyPoint")
                .is_some_and(|e| matches!(e.value, Value::Bool(true)))
        });
        let spawn_point = module("SpawnPointProductionExitUpdate");
        let Some(update) = module("ProductionUpdate") else {
            // A SpawnPointProductionExitUpdate without production (the Toxin and
            // Demolition Stinger Sites): SpawnBehavior::createSpawn still exits by
            // getObjectExitInterface, holding each soldier at its bone.
            if let Some(m) = spawn_point
                && module("SpawnBehavior").is_some()
            {
                let prefix = match m
                    .module
                    .fields
                    .iter()
                    .rev()
                    .find(|e| e.token == "SpawnPointBoneName")
                {
                    Some(Entry {
                        value: Value::Str(s),
                        ..
                    }) => s.clone(),
                    _ => String::new(),
                };
                return Ok(Some(rgenerals_sim::production::Spec {
                    exit: Exit::SpawnPoint(self.numbered_bones(vfs, name, &prefix, 10)?),
                    doors: None,
                    max_queue: 1,
                    quantity: vec![],
                    complete_frames: 0,
                    create_point: [0.0; 3],
                    natural_rally: [0.0; 3],
                    upgrades: vec![],
                    grant_stealth: 0,
                    spawn_rally: false,
                    exit_only: true,
                }));
            }
            // UseSpawnRallyPoint without production (the Reinforcement Pad): only the
            // exit's create and natural rally points matter.
            let Some(exit) = spawn_rally else {
                return Ok(None);
            };
            let point =
                |token: &str| match exit.module.fields.iter().rev().find(|e| e.token == token) {
                    Some(e) => match &e.value {
                        Value::Reals(v) if v.len() == 3 => [v[0], v[1], v[2]],
                        _ => [0.0; 3],
                    },
                    None => [0.0; 3],
                };
            return Ok(Some(rgenerals_sim::production::Spec {
                exit: Exit::Default,
                doors: None,
                max_queue: 1,
                quantity: vec![],
                complete_frames: 0,
                create_point: point("UnitCreatePoint"),
                natural_rally: point("NaturalRallyPoint"),
                upgrades: vec![],
                grant_stealth: 0,
                spawn_rally: true,
                exit_only: true,
            }));
        };
        let last = |m: &rgenerals_assets::data::objects::ModuleInfo, token: &str| {
            m.module
                .fields
                .iter()
                .rev()
                .find(|e| e.token == token)
                .map(|e| e.value.clone())
        };
        // getObjectExitInterface: the first behavior with an exit interface wins, so a
        // ParkingPlaceBehavior listed before a production exit update is the exit.
        let parking_first = thing
            .behaviors
            .iter()
            .find(|m| {
                matches!(
                    m.module.name.as_str(),
                    "SupplyCenterProductionExitUpdate"
                        | "DefaultProductionExitUpdate"
                        | "QueueProductionExitUpdate"
                        | "SpawnPointProductionExitUpdate"
                        | "ParkingPlaceBehavior"
                        | "FlightDeckBehavior"
                )
            })
            .is_some_and(|m| {
                matches!(
                    m.module.name.as_str(),
                    "ParkingPlaceBehavior" | "FlightDeckBehavior"
                )
            });
        let exit_module = |class: &str| module(class).filter(|_| !parking_first);
        let spawn_point = spawn_point.filter(|_| !parking_first);
        let (exit_kind, exit) = match (
            exit_module("SupplyCenterProductionExitUpdate"),
            exit_module("DefaultProductionExitUpdate"),
            exit_module("QueueProductionExitUpdate"),
        ) {
            (Some(m), None, None) => (Exit::SupplyCenter, m),
            (None, Some(m), None) => (Exit::Default, m),
            (None, None, Some(m)) => {
                let uint = |token| match last(m, token) {
                    Some(Value::UInt(n)) => n,
                    _ => 0,
                };
                let queue = rgenerals_sim::production::QueueExit {
                    delay: uint("ExitDelay"),
                    initial_burst: uint("InitialBurst"),
                    airborne: matches!(last(m, "AllowAirborneCreation"), Some(Value::Bool(true))),
                };
                (Exit::Queue(queue), m)
            }
            (None, None, None) if spawn_point.is_some() => {
                let m = spawn_point.unwrap();
                let prefix = match last(m, "SpawnPointBoneName") {
                    Some(Value::Str(s)) => s,
                    _ => String::new(),
                };
                (
                    Exit::SpawnPoint(self.numbered_bones(vfs, name, &prefix, 10)?),
                    m,
                )
            }
            // ParkingPlaceBehavior as the exit (an airfield).
            (None, None, None) if module("ParkingPlaceBehavior").is_some() => {
                let Some(spec) = self.parking_spec(vfs, name)? else {
                    return Ok(None);
                };
                (Exit::Parking(Box::new(spec)), update)
            }
            // FlightDeckBehavior as the exit (an aircraft carrier).
            (None, None, None) if module("FlightDeckBehavior").is_some() => {
                let Some(spec) = self.flight_deck_spec(vfs, name)? else {
                    return Ok(None);
                };
                (Exit::Parking(Box::new(spec)), update)
            }
            // Only upgrades can be researched here.
            (None, None, None) => (Exit::None, update),
            _ => return Ok(None),
        };
        let supply_center = exit_kind == Exit::SupplyCenter;
        let point = |token| match last(exit, token) {
            Some(Value::Reals(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => [0.0; 3],
        };
        let frames = |token| match last(update, token) {
            Some(Value::UInt(n)) => n,
            _ => 0,
        };
        let doors = match last(update, "NumDoorAnimations") {
            Some(Value::Int(0)) | None => None,
            Some(Value::Int(n)) if (1..=4).contains(&n) => Some(Doors {
                count: n as u32,
                opening: frames("DoorOpeningTime"),
                wait_open: frames("DoorWaitOpenTime"),
                closing: frames("DoorCloseTime"),
            }),
            _ => return Ok(None),
        };
        let quantity = update
            .module
            .fields
            .iter()
            .filter(|e| e.token == "QuantityModifier")
            .map(|e| match &e.value {
                Value::Tokens(t) if t.len() == 2 => t[1]
                    .parse()
                    .map(|n| (t[0].clone(), n))
                    .map_err(|_| Error("invalid QuantityModifier".into())),
                _ => Err(Error("unsupported QuantityModifier value".into())),
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(rgenerals_sim::production::Spec {
            exit: exit_kind,
            doors,
            max_queue: match last(update, "MaxQueueEntries") {
                Some(Value::Int(n)) => n.max(0) as u32,
                _ => 9,
            },
            quantity,
            complete_frames: frames("ConstructionCompleteDuration"),
            create_point: point("UnitCreatePoint"),
            natural_rally: point("NaturalRallyPoint"),
            upgrades: self.offered_upgrades(thing),
            grant_stealth: match last(exit, "GrantTemporaryStealth") {
                Some(Value::UInt(n)) if supply_center => n,
                _ => 0,
            },
            spawn_rally: spawn_rally.is_some(),
            exit_only: false,
        }))
    }
    /// Upgrades the template's command set can research (`Object::canProduceUpgrade`).
    fn offered_upgrades(&self, thing: &rgenerals_assets::data::ThingTemplate) -> Vec<String> {
        let mut out = vec![];
        let name = |v: &Value| match v {
            Value::Str(s) => Some(s.clone()),
            Value::Tokens(t) => t.first().cloned(),
            _ => None,
        };
        // CommandSetUpgrades swap in further sets of this template.
        let mut sets: Vec<String> = thing
            .field("CommandSet")
            .and_then(name)
            .into_iter()
            .collect();
        for m in thing
            .behaviors
            .iter()
            .filter(|m| m.module.name == "CommandSetUpgrade")
        {
            sets.extend(
                m.module
                    .fields
                    .iter()
                    .filter(|f| f.token == "CommandSet" || f.token == "CommandSetAlt")
                    .filter_map(|f| name(&f.value)),
            );
        }
        for e in sets
            .iter()
            .flat_map(|set| self.catalog.definitions("CommandSet", set))
            .flat_map(|b| &b.fields)
        {
            let Some(button) = name(&e.value) else {
                continue;
            };
            let upgrade = self
                .catalog
                .definitions("CommandButton", &button)
                .iter()
                .flat_map(|b| &b.fields)
                .rev()
                .find(|f| f.token == "Upgrade")
                .and_then(|f| name(&f.value));
            if let Some(upgrade) = upgrade {
                out.push(upgrade);
            }
        }
        out
    }
    /// Every stock `Upgrade` definition (`UpgradeCenter`).
    pub fn upgrade_templates(&self) -> Vec<rgenerals_sim::upgrade::Template> {
        let mut names: Vec<String> = self
            .catalog
            .of_kind("Upgrade")
            .map(|b| b.name().to_owned())
            .collect();
        names.sort();
        names.dedup();
        names
            .iter()
            .map(|name| {
                let fields: Vec<&Entry> = self
                    .catalog
                    .definitions("Upgrade", name)
                    .iter()
                    .flat_map(|b| &b.fields)
                    .collect();
                let find = |token: &str| fields.iter().rev().find(|e| e.token == token);
                rgenerals_sim::upgrade::Template {
                    name: name.clone(),
                    seconds: find("BuildTime")
                        .and_then(|e| e.value.real())
                        .unwrap_or(0.0),
                    cost: match find("BuildCost").map(|e| &e.value) {
                        Some(Value::Int(v)) => *v,
                        _ => 0,
                    },
                    // UpgradeTypeNames: PLAYER (the default), OBJECT.
                    player: !matches!(find("Type").map(|e| &e.value), Some(Value::Index(1))),
                    // TheAcademyClassificationTypeNames: ACT_NONE, ACT_UPGRADE_RADAR,
                    // ACT_SUPERPOWER.
                    academy_radar: matches!(
                        find("AcademyClassify").map(|e| &e.value),
                        Some(Value::Index(1))
                    ),
                }
            })
            // UpgradeCenter::init: friend_makeVeterancyUpgrade's free object upgrades.
            .chain(
                ["VETERAN", "ELITE", "HEROIC"].map(|level| rgenerals_sim::upgrade::Template {
                    name: format!("Upgrade_Veterancy_{level}"),
                    seconds: 0.0,
                    cost: 0,
                    player: false,
                    academy_radar: false,
                }),
            )
            .collect()
    }
    /// ShroudClearingRange (VisionRange when unset or -1) and ShroudRevealToAllRange.
    pub fn shroud_ranges(&self, name: &str) -> Result<(f32, f32)> {
        let thing = self.thing(name)?;
        let real = |key: &str| thing.field(key).and_then(Value::real);
        let range = match real("ShroudClearingRange") {
            Some(r) if r != -1.0 => r,
            _ => real("VisionRange").unwrap_or(0.0),
        };
        Ok((range, real("ShroudRevealToAllRange").unwrap_or(-1.0)))
    }
    /// GameData UnlookPersistDuration in frames (engine default 30).
    /// MultiplayerSettings UseShroud (`m_isShroudInMultiplayer`, default TRUE).
    pub fn use_shroud(&self) -> bool {
        self.catalog
            .of_kind("MultiplayerSettings")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "UseShroud")
            .last()
            .is_none_or(|e| matches!(e.value, Value::Bool(true)))
    }
    /// GameData DefaultStartingCash.
    /// PlayerTemplate BeaconName, when it names a template.
    pub fn player_beacon(&self, name: &str) -> Option<String> {
        let beacon = self
            .player_field(name, "BeaconName")
            .ok()??
            .str()?
            .to_owned();
        self.contains(&beacon).then_some(beacon)
    }
    /// MultiplayerSettings MaxBeaconsPerPlayer.
    pub fn max_beacons(&self) -> u32 {
        self.catalog
            .of_kind("MultiplayerSettings")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "MaxBeaconsPerPlayer")
            .last()
            .and_then(|e| match &e.value {
                Value::Int(v) => u32::try_from(*v).ok(),
                Value::UInt(v) => Some(*v),
                _ => None,
            })
            .unwrap_or(0)
    }
    pub fn default_starting_cash(&self) -> u32 {
        self.catalog
            .of_kind("GameData")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "DefaultStartingCash")
            .last()
            .and_then(|e| match &e.value {
                Value::UInt(v) => Some(*v),
                Value::Int(v) => u32::try_from(*v).ok(),
                Value::Tokens(t) => t.first()?.parse().ok(),
                Value::Str(t) => t.parse().ok(),
                _ => None,
            })
            .unwrap_or(0)
    }
    pub fn unlook_persist(&self) -> u32 {
        self.catalog
            .of_kind("GameData")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "UnlookPersistDuration")
            .last()
            .and_then(|e| match e.value {
                Value::UInt(v) => Some(v),
                _ => None,
            })
            .unwrap_or(30)
    }
    /// GameData SpecialPowerViewObject.
    pub fn special_power_view_object(&self) -> Option<String> {
        self.catalog
            .of_kind("GameData")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "SpecialPowerViewObject")
            .last()
            .and_then(|e| match &e.value {
                Value::Str(s) if !s.is_empty() => Some(s.clone()),
                _ => None,
            })
    }
    /// Every stock `SpecialPower` definition (`SpecialPowerStore`).
    pub fn special_power_templates(&self) -> Vec<rgenerals_sim::special_power::Template> {
        let mut names: Vec<String> = self
            .catalog
            .of_kind("SpecialPower")
            .map(|b| b.name().to_owned())
            .collect();
        names.sort();
        names.dedup();
        names
            .iter()
            .map(|name| {
                let fields: Vec<&Entry> = self
                    .catalog
                    .definitions("SpecialPower", name)
                    .iter()
                    .flat_map(|b| &b.fields)
                    .collect();
                let find = |token: &str| fields.iter().rev().find(|e| e.token == token);
                rgenerals_sim::special_power::Template {
                    name: name.clone(),
                    reload: match find("ReloadTime").map(|e| &e.value) {
                        Some(Value::UInt(v)) => *v,
                        _ => 0,
                    },
                    shared: matches!(
                        find("SharedSyncedTimer").map(|e| &e.value),
                        Some(Value::Bool(true))
                    ),
                    radius: find("RadiusCursorRadius")
                        .and_then(|e| e.value.real())
                        .unwrap_or(0.0),
                    kind: match find("Enum").map(|e| &e.value) {
                        Some(Value::Index(i)) => rgenerals_assets::data::table::names(
                            "SpecialPowerMaskType::getBitNames()",
                        )
                        .and_then(|n| n.get(*i as usize))
                        .map_or_else(String::new, |s| (*s).to_owned()),
                        _ => String::new(),
                    },
                    view_range: find("ViewObjectRange")
                        .and_then(|e| e.value.real())
                        .unwrap_or(0.0),
                    view_duration: match find("ViewObjectDuration").map(|e| &e.value) {
                        Some(Value::UInt(v)) => *v,
                        _ => 0,
                    },
                    shortcut: matches!(
                        find("ShortcutPower").map(|e| &e.value),
                        Some(Value::Bool(true))
                    ),
                    academy_superpower: matches!(
                        find("AcademyClassify").map(|e| &e.value),
                        Some(Value::Index(2))
                    ),
                    science: find("RequiredScience").and_then(|e| match &e.value {
                        Value::Str(s) if !s.is_empty() && s != "None" => Some(s.clone()),
                        Value::Tokens(t) => t.first().filter(|s| *s != "None").cloned(),
                        _ => None,
                    }),
                }
            })
            .collect()
    }
    /// A template's special power modules (`MODULEINTERFACE_SPECIAL_POWER`) and whether
    /// it has a `SpecialPowerCreate` module.
    pub fn special_power_spec(&self, name: &str) -> Result<rgenerals_sim::special_power::Spec> {
        let thing = self.thing(name)?;
        let mut spec = rgenerals_sim::special_power::Spec::default();
        for m in &thing.behaviors {
            if m.module.name == "SpecialPowerCreate" {
                spec.create = true;
            }
            if m.interfaces & 0x100 == 0 {
                continue;
            }
            let fields = &m.module.fields;
            let power = fields
                .iter()
                .rev()
                .find(|e| e.token == "SpecialPowerTemplate")
                .and_then(|e| match &e.value {
                    Value::Str(s) => Some(s.clone()),
                    Value::Tokens(t) => t.first().cloned(),
                    _ => None,
                })
                .unwrap_or_default();
            spec.script_only.push(crate::factory::boolean(
                fields,
                "ScriptedSpecialPowerOnly",
                false,
            ));
            spec.kinds.push(match m.module.name.as_str() {
                "OCLSpecialPower" => {
                    let text = |e: &Entry| match &e.value {
                        Value::Str(s) => vec![s.clone()],
                        Value::Tokens(t) | Value::Strings(t) => t.clone(),
                        _ => vec![],
                    };
                    let ocl = fields
                        .iter()
                        .rev()
                        .find(|e| e.token == "OCL")
                        .and_then(|e| text(e).first().cloned())
                        .unwrap_or_default();
                    let upgrades = fields
                        .iter()
                        .filter(|e| e.token == "UpgradeOCL")
                        .filter_map(|e| {
                            let t = text(e);
                            Some((t.first()?.clone(), t.get(1)?.clone()))
                        })
                        .collect();
                    use rgenerals_sim::special_power::CreateLocation::*;
                    let location = match fields.iter().rev().find(|e| e.token == "CreateLocation") {
                        Some(Entry {
                            value: Value::Index(i),
                            ..
                        }) => match *i {
                            1 => EdgeNearTarget,
                            2 => AtLocation,
                            3 => UseOwnerObject,
                            4 => AboveLocation,
                            5 => EdgeFarthestFromTarget,
                            _ => EdgeNearSource,
                        },
                        _ => EdgeNearSource,
                    };
                    rgenerals_sim::special_power::Kind::Ocl {
                        ocl,
                        upgrades,
                        location,
                        adjust_to_passable: crate::factory::boolean(
                            fields,
                            "OCLAdjustPositionToPassable",
                            false,
                        ),
                        reference: crate::ocl::text_field(fields, "ReferenceObject"),
                    }
                }
                "CleanupAreaPower" => rgenerals_sim::special_power::Kind::CleanupArea {
                    move_range: crate::factory::real(fields, "MaxMoveDistanceFromLocation", 0.0),
                },
                "SpyVisionSpecialPower" => rgenerals_sim::special_power::Kind::SpyVision {
                    base: crate::factory::uint(fields, "BaseDuration", 0),
                    bonus: crate::factory::uint(fields, "BonusDurationPerCaptured", 0),
                    max: crate::factory::uint(fields, "MaxDuration", 0),
                },
                "SpecialAbility" => rgenerals_sim::special_power::Kind::SpecialAbility,
                "FireWeaponPower" => rgenerals_sim::special_power::Kind::FireWeapon {
                    max_shots: crate::factory::uint(fields, "MaxShotsToFire", 1) as i32,
                },
                "BaikonurLaunchPower" => rgenerals_sim::special_power::Kind::BaikonurLaunch {
                    detonation: crate::ocl::text_field(fields, "DetonationObject")
                        .unwrap_or_default(),
                },
                "CashBountyPower" => rgenerals_sim::special_power::Kind::CashBounty {
                    bounty: crate::factory::real(fields, "Bounty", 0.0),
                },
                "CashHackSpecialPower" => rgenerals_sim::special_power::Kind::CashHack {
                    amount: crate::factory::int(fields, "MoneyAmount", 0).max(0) as u32,
                    upgrades: fields
                        .iter()
                        .filter(|e| e.token == "UpgradeMoneyAmount")
                        .filter_map(|e| match &e.value {
                            Value::Tokens(t) if t.len() >= 2 => {
                                Some((t[0].clone(), t[1].parse::<i32>().ok()?.max(0) as u32))
                            }
                            _ => None,
                        })
                        .collect(),
                },
                name => rgenerals_sim::special_power::Kind::Unported {
                    name: name.to_owned(),
                },
            });
            spec.modules.push((
                power,
                crate::factory::boolean(fields, "StartsPaused", false),
            ));
        }
        Ok(spec)
    }
    /// Every stock `CommandButton` definition (`ControlBar::findCommandButton`).
    pub fn command_buttons(&self) -> Vec<rgenerals_sim::command::Button> {
        let mut names: Vec<String> = self
            .catalog
            .of_kind("CommandButton")
            .map(|b| b.name().to_owned())
            .collect();
        names.sort();
        names.dedup();
        names
            .iter()
            .map(|name| {
                let fields: Vec<&Entry> = self
                    .catalog
                    .definitions("CommandButton", name)
                    .iter()
                    .flat_map(|b| &b.fields)
                    .collect();
                let get = |token: &str| {
                    fields
                        .iter()
                        .rev()
                        .find(|e| e.token == token)
                        .and_then(|e| match &e.value {
                            Value::Str(s) => Some(s.clone()),
                            Value::Tokens(t) => t.first().cloned(),
                            _ => None,
                        })
                };
                rgenerals_sim::command::Button {
                    name: name.clone(),
                    command: get("Command").unwrap_or_default(),
                    upgrade: get("Upgrade"),
                    object: get("Object"),
                    special_power: get("SpecialPower"),
                    options: fields
                        .iter()
                        .rev()
                        .find_map(|e| match (e.token.as_str(), &e.value) {
                            ("Options", Value::Flags(flags)) => Some(flags.clone()),
                            _ => None,
                        })
                        .unwrap_or_default(),
                    sciences: fields
                        .iter()
                        .rev()
                        .find_map(|e| match (e.token.as_str(), &e.value) {
                            ("Science", Value::Tokens(v) | Value::Strings(v)) => Some(v.clone()),
                            ("Science", Value::Str(v)) => Some(vec![v.clone()]),
                            _ => None,
                        })
                        .unwrap_or_default(),
                    // INI::parseLookupList over TheWeaponSlotTypeNamesLookupList.
                    weapon_slot: match fields
                        .iter()
                        .rev()
                        .find(|e| e.token == "WeaponSlot")
                        .map(|e| &e.value)
                    {
                        Some(Value::Str(v)) => slot_index(v),
                        Some(Value::Tokens(v) | Value::Strings(v)) => {
                            v.first().map_or(0, |v| slot_index(v))
                        }
                        _ => 0,
                    },
                    max_shots: match fields.iter().rev().find(|e| e.token == "MaxShotsToFire") {
                        Some(Entry {
                            value: Value::Int(v),
                            ..
                        }) => *v,
                        _ => 0x7fff_ffff,
                    },
                }
            })
            .collect()
    }
    /// The templates reachable from `roots` through DOZER_CONSTRUCT and UNIT_BUILD
    /// buttons of their `CommandSet`s, roots excluded.
    pub fn tech_tree(&self, roots: &[String]) -> Vec<String> {
        let text = |v: &Value| match v {
            Value::Str(s) => Some(s.clone()),
            Value::Tokens(t) | Value::Strings(t) => t.first().cloned(),
            _ => None,
        };
        let mut seen: std::collections::BTreeSet<String> = roots.iter().cloned().collect();
        let mut todo = roots.to_vec();
        let mut tree = vec![];
        while let Some(name) = todo.pop() {
            let Ok(thing) = self.thing(&name) else {
                continue;
            };
            let Some(set) = thing.field("CommandSet").and_then(text) else {
                continue;
            };
            for e in self
                .catalog
                .definitions("CommandSet", &set)
                .iter()
                .flat_map(|b| &b.fields)
            {
                let Some(button) = text(&e.value) else {
                    continue;
                };
                let fields: Vec<&Entry> = self
                    .catalog
                    .definitions("CommandButton", &button)
                    .iter()
                    .flat_map(|b| &b.fields)
                    .collect();
                let get = |key: &str| {
                    fields
                        .iter()
                        .rev()
                        .find(|e| e.token == key)
                        .and_then(|e| text(&e.value))
                };
                if let (Some("DOZER_CONSTRUCT" | "UNIT_BUILD"), Some(object)) =
                    (get("Command").as_deref(), get("Object"))
                    && self.contains(&object)
                    && seen.insert(object.clone())
                {
                    todo.push(object.clone());
                    tree.push(object);
                }
            }
        }
        tree
    }
    /// Every stock weapon that can fire by name (the ProjectileObject ones launch shells
    /// and stay with their launchers).
    pub fn temp_weapons(&self) -> BTreeMap<String, rgenerals_sim::objects::payload::TempWeapon> {
        let mut names: Vec<String> = self
            .catalog
            .of_kind("Weapon")
            .map(|b| b.name().to_owned())
            .collect();
        names.sort();
        names.dedup();
        names
            .into_iter()
            .filter_map(|name| {
                let weapon = crate::definitions::temp_weapon(&self.catalog, &name)?;
                Some((name, weapon))
            })
            .collect()
    }
    /// Fill a DeliverPayload nugget's values that belong to its transport's template.
    /// VisibleDropBoneBaseName becomes the transport's pristine `<name>NN` bones.
    pub fn prepare_deliveries(&self, vfs: &VirtualFileSystem, list: &mut rgenerals_sim::ocl::Ocl) {
        for nugget in &mut list.nuggets {
            let rgenerals_sim::ocl::Nugget::DeliverPayload(d) = nugget else {
                continue;
            };
            if let Some(base) = d.drop_bone.clone() {
                d.drop_bones = (1..=d.visible_bones.max(0))
                    .map(|n| {
                        self.pristine_bone(
                            vfs,
                            &d.transport,
                            &format!("{base}{n:02}").to_ascii_lowercase(),
                        )
                        .ok()
                        .flatten()
                    })
                    .collect();
            }
            if let Ok(Some(spec)) = self.move_spec(&d.transport) {
                d.speed = spec.locomotor.speed;
                d.turn_rate = spec.locomotor.turn_rate;
                d.preferred_height = spec
                    .locomotor
                    .air
                    .as_ref()
                    .map_or(0.0, |a| a.preferred_height);
                if d.speed > 0.0 && d.turn_rate > 0.0 {
                    d.turn_time = d.speed / d.turn_rate / d.speed;
                }
            }
            if let Ok(thing) = self.thing(&d.transport)
                && let Some(ai) = thing
                    .behaviors
                    .iter()
                    .find(|m| m.module.name == "DeliverPayloadAIUpdate")
            {
                d.door_delay = crate::factory::uint(&ai.module.fields, "DoorDelay", 0);
            }
        }
    }
    /// The stock science and rank stores.
    pub fn science_rules(&self) -> rgenerals_sim::science::Rules {
        let words = |v: &Value| match v {
            Value::Str(s) => s.split_whitespace().map(str::to_owned).collect(),
            Value::Tokens(t) | Value::Strings(t) => t.clone(),
            _ => vec![],
        };
        let int = |fields: &[Entry], token: &str| {
            fields
                .iter()
                .rev()
                .find(|e| e.token == token)
                .map_or(0, |e| match e.value {
                    Value::Int(v) => v,
                    Value::UInt(v) => v as i32,
                    _ => 0,
                })
        };
        let mut rules = rgenerals_sim::science::Rules::default();
        for block in self.catalog.of_kind("Science") {
            let prerequisites: Vec<String> = block
                .fields
                .iter()
                .rev()
                .find(|e| e.token == "PrerequisiteSciences")
                .map_or(vec![], |e| words(&e.value))
                .into_iter()
                .filter(|s: &String| !s.eq_ignore_ascii_case("None"))
                .collect();
            let name = block.name().to_owned();
            let roots = rgenerals_sim::science::root_sciences(&rules, &name, &prerequisites);
            rules.sciences.insert(
                name,
                rgenerals_sim::science::Science {
                    prerequisites,
                    cost: int(&block.fields, "SciencePurchasePointCost"),
                    roots,
                    grantable: crate::factory::boolean(&block.fields, "IsGrantable", true),
                },
            );
        }
        let mut ranks: BTreeMap<i32, rgenerals_sim::science::Rank> = BTreeMap::new();
        for block in self.catalog.of_kind("Rank") {
            let sciences = block
                .fields
                .iter()
                .rev()
                .find(|e| e.token == "SciencesGranted")
                .map_or(vec![], |e| words(&e.value));
            if let Ok(level) = block.name().parse() {
                ranks.insert(
                    level,
                    rgenerals_sim::science::Rank {
                        needed: int(&block.fields, "SkillPointsNeeded"),
                        sciences,
                        points: int(&block.fields, "SciencePurchasePointsGranted"),
                    },
                );
            }
        }
        rules.ranks = ranks.into_values().collect();
        rules
    }
    /// The PlayerTemplate's IntrinsicSciences and IntrinsicSciencePurchasePoints.
    pub fn player_sciences(&self, name: &str) -> (Vec<String>, i32) {
        let field = |token: &str| self.player_field(name, token).ok().flatten();
        let sciences = match field("IntrinsicSciences") {
            Some(Value::Str(s)) => s.split_whitespace().map(str::to_owned).collect(),
            Some(Value::Tokens(t) | Value::Strings(t)) => t.clone(),
            _ => vec![],
        };
        let points = match field("IntrinsicSciencePurchasePoints") {
            Some(Value::Int(v)) => *v,
            Some(Value::UInt(v)) => *v as i32,
            _ => 0,
        };
        (sciences, points)
    }
    /// The PlayerTemplate's PurchaseScienceCommandSetRank1/3/8 buttons, per set.
    pub fn purchase_sets(&self, player_template: &str) -> Vec<Vec<(usize, String)>> {
        let text = |v: &Value| match v {
            Value::Str(s) => Some(s.clone()),
            Value::Tokens(t) | Value::Strings(t) => t.first().cloned(),
            _ => None,
        };
        ["1", "3", "8"]
            .iter()
            .map(|rank| {
                let token = format!("PurchaseScienceCommandSetRank{rank}");
                let mut slots: BTreeMap<usize, String> = BTreeMap::new();
                if let Some(set) = self
                    .player_field(player_template, &token)
                    .ok()
                    .flatten()
                    .and_then(text)
                {
                    for e in self
                        .catalog
                        .definitions("CommandSet", &set)
                        .iter()
                        .flat_map(|b| &b.fields)
                    {
                        if let (Ok(slot), Some(button)) = (e.token.parse::<usize>(), text(&e.value))
                        {
                            slots.insert(slot, button);
                        }
                    }
                }
                slots.into_iter().collect()
            })
            .collect()
    }
    /// Lists the template's OCLSpecialPower modules fire (`findOCL`).
    pub fn special_power_lists(&self, name: &str) -> Result<Vec<String>> {
        let spec = self.special_power_spec(name)?;
        let mut lists = vec![];
        for kind in spec.kinds {
            if let rgenerals_sim::special_power::Kind::Ocl { ocl, upgrades, .. } = kind {
                lists.push(ocl);
                lists.extend(upgrades.into_iter().map(|(_, list)| list));
            }
        }
        Ok(lists)
    }
    /// The shell's interface data: the shell layouts instead of the control bar's and
    /// no control bar schemes.
    pub fn shell_bar(&self, vfs: &VirtualFileSystem) -> ControlBar {
        let mut bar = self.control_bar_layouts(vfs, &[], &SHELL_LAYOUTS);
        bar.schemes.clear();
        bar
    }
    /// Host-only control bar data: each template's `CommandSet` slots and display names,
    /// and each button's translated `TextLabel`.
    pub fn control_bar(&self, vfs: &VirtualFileSystem, templates: &[ThingTemplate]) -> ControlBar {
        self.control_bar_layouts(vfs, templates, &LAYOUTS)
    }
    fn control_bar_layouts(
        &self,
        vfs: &VirtualFileSystem,
        templates: &[ThingTemplate],
        layouts: &[&str],
    ) -> ControlBar {
        let text = |v: &Value| match v {
            Value::Str(s) => Some(s.clone()),
            Value::Tokens(t) | Value::Strings(t) => t.first().cloned(),
            _ => None,
        };
        let strings = vfs
            .read("data/english/generals.csf")
            .ok()
            .and_then(|bytes| rgenerals_assets::csf::parse(&bytes).ok())
            .unwrap_or_default();
        let translate = |label: &str| strings.get(&label.to_ascii_lowercase()).cloned();
        let last = |fields: &[Entry], key: &str| {
            fields
                .iter()
                .rev()
                .find(|e| e.token == key)
                .and_then(|e| text(&e.value))
        };
        let mut bar = ControlBar::default();
        // LanguageFilter::init: without the file nothing is filtered.
        if let Ok(bytes) = vfs.read(rgenerals_assets::langdata::FILE) {
            bar.language_filter = rgenerals_assets::langdata::LanguageFilter::parse(&bytes);
        }
        for block in self.catalog.of_kind("StaticGameLOD") {
            bar.static_lods
                .entry(block.name().to_owned())
                .or_default()
                .extend(block.fields.iter().cloned());
        }
        for block in self.catalog.of_kind("MouseCursor") {
            bar.cursors
                .entry(block.name().to_owned())
                .or_default()
                .extend(block.fields.iter().cloned());
        }
        // TheGameText: every generals.csf string (the interface's, the scripts'
        // captions and messages).
        bar.text
            .extend(strings.iter().map(|(l, v)| (l.clone(), v.clone())));
        for b in self.catalog.of_kind("MultiplayerColor") {
            let rgb = b.fields.iter().rev().find_map(|e| match &e.value {
                Value::Ints(v) if e.token == "RGBColor" && v.len() == 3 => Some([v[0], v[1], v[2]]),
                _ => None,
            });
            if let Some(rgb) = rgb {
                bar.multiplayer_colors.insert(b.name().to_owned(), rgb);
            }
        }
        bar.radar_water = self
            .catalog
            .of_kind("WaterTransparency")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "RadarWaterColor")
            .last()
            .and_then(|e| match &e.value {
                Value::Ints(v) if v.len() >= 3 => Some([v[0], v[1], v[2]]),
                _ => None,
            });
        bar.meta_map = MetaMapRec::load(&self.catalog);
        bar.draw_group = DrawGroupInfo::load(&self.catalog);
        bar.tooltip = MouseTooltip::load(&self.catalog);
        bar.drag_tolerance = ["DragTolerance", "DragTolerance3D", "DragToleranceMS"].map(|key| {
            self.catalog
                .of_kind("Mouse")
                .flat_map(|b| &b.fields)
                .filter(|e| e.token == key)
                .last()
                .and_then(|e| match e.value {
                    Value::UInt(v) => Some(v as f32),
                    _ => None,
                })
                .unwrap_or(0.0)
        });
        bar.camera = ["CameraPitch", "CameraYaw", "CameraHeight"].map(|key| {
            self.catalog
                .of_kind("GameData")
                .flat_map(|b| &b.fields)
                .filter(|e| e.token == key)
                .last()
                .and_then(|e| e.value.real())
                .unwrap_or(0.0)
        });
        let data = |key: &str| {
            self.catalog
                .of_kind("GameData")
                .flat_map(|b| &b.fields)
                .filter(|e| e.token == key)
                .last()
                .map(|e| e.value.clone())
        };
        let real = |key: &str, default: f32| data(key).and_then(|v| v.real()).unwrap_or(default);
        let defaults = CameraControl::default();
        bar.camera_control = CameraControl {
            heights: [
                real("MinCameraHeight", defaults.heights[0]),
                real("MaxCameraHeight", defaults.heights[1]),
            ],
            adjust_speed: real("CameraAdjustSpeed", defaults.adjust_speed),
            enforce_max: match data("EnforceMaxCameraHeight") {
                Some(Value::Bool(b)) => b,
                _ => defaults.enforce_max,
            },
            rotate_speed: real("KeyboardCameraRotateSpeed", defaults.rotate_speed),
            scroll_speed: [
                real("HorizontalScrollSpeedFactor", defaults.scroll_speed[0]),
                real("VerticalScrollSpeedFactor", defaults.scroll_speed[1]),
            ],
            default_scroll: real("KeyboardDefaultScrollSpeedFactor", defaults.default_scroll),
            scroll_cutoff: real("ScrollAmountCutoff", defaults.scroll_cutoff),
        };
        bar.infantry_light = ["Morning", "Afternoon", "Evening", "Night"].map(|time| {
            let key = format!("InfantryLight{time}Scale");
            self.catalog
                .of_kind("GameData")
                .flat_map(|b| &b.fields)
                .filter(|e| e.token == key)
                .last()
                .and_then(|e| e.value.real())
                .unwrap_or(1.0)
        });
        bar.selection_flash_saturation = self
            .catalog
            .of_kind("GameData")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "SelectionFlashSaturationFactor")
            .last()
            .and_then(|e| e.value.real())
            .unwrap_or(0.5);
        let game_data = |key: &str| {
            self.catalog
                .of_kind("GameData")
                .flat_map(|b| &b.fields)
                .filter(|e| e.token == key)
                .last()
                .map(|e| e.value.clone())
        };
        if let Some(Value::Str(name)) = game_data("LevelGainAnimationName")
            && !name.is_empty()
        {
            let real = |key| game_data(key).and_then(|v| v.real()).unwrap_or(0.0);
            bar.level_gain_animation = Some((
                name,
                real("LevelGainAnimationTime"),
                real("LevelGainAnimationZRise"),
            ));
        }
        if let Some(Value::Str(name)) = game_data("GetHealedAnimationName")
            && !name.is_empty()
        {
            let real = |key| game_data(key).and_then(|v| v.real()).unwrap_or(0.0);
            bar.healed_animation = Some((
                name,
                real("GetHealedAnimationTime"),
                real("GetHealedAnimationZRise"),
            ));
        }
        bar.selection_flash_house_color = self
            .catalog
            .of_kind("GameData")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "SelectionFlashHouseColor")
            .last()
            .is_some_and(|e| matches!(e.value, Value::Bool(true)));
        bar.downwind_angle = self
            .catalog
            .of_kind("GameData")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "DownwindAngle")
            .last()
            .and_then(|e| e.value.real())
            .unwrap_or(-0.785);
        bar.move_hint = self
            .catalog
            .of_kind("GameData")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == "MoveHintName")
            .last()
            .and_then(|e| match &e.value {
                Value::Str(s) => Some(s.clone()),
                Value::Tokens(t) => t.first().cloned(),
                _ => None,
            });
        for &path in layouts {
            let parsed = vfs.read(path).ok().and_then(|bytes| {
                rgenerals_assets::wnd::parse(&String::from_utf8_lossy(&bytes)).ok()
            });
            // Parent indices count from the start of the whole list.
            let base = bar.windows.len();
            bar.windows
                .extend(parsed.unwrap_or_default().into_iter().map(|mut w| {
                    w.parent = w.parent.map(|p| p + base);
                    w
                }));
        }
        // GlobalLanguage::parseFontDesc: a quoted name, a point size and a bool.
        let font_desc = |tokens: &[String]| {
            let [name @ .., size, bold] = tokens else {
                return None;
            };
            Some(rgenerals_assets::wnd::Font {
                name: name.join(" ").trim_matches('"').to_owned(),
                size: size.parse().ok()?,
                bold: bold.eq_ignore_ascii_case("yes"),
            })
        };
        for block in self.catalog.of_kind("Language") {
            for e in &block.fields {
                match &e.value {
                    Value::Tokens(t) => {
                        if let Some(font) = font_desc(t) {
                            bar.language_fonts.insert(e.token.clone(), font);
                        }
                    }
                    Value::Real(r) if e.token == "ResolutionFontAdjustment" => {
                        bar.font_adjustment = *r;
                    }
                    _ => {}
                }
            }
        }
        let ui = &mut bar.in_game_ui;
        for e in self
            .catalog
            .of_kind("InGameUI")
            .flat_map(|b| b.fields.iter())
        {
            let color = |c: &[i32]| -> Option<[u8; 4]> {
                let [r, g, b, a] = c else { return None };
                Some([*r, *g, *b, *a].map(|v| v.clamp(0, 255) as u8))
            };
            match (e.token.as_str(), &e.value) {
                ("MessageColor1", Value::Ints(c)) => {
                    ui.message_colors[0] = color(c).unwrap_or(ui.message_colors[0])
                }
                ("MessageColor2", Value::Ints(c)) => {
                    ui.message_colors[1] = color(c).unwrap_or(ui.message_colors[1])
                }
                ("MessagePosition", Value::Ints(p)) if p.len() == 2 => {
                    ui.message_position = [p[0], p[1]]
                }
                ("MessageFont", Value::Str(n)) => ui.message_font.name.clone_from(n),
                ("MessagePointSize", Value::Int(v)) => ui.message_font.size = (*v).max(0) as u32,
                ("MessageBold", Value::Bool(v)) => ui.message_font.bold = *v,
                ("MessageDelayMS", Value::Int(v)) => ui.message_delay_ms = *v,
                ("SuperweaponCountdownPosition", Value::Reals(p)) if p.len() == 2 => {
                    ui.superweapon_position = [p[0], p[1]]
                }
                ("SuperweaponCountdownFlashDuration", Value::Real(v)) => ui.superweapon_flash = *v,
                ("SuperweaponCountdownFlashColor", Value::Ints(c)) => {
                    ui.superweapon_flash_color = color(c).unwrap_or_default()
                }
                ("SuperweaponCountdownNormalFont", Value::Str(n)) => {
                    ui.superweapon_normal_font.name.clone_from(n)
                }
                ("SuperweaponCountdownNormalPointSize", Value::Int(v)) => {
                    ui.superweapon_normal_font.size = (*v).max(0) as u32
                }
                ("SuperweaponCountdownNormalBold", Value::Bool(v)) => {
                    ui.superweapon_normal_font.bold = *v
                }
                ("SuperweaponCountdownReadyFont", Value::Str(n)) => {
                    ui.superweapon_ready_font.name.clone_from(n)
                }
                ("SuperweaponCountdownReadyPointSize", Value::Int(v)) => {
                    ui.superweapon_ready_font.size = (*v).max(0) as u32
                }
                ("SuperweaponCountdownReadyBold", Value::Bool(v)) => {
                    ui.superweapon_ready_font.bold = *v
                }
                ("FloatingTextTimeOut", Value::UInt(v)) => ui.floating_timeout = *v,
                ("FloatingTextMoveUpSpeed", Value::Real(v)) => ui.floating_move_up = *v,
                ("FloatingTextVanishRate", Value::Real(v)) => ui.floating_vanish = *v,
                ("DrawableCaptionColor", Value::Ints(c)) => {
                    ui.drawable_caption_color = color(c).unwrap_or(ui.drawable_caption_color)
                }
                ("MilitaryCaptionColor", Value::Ints(c)) => {
                    ui.caption_color = color(c).unwrap_or(ui.caption_color)
                }
                ("MilitaryCaptionPosition", Value::Ints(p)) if p.len() == 2 => {
                    ui.caption_position = [p[0], p[1]]
                }
                ("MilitaryCaptionTitleFont", Value::Str(n)) => {
                    ui.caption_title_font.name.clone_from(n)
                }
                ("MilitaryCaptionTitlePointSize", Value::Int(v)) => {
                    ui.caption_title_font.size = (*v).max(0) as u32
                }
                ("MilitaryCaptionTitleBold", Value::Bool(v)) => ui.caption_title_font.bold = *v,
                ("MilitaryCaptionFont", Value::Str(n)) => ui.caption_font.name.clone_from(n),
                ("MilitaryCaptionPointSize", Value::Int(v)) => {
                    ui.caption_font.size = (*v).max(0) as u32
                }
                ("MilitaryCaptionBold", Value::Bool(v)) => ui.caption_font.bold = *v,
                ("NamedTimerCountdownPosition", Value::Reals(p)) if p.len() == 2 => {
                    ui.timer_position = [p[0], p[1]]
                }
                ("NamedTimerCountdownFlashDuration", Value::Real(v)) => ui.timer_flash = *v,
                ("NamedTimerCountdownFlashColor", Value::Ints(c)) => {
                    ui.timer_flash_color = color(c).unwrap_or(ui.timer_flash_color)
                }
                ("NamedTimerCountdownNormalFont", Value::Str(n)) => {
                    ui.timer_normal_font.name.clone_from(n)
                }
                ("NamedTimerCountdownNormalPointSize", Value::Int(v)) => {
                    ui.timer_normal_font.size = (*v).max(0) as u32
                }
                ("NamedTimerCountdownNormalBold", Value::Bool(v)) => ui.timer_normal_font.bold = *v,
                ("NamedTimerCountdownNormalColor", Value::Ints(c)) => {
                    ui.timer_normal_color = color(c).unwrap_or(ui.timer_normal_color)
                }
                ("NamedTimerCountdownReadyFont", Value::Str(n)) => {
                    ui.timer_ready_font.name.clone_from(n)
                }
                ("NamedTimerCountdownReadyPointSize", Value::Int(v)) => {
                    ui.timer_ready_font.size = (*v).max(0) as u32
                }
                ("NamedTimerCountdownReadyBold", Value::Bool(v)) => ui.timer_ready_font.bold = *v,
                ("NamedTimerCountdownReadyColor", Value::Ints(c)) => {
                    ui.timer_ready_color = color(c).unwrap_or(ui.timer_ready_color)
                }
                ("PopupMessageColor", Value::Ints(c)) => {
                    ui.popup_color = color(c).unwrap_or(ui.popup_color)
                }
                _ => {}
            }
        }
        // InGameUI::init: Language.ini's fonts replace InGameUI.ini's.
        for (key, font) in [
            ("MessageFont", &mut ui.message_font),
            ("MilitaryCaptionTitleFont", &mut ui.caption_title_font),
            ("MilitaryCaptionFont", &mut ui.caption_font),
            (
                "SuperweaponCountdownNormalFont",
                &mut ui.superweapon_normal_font,
            ),
            (
                "SuperweaponCountdownReadyFont",
                &mut ui.superweapon_ready_font,
            ),
            ("NamedTimerCountdownNormalFont", &mut ui.timer_normal_font),
            ("NamedTimerCountdownReadyFont", &mut ui.timer_ready_font),
        ] {
            if let Some(language) = bar.language_fonts.get(key).filter(|f| !f.name.is_empty()) {
                font.clone_from(language);
            }
        }
        for block in self.catalog.of_kind("Language") {
            for e in &block.fields {
                match (e.token.as_str(), &e.value) {
                    ("MilitaryCaptionSpeed", Value::Int(v)) => ui.caption_speed = *v,
                    ("MilitaryCaptionDelayMS", Value::Int(v)) => ui.caption_delay_ms = *v,
                    _ => {}
                }
            }
        }
        for block in self.catalog.of_kind("HeaderTemplate") {
            let (mut font, fields) = (rgenerals_assets::wnd::Font::default(), &block.fields);
            for e in fields {
                match (e.token.as_str(), &e.value) {
                    ("Font", Value::Str(name)) => font.name.clone_from(name),
                    ("Point", Value::Int(size)) => font.size = (*size).max(0) as u32,
                    ("Bold", Value::Bool(bold)) => font.bold = *bold,
                    _ => {}
                }
            }
            bar.header_fonts.insert(block.name().to_owned(), font);
        }
        let width = |fields: &[Entry]| match fields.iter().find(|e| e.token == "ScreenCreationRes")
        {
            Some(Entry {
                value: Value::Ints(v),
                ..
            }) => v.first().copied().unwrap_or(0),
            _ => 0,
        };
        for block in self.catalog.of_kind("ControlBarScheme") {
            let Some(side) = last(&block.fields, "Side") else {
                continue;
            };
            if bar
                .schemes
                .get(&side)
                .is_none_or(|kept| width(kept) < width(&block.fields))
            {
                bar.schemes.insert(side, block.fields.clone());
            }
        }
        for block in self.catalog.of_kind("Upgrade") {
            if let Some(image) = last(&block.fields, "ButtonImage") {
                bar.upgrade_images.insert(block.name().to_owned(), image);
            }
            if let Some(name) = last(&block.fields, "DisplayName").and_then(|l| translate(&l)) {
                bar.upgrade_names.insert(block.name().to_owned(), name);
            }
        }
        for block in self.catalog.of_kind("SpecialPower") {
            if let Some(name) = translate(&format!("GUI:{}", block.name())) {
                bar.power_names.insert(block.name().to_owned(), name);
            }
            if block
                .fields
                .iter()
                .rev()
                .find(|e| e.token == "PublicTimer")
                .is_some_and(|e| matches!(e.value, Value::Bool(true)))
            {
                bar.public_timers.insert(block.name().to_owned());
            }
        }
        for block in self.catalog.of_kind("PlayerTemplate") {
            let name = block.name().to_owned();
            if let Some(side) = last(&block.fields, "Side") {
                bar.sides.insert(name.clone(), side);
            }
            if let Some(image) = last(&block.fields, "EnabledImage") {
                bar.enabled_images.insert(name.clone(), image);
            }
            if let Some(image) = last(&block.fields, "FlagWaterMark") {
                bar.flag_watermarks.insert(name.clone(), image);
            }
            if let Some(label) = last(&block.fields, "DisplayName") {
                let shown = translate(&label).unwrap_or(label);
                bar.faction_names.insert(name.clone(), shown);
            }
            bar.purchase_sets
                .insert(name.clone(), self.purchase_sets(&name));
            if let (Some(set), Some(layout)) = (
                last(&block.fields, "SpecialPowerShortcutCommandSet"),
                last(&block.fields, "SpecialPowerShortcutWinName"),
            ) {
                let count = match block
                    .fields
                    .iter()
                    .rev()
                    .find(|e| e.token == "SpecialPowerShortcutButtonCount")
                    .map(|e| &e.value)
                {
                    Some(Value::Int(n)) => (*n).max(0) as usize,
                    Some(Value::UInt(n)) => *n as usize,
                    _ => 0,
                };
                let mut slots: BTreeMap<usize, String> = BTreeMap::new();
                for e in self
                    .catalog
                    .definitions("CommandSet", &set)
                    .iter()
                    .flat_map(|b| &b.fields)
                {
                    if let (Ok(slot), Some(button)) = (e.token.parse::<usize>(), text(&e.value)) {
                        slots.insert(slot, button);
                    }
                }
                let loaded = bar
                    .windows
                    .iter()
                    .any(|w| w.name.starts_with(&format!("{layout}:")));
                if !loaded
                    && let Ok(bytes) = vfs.read(&format!("window/{}", layout.to_ascii_lowercase()))
                    && let Ok(windows) =
                        rgenerals_assets::wnd::parse(&String::from_utf8_lossy(&bytes))
                {
                    bar.windows.extend(windows);
                }
                bar.shortcut_bars.insert(
                    name.clone(),
                    ShortcutBar {
                        layout,
                        count,
                        slots: slots.into_iter().collect(),
                    },
                );
            }
        }
        // GarrisonContain::putObjectAtGarrisonPoint's findTemplate("GarrisonGun").
        if let Ok(thing) = self.thing("GarrisonGun") {
            bar.garrison_gun = thing
                .draws
                .iter()
                .filter(|m| m.module.name == "W3DModelDraw")
                .filter_map(|m| condition_draw(&m.module.fields).ok())
                .collect();
        }
        for t in templates {
            let Ok(thing) = self.thing(&t.name) else {
                continue;
            };
            if thing.draws.iter().any(|m| {
                m.module.fields.iter().any(|e| {
                    e.token == "ReceivesDynamicLights" && matches!(e.value, Value::Bool(false))
                })
            }) {
                bar.no_dynamic_lights.insert(t.name.clone());
            }
            // Production doors/cranes often live separately from the static body;
            // a supply dock's W3DSupplyDraw holds its pile of crates.
            for module in thing
                .draws
                .iter()
                .skip(1)
                .filter(|m| matches!(m.module.name.as_str(), "W3DModelDraw" | "W3DSupplyDraw"))
            {
                let fields = &module.module.fields;
                let scaffold = fields.iter().any(|e| {
                    matches!(&e.value, Value::Block { args, .. }
                    if e.token == "ConditionState" && args.as_slice() == ["PARTIALLY_CONSTRUCTED"])
                });
                if !scaffold && let Ok(draw) = condition_draw(fields) {
                    bar.additional_draws
                        .entry(t.name.clone())
                        .or_default()
                        .push(draw);
                }
            }
            // Auxiliary draw modules hold the scaffolding, separate from the body.
            for module in &thing.draws {
                if module.module.name != "W3DModelDraw" {
                    continue;
                }
                let hidden_default = module.module.fields.iter().any(|e| {
                    e.token == "DefaultConditionState" && matches!(&e.value,
                        Value::Block { fields, .. } if fields.iter().any(|f|
                            f.token == "Model" && text(&f.value).is_some_and(|s| s.eq_ignore_ascii_case("None"))))
                });
                if !hidden_default {
                    continue;
                }
                let is_scaffold = module.module.fields.iter().any(|e| matches!(&e.value,
                    Value::Block { args, .. } if e.token == "ConditionState" && args.as_slice() == ["PARTIALLY_CONSTRUCTED"]));
                if is_scaffold && let Ok(draw) = condition_draw(&module.module.fields) {
                    bar.scaffolds.insert(t.name.clone(), draw);
                }
            }
            if let Some(name) = thing
                .field("DisplayName")
                .and_then(text)
                .and_then(|label| translate(&label))
            {
                bar.names.insert(t.name.clone(), name);
            }
            if let Some(&Value::Index(priority)) = thing.field("RadarPriority") {
                bar.radar_priorities.insert(t.name.clone(), priority);
            }
            if let Some(image) = thing.field("SelectPortrait").and_then(text) {
                bar.portraits.insert(t.name.clone(), image);
            }
            for m in thing.behaviors.iter() {
                let tokens: &[&str] = match m.module.name.as_str() {
                    "SpectreGunshipUpdate" => &["AttackAreaDecal", "TargetingReticleDecal"],
                    "DynamicShroudClearingRangeUpdate" => &["GridDecalTemplate"],
                    _ => &[],
                };
                for &token in tokens {
                    let decal = radius_decal_field(&m.module.fields, token);
                    if !decal.texture.is_empty() {
                        bar.decal_textures.insert(decal.texture);
                    }
                }
            }
            if let Some(collide) = thing
                .behaviors
                .iter()
                .find(|m| m.module.name.ends_with("CrateCollide"))
            {
                let f = &collide.module.fields;
                let real = |key: &str| {
                    f.iter()
                        .rev()
                        .find(|e| e.token == key)
                        .and_then(|e| e.value.real())
                        .unwrap_or(0.0)
                };
                if let Some(anim) = f
                    .iter()
                    .rev()
                    .find(|e| e.token == "ExecuteAnimation")
                    .and_then(|e| text(&e.value))
                {
                    bar.crate_animations.insert(
                        t.name.clone(),
                        (
                            anim,
                            real("ExecuteAnimationTime"),
                            real("ExecuteAnimationZRise"),
                        ),
                    );
                }
            }
            if let Some(image) = thing.field("ButtonImage").and_then(text) {
                bar.template_images.insert(t.name.clone(), image);
            }
            let cameos: Vec<(usize, String)> = (1..=5)
                .filter_map(|i| Some((i, thing.field(&format!("UpgradeCameo{i}")).and_then(text)?)))
                .filter(|(_, u)| !u.eq_ignore_ascii_case("None"))
                .collect();
            if !cameos.is_empty() {
                bar.upgrade_cameos.insert(t.name.clone(), cameos);
            }
            let Some(set) = thing.field("CommandSet").and_then(text) else {
                continue;
            };
            bar.set_names.insert(t.name.clone(), set);
        }
        // CommandSet::parseCommandButton: the numeric field name is the slot.
        for block in self.catalog.of_kind("CommandSet") {
            let mut slots: BTreeMap<usize, String> = BTreeMap::new();
            for e in &block.fields {
                if let (Ok(slot), Some(button)) = (e.token.parse::<usize>(), text(&e.value)) {
                    slots.insert(slot, button);
                }
            }
            bar.named_sets
                .insert(block.name().to_owned(), slots.into_iter().collect());
        }
        for block in self.catalog.of_kind("MappedImage") {
            bar.images
                .insert(block.name().to_owned(), block.fields.clone());
        }
        for block in self.catalog.of_kind("Animation") {
            bar.anims
                .insert(block.name().to_owned(), block.fields.clone());
        }
        let reals = |key: &str| {
            self.catalog
                .of_kind("GameData")
                .flat_map(|b| &b.fields)
                .filter(|e| e.token == key)
                .last()
                .and_then(|e| match &e.value {
                    Value::Reals(v) => Some(v.clone()),
                    _ => None,
                })
                .unwrap_or_default()
        };
        let offsets = |world: &str, screen: &str| {
            let (world, screen) = (reals(world), reals(screen));
            (
                std::array::from_fn(|i| world.get(i).copied().unwrap_or(0.0)),
                std::array::from_fn(|i| screen.get(i).copied().unwrap_or(0.0)),
            )
        };
        bar.ammo_pip_offsets = offsets("AmmoPipWorldOffset", "AmmoPipScreenOffset");
        bar.container_pip_offsets = offsets("ContainerPipWorldOffset", "ContainerPipScreenOffset");
        for block in self.catalog.of_kind("CommandButton") {
            if let Some(image) = block
                .fields
                .iter()
                .rev()
                .find(|e| e.token == "ButtonImage")
                .and_then(|e| text(&e.value))
            {
                bar.button_images.insert(block.name().to_owned(), image);
            }
            if let Some(label) = block
                .fields
                .iter()
                .rev()
                .find(|e| e.token == "TextLabel")
                .and_then(|e| text(&e.value))
                .and_then(|label| translate(&label))
            {
                bar.labels.insert(block.name().to_owned(), label);
            }
            if let Some(label) =
                last(&block.fields, "DescriptLabel").and_then(|label| translate(&label))
            {
                bar.descriptions.insert(block.name().to_owned(), label);
            }
            if let Some(border) = last(&block.fields, "ButtonBorderType") {
                bar.borders.insert(block.name().to_owned(), border);
            }
            for (field, map) in [
                ("PurchasedLabel", &mut bar.purchased_labels),
                ("ConflictingLabel", &mut bar.conflicting_labels),
            ] {
                if let Some(label) = last(&block.fields, field).and_then(|l| translate(&l)) {
                    map.insert(block.name().to_owned(), label);
                }
            }
        }
        for block in self.catalog.of_kind("CommandButton") {
            if let Some(Value::Index(i)) = block
                .fields
                .iter()
                .rev()
                .find(|e| e.token == "RadiusCursorType")
                .map(|e| &e.value)
                && let Some(name) = rgenerals_assets::data::table::names("TheRadiusCursorNames")
                    .and_then(|names| names.get(*i as usize))
            {
                bar.radius_cursor_types
                    .insert(block.name().to_owned(), (*name).to_owned());
            }
            let text = |key| match block
                .fields
                .iter()
                .rev()
                .find(|e| e.token == key)
                .map(|e| &e.value)
            {
                Some(Value::Str(s)) => s.clone(),
                Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                _ => String::new(),
            };
            let cursors = (text("CursorName"), text("InvalidCursorName"));
            if !cursors.0.is_empty() || !cursors.1.is_empty() {
                bar.button_cursors.insert(block.name().to_owned(), cursors);
            }
        }
        for e in self
            .catalog
            .of_kind("ObjectCreationList")
            .flat_map(|b| b.fields.iter())
        {
            if let ("DeliverPayload", Value::Block { fields, .. }) = (e.token.as_str(), &e.value) {
                let decal = radius_decal_field(fields, "DeliveryDecal");
                if !decal.texture.is_empty() {
                    bar.decal_textures.insert(decal.texture);
                }
            }
        }
        // InGameUI's `<Name>RadiusCursor` fields name their RADIUSCURSOR_ type in
        // CamelCase; only Artillery differs from TheRadiusCursorNames.
        for e in self
            .catalog
            .of_kind("InGameUI")
            .flat_map(|b| b.fields.iter())
        {
            let (Some(kind), Value::Block { fields, .. }) =
                (e.token.strip_suffix("RadiusCursor"), &e.value)
            else {
                continue;
            };
            let cursor = radius_decal(fields);
            let name = match kind {
                "Artillery" => "ARTILLERYBARRAGE".to_owned(),
                _ => rgenerals_assets::data::table::names("TheRadiusCursorNames")
                    .and_then(|names| {
                        names
                            .iter()
                            .find(|n| n.replace('_', "").eq_ignore_ascii_case(kind))
                    })
                    .map_or_else(|| kind.to_ascii_uppercase(), |n| (*n).to_owned()),
            };
            bar.radius_cursors.insert(name, cursor);
        }
        for block in self.catalog.of_kind("Weapon") {
            let real = |token: &str| match crate::factory::last(&block.fields, token) {
                Some(Value::Real(v)) => *v,
                _ => 0.0,
            };
            let radii = [
                real("PrimaryDamageRadius"),
                real("ScatterRadius") + real("ScatterTargetScalar"),
                real("ContinueAttackRange"),
            ];
            if radii.iter().any(|r| *r > 0.0) {
                bar.weapon_radii.insert(block.name().to_owned(), radii);
            }
        }
        for block in self.catalog.of_kind("Object") {
            let angle = self.placement_view_angle(block.name()).unwrap_or(0.0);
            if angle != 0.0 {
                bar.placement_angles.insert(block.name().to_owned(), angle);
            }
        }
        for block in self.catalog.of_kind("Science") {
            let label = |token| {
                last(&block.fields, token)
                    .and_then(|label| translate(&label))
                    .unwrap_or_default()
            };
            bar.sciences.insert(
                block.name().to_owned(),
                (label("DisplayName"), label("Description")),
            );
        }
        bar
    }
    /// LocomotorSurfaces of BasicHumanLocomotor, with which `doSetRallyPoint` checks paths.
    pub fn rally_surfaces(&self) -> Result<u32> {
        let Some(Value::Flags(surfaces)) = self
            .catalog
            .definitions("Locomotor", "BasicHumanLocomotor")
            .iter()
            .flat_map(|b| b.fields.iter())
            .rev()
            .find(|e| e.token == "Surfaces")
            .map(|e| &e.value)
        else {
            return Err(Error("missing BasicHumanLocomotor surfaces".into()));
        };
        let mut mask = 0;
        for s in surfaces {
            mask |= match s.as_str() {
                "GROUND" => rgenerals_sim::pathfinding::LOCOMOTORSURFACE_GROUND,
                "RUBBLE" => rgenerals_sim::pathfinding::LOCOMOTORSURFACE_RUBBLE,
                "AIR" => rgenerals_sim::pathfinding::LOCOMOTORSURFACE_AIR,
                _ => return Err(Error(format!("unsupported locomotor surface {s}"))),
            };
        }
        Ok(mask)
    }
    pub fn group_config(&self) -> rgenerals_sim::objects::GroupConfig {
        self.globals.group
    }
    pub fn collide_config(&self) -> rgenerals_sim::objects::CollideConfig {
        self.globals.collide
    }
    pub fn ai_config(&self) -> rgenerals_sim::objects::AiConfig {
        self.globals.ai_config
    }
    pub fn ground_locomotor(&self, name: &str) -> Result<rgenerals_sim::locomotor::Definition> {
        self.set_locomotor(name, "SET_NORMAL")
    }
    /// The first locomotor of the template's locomotor set `set`.
    pub fn set_locomotor(
        &self,
        name: &str,
        set: &str,
    ) -> Result<rgenerals_sim::locomotor::Definition> {
        let thing = self.thing(name)?;
        let loco = thing
            .locomotors
            .iter()
            .find(|s| s.first().is_some_and(|v| v == set))
            .and_then(|s| s.get(1))
            .ok_or_else(|| Error(format!("no {set} locomotor for {name}")))?;
        self.locomotor_definition(name, loco)
    }
    /// One named locomotor of the template.
    fn locomotor_definition(
        &self,
        name: &str,
        loco: &str,
    ) -> Result<rgenerals_sim::locomotor::Definition> {
        use rgenerals_assets::data::table;
        let thing = self.thing(name)?;
        let blocks = self.catalog.definitions("Locomotor", loco);
        let field = |token: &str| {
            blocks
                .iter()
                .flat_map(|b| b.fields.iter())
                .rev()
                .find(|e| e.token == token)
                .map(|e| &e.value)
        };
        let scalar = |token, default| -> Result<f32> {
            match field(token) {
                None => Ok(default),
                Some(Value::Real(v)) => Ok(*v),
                _ => Err(Error(format!("unsupported locomotor scalar {token}"))),
            }
        };
        let named = |token: &str, list: &str, default: &str| -> Result<String> {
            match field(token) {
                None => Ok(default.to_string()),
                Some(Value::Index(i)) => table::names(list)
                    .and_then(|v| v.get(*i as usize))
                    .map(|v| v.to_string())
                    .ok_or_else(|| Error(format!("invalid locomotor {token}"))),
                _ => Err(Error(format!("unsupported locomotor {token}"))),
            }
        };
        let ground_surfaces = matches!(field("Surfaces"), Some(Value::Flags(v))
            if v.iter().any(|s| s == "GROUND") && v.iter().all(|s| matches!(s.as_str(), "GROUND" | "RUBBLE")))
            // A cliff locomotor (the second of a climbing unit's set) drives the same way.
            || matches!(field("Surfaces"), Some(Value::Flags(v)) if v.len() == 1 && v[0] == "CLIFF");
        let air_surfaces =
            matches!(field("Surfaces"), Some(Value::Flags(v)) if v.len() == 1 && v[0] == "AIR");
        let appearance = named("Appearance", "TheLocomotorAppearanceNames", "OTHER")?;
        let behavior_z = named(
            "ZAxisBehavior",
            "TheLocomotorBehaviorZNames",
            "NO_Z_MOTIVE_FORCE",
        )?;
        let ground_mover = ground_surfaces
            // LOCO_MOTORCYCLE moves and holds position as LOCO_WHEELS_FOUR does.
            && matches!(
                appearance.as_str(),
                "TWO_LEGS" | "CLIMBER" | "FOUR_WHEELS" | "MOTORCYCLE" | "TREADS"
            )
            // handleBehaviorZ: a height behavior without a PreferredHeight applies no
            // lift (PRECISE_Z_POS is never set on a ground mover).
            && (behavior_z == "NO_Z_MOTIVE_FORCE"
                || matches!(behavior_z.as_str(), "SURFACE_RELATIVE_HEIGHT" | "ABSOLUTE_HEIGHT")
                    && scalar("PreferredHeight", 0.0)? == 0.0);
        // Flying HOVER (Chinook) or WINGS (jets) with lift; other airborne appearances
        // stay unsupported.
        let wings = air_surfaces
            && appearance == "WINGS"
            && matches!(
                behavior_z.as_str(),
                "SURFACE_RELATIVE_HEIGHT" | "RELATIVE_TO_HIGHEST_LAYER"
            );
        let hover = wings
            || appearance == "HOVER"
                && matches!(
                    behavior_z.as_str(),
                    "SURFACE_RELATIVE_HEIGHT" | "RELATIVE_TO_HIGHEST_LAYER"
                );
        // WaterWaveLocomotor: AIR-only OTHER at an ABSOLUTE_HEIGHT, moved as HOVER.
        let other_air = air_surfaces && appearance == "OTHER" && behavior_z == "ABSOLUTE_HEIGHT";
        let hover = hover || other_air;
        // Missiles: AIR-only THRUST (which may not use ZAxisBehavior or lift).
        let thrust = air_surfaces
            && appearance == "THRUST"
            && behavior_z == "NO_Z_MOTIVE_FORCE"
            && field("Lift").is_none();
        // A ground HOVER without Z motive force (InchForwardLocomotor) moves as
        // OTHER, keeping its MinSpeed.
        let ground_hover =
            ground_surfaces && appearance == "HOVER" && behavior_z == "NO_Z_MOTIVE_FORCE";
        let nonzero = |t: &str| field(t).is_some_and(|v| !matches!(v, Value::Real(v) if *v == 0.0));
        if !(ground_mover || hover || thrust || ground_hover)
            || thing.is_kind_of("IMMOBILE")
            || (nonzero("MinSpeed") && !thrust && !hover && !ground_hover)
        {
            return Err(Error(format!("unsupported ground locomotor {loco}")));
        }
        if appearance == "TWO_LEGS" && scalar("TurnPivotOffset", 0.0)? != 0.0 {
            return Err(Error("unsupported legs turn pivot".into()));
        }
        let boolean = |token| matches!(field(token), Some(Value::Bool(true)));
        let speed = scalar("Speed", 0.0)?;
        let turn_rate = scalar("TurnRate", 0.0)?;
        let acceleration = scalar("Acceleration", 0.0)?;
        let damaged = |token, normal| -> Result<f32> {
            let v = scalar(token, -1.0)?;
            Ok(if v < 0.0 { normal } else { v })
        };
        // LocomotorTemplate::validate: THRUST speeds of zero are healed to 0.01.
        let heal = |v: f32| if thrust && v <= 0.0 { 0.01 } else { v };
        Ok(rgenerals_sim::locomotor::Definition {
            speed: heal(speed),
            wheels: if matches!(appearance.as_str(), "FOUR_WHEELS" | "MOTORCYCLE") {
                let g = self.geometry(name)?;
                let radius = if g.shape == rgenerals_sim::partition::Shape::Box {
                    (g.major * g.major + g.minor * g.minor).sqrt()
                } else {
                    g.major
                };
                Some(rgenerals_sim::locomotor::Wheels {
                    min_turn_speed: scalar("MinTurnSpeed", 0.0)?,
                    pivot: scalar("TurnPivotOffset", 0.0)?,
                    can_reverse: boolean("CanMoveBackwards"),
                    bounding_radius: radius,
                    major_radius: g.major,
                    turn_angle: scalar("FrontWheelTurnAngle", 0.0)?,
                    suspension: boolean("HasSuspension"),
                    bounce: scalar("BounceAmount", 0.0)?,
                    max_extension: scalar("MaximumWheelExtension", 0.0)?,
                    motorcycle: appearance == "MOTORCYCLE",
                })
            } else {
                None
            },
            treads: appearance == "TREADS",
            climber: appearance == "CLIMBER",
            tread_pivot: match scalar("TurnPivotOffset", 0.0)? {
                p if appearance == "TREADS" && p != 0.0 => {
                    let g = self.geometry(name)?;
                    let radius = if g.shape == rgenerals_sim::partition::Shape::Box {
                        (g.major * g.major + g.minor * g.minor).sqrt()
                    } else {
                        g.major
                    };
                    Some((p, radius))
                }
                _ => None,
            },
            damaged_speed: heal(damaged("SpeedDamaged", speed)?),
            turn_rate,
            damaged_turn_rate: damaged("TurnRateDamaged", turn_rate)?,
            acceleration,
            damaged_acceleration: damaged("AccelerationDamaged", acceleration)?,
            braking: scalar("Braking", 99999.0)?,
            wander_width: scalar("WanderWidthFactor", 0.0)?,
            wander_length: scalar("WanderLengthFactor", 1.0)?,
            wander_about_point_radius: scalar("WanderAboutPointRadius", 0.0)?,
            downhill_only: boolean("DownhillOnly"),
            allow_airborne_motive: boolean("AllowAirborneMotiveForce"),
            stick_to_ground: boolean("StickToGround"),
            airborne_friction: boolean("Apply2DFrictionWhenAirborne"),
            // parseFrictionPerSec: the value per second becomes per frame.
            extra_2d_friction: match field("Extra2DFriction") {
                Some(Value::Tokens(t)) if t.len() == 1 => {
                    rgenerals_assets::ini::scan_real(&t[0])? * (1.0_f32 / 30.0)
                }
                _ => 0.0,
            },
            works_when_dead: boolean("LocomotorWorksWhenDead"),
            slide_into_place: scalar("SlideIntoPlaceTime", 0.0)?,
            airborne_targeting_height: match field("AirborneTargetingHeight") {
                Some(Value::Int(v)) => *v as f32,
                _ => rgenerals_sim::locomotor::never_airborne(),
            },
            air: if hover {
                let lift = scalar("Lift", 0.0)?;
                Some(rgenerals_sim::locomotor::Air {
                    lift,
                    damaged_lift: damaged("LiftDamaged", lift)?,
                    preferred_height: scalar("PreferredHeight", 0.0)?,
                    preferred_height_damping: scalar("PreferredHeightDamping", 1.0)?,
                    speed_limit_z: scalar("SpeedLimitZ", 999_999.0)?,
                    wings: wings
                        .then(|| -> Result<_> {
                            Ok(rgenerals_sim::locomotor::Wings {
                                min_speed: scalar("MinSpeed", 0.0)?,
                                circling_radius: scalar("CirclingRadius", 0.0)?,
                            })
                        })
                        .transpose()?,
                    highest_layer: behavior_z == "RELATIVE_TO_HIGHEST_LAYER",
                    absolute: other_air,
                    other: other_air,
                    min_speed: if wings { 0.0 } else { scalar("MinSpeed", 0.0)? },
                })
            } else {
                None
            },
            sway: {
                let d = rgenerals_sim::locomotor::Sway::default();
                rgenerals_sim::locomotor::Sway {
                    accel_pitch_limit: scalar("AccelerationPitchLimit", d.accel_pitch_limit)?,
                    decel_pitch_limit: scalar("DecelerationPitchLimit", d.decel_pitch_limit)?,
                    pitch_stiffness: scalar("PitchStiffness", d.pitch_stiffness)?,
                    roll_stiffness: scalar("RollStiffness", d.roll_stiffness)?,
                    pitch_damping: scalar("PitchDamping", d.pitch_damping)?,
                    roll_damping: scalar("RollDamping", d.roll_damping)?,
                    pitch_by_z_vel: scalar("PitchInDirectionOfZVelFactor", d.pitch_by_z_vel)?,
                    forward_vel: scalar("ForwardVelocityPitchFactor", d.forward_vel)?,
                    lateral_vel: scalar("LateralVelocityRollFactor", d.lateral_vel)?,
                    forward_accel: scalar("ForwardAccelerationPitchFactor", d.forward_accel)?,
                    lateral_accel: scalar("LateralAccelerationRollFactor", d.lateral_accel)?,
                    uniform_axial_damping: scalar("UniformAxialDamping", d.uniform_axial_damping)?,
                    rudder_degree: scalar("RudderCorrectionDegree", d.rudder_degree)?,
                    rudder_rate: scalar("RudderCorrectionRate", d.rudder_rate)?,
                    elevator_degree: scalar("ElevatorCorrectionDegree", d.elevator_degree)?,
                    elevator_rate: scalar("ElevatorCorrectionRate", d.elevator_rate)?,
                    thrust_roll: scalar("ThrustRoll", d.thrust_roll)?,
                    wobble_rate: scalar("ThrustWobbleRate", d.wobble_rate)?,
                    min_wobble: scalar("ThrustMinWobble", d.min_wobble)?,
                    max_wobble: scalar("ThrustMaxWobble", d.max_wobble)?,
                }
            },
            ground_hover: ground_hover.then(|| scalar("MinSpeed", 0.0)).transpose()?,
            thrust: if thrust {
                // LocomotorTemplate::validate heals a THRUST MinSpeed of zero to 0.01.
                let min_speed = scalar("MinSpeed", 0.0)?;
                Some(rgenerals_sim::locomotor::Thrust {
                    max_thrust_angle: scalar("MaxThrustAngle", 0.0)?,
                    min_speed: if min_speed <= 0.0 { 0.01 } else { min_speed },
                    preferred_height: scalar("PreferredHeight", 0.0)?,
                    preferred_height_damping: scalar("PreferredHeightDamping", 1.0)?,
                })
            } else {
                None
            },
        })
    }
    /// Ground movement inputs: SET_NORMAL legs locomotor, CloseEnoughDist, Surfaces
    /// and the bounding circle radius. None without a normal locomotor set.
    pub fn move_spec(&self, name: &str) -> Result<Option<rgenerals_sim::objects::MoveSpec>> {
        let Some(mut spec) = self.move_spec_for(name, "SET_NORMAL")? else {
            return Ok(None);
        };
        // SET_TAXIING (jets and helicopters on the ground).
        spec.taxi = self.move_spec_for(name, "SET_TAXIING")?.map(Box::new);
        spec.panic = self.move_spec_for(name, "SET_PANIC")?.map(Box::new);
        spec.supersonic = self.move_spec_for(name, "SET_SUPERSONIC")?.map(Box::new);
        spec.sluggish = self.move_spec_for(name, "SET_SLUGGISH")?.map(Box::new);
        spec.freefall = self.move_spec_for(name, "SET_FREEFALL")?.map(Box::new);
        spec.wander = self.move_spec_for(name, "SET_WANDER")?.map(Box::new);
        spec.upgraded = self
            .move_spec_for(name, "SET_NORMAL_UPGRADED")
            .ok()
            .flatten()
            .map(Box::new);
        Ok(Some(spec))
    }
    fn move_spec_for(
        &self,
        name: &str,
        set: &str,
    ) -> Result<Option<rgenerals_sim::objects::MoveSpec>> {
        let thing = self.thing(name)?;
        let Some(loco) = thing
            .locomotors
            .iter()
            .find(|s| s.first().is_some_and(|v| v == set))
            .and_then(|s| s.get(1))
            // parseLocomotorSet skips "None": an empty set.
            .filter(|l| !l.eq_ignore_ascii_case("None"))
        else {
            return Ok(None);
        };
        let locomotor = self.set_locomotor(name, set)?;
        if locomotor.thrust.is_some() {
            // Missiles move through MissileAIUpdate, not the ground mover path.
            return Ok(None);
        }
        let blocks = self.catalog.definitions("Locomotor", loco);
        let field = |token: &str| {
            blocks
                .iter()
                .flat_map(|b| b.fields.iter())
                .rev()
                .find(|e| e.token == token)
                .map(|e| &e.value)
        };
        let close_enough = match field("CloseEnoughDist") {
            None => 1.0,
            Some(Value::Real(v)) => *v,
            _ => return Err(Error("unsupported CloseEnoughDist".into())),
        };
        // LocomotorSet::getValidSurfaces: the union over the set's locomotors.
        let mut mask = 0;
        let mut alternates = Vec::new();
        for set_loco in thing
            .locomotors
            .iter()
            .filter(|l| l.first().is_some_and(|v| v == set))
            .flat_map(|l| l.iter().skip(1))
        {
            let blocks = self.catalog.definitions("Locomotor", set_loco);
            let Some(Value::Flags(surfaces)) = blocks
                .iter()
                .flat_map(|b| b.fields.iter())
                .rev()
                .find(|e| e.token == "Surfaces")
                .map(|e| &e.value)
            else {
                return Err(Error("missing locomotor surfaces".into()));
            };
            let mut own = 0;
            for s in surfaces {
                own |= match s.as_str() {
                    "GROUND" => rgenerals_sim::pathfinding::LOCOMOTORSURFACE_GROUND,
                    "RUBBLE" => rgenerals_sim::pathfinding::LOCOMOTORSURFACE_RUBBLE,
                    "AIR" => rgenerals_sim::pathfinding::LOCOMOTORSURFACE_AIR,
                    "CLIFF" => rgenerals_sim::pathfinding::LOCOMOTORSURFACE_CLIFF,
                    "WATER" => rgenerals_sim::pathfinding::LOCOMOTORSURFACE_WATER,
                    _ => return Err(Error(format!("unsupported locomotor surface {s}"))),
                };
            }
            mask |= own;
            alternates.push((own, set_loco.as_str()));
        }
        // LocomotorSet::findLocomotor picks among several locomotors by surface.
        let alternates = if alternates.len() > 1 {
            alternates
                .into_iter()
                .map(|(own, l)| Ok((own, self.locomotor_definition(name, l)?)))
                .collect::<Result<Vec<_>>>()?
        } else {
            Vec::new()
        };
        let g = self.geometry(name)?;
        let bounding_radius = match g.shape {
            rgenerals_sim::partition::Shape::Box => (g.major * g.major + g.minor * g.minor).sqrt(),
            _ => g.major,
        };
        Ok(Some(rgenerals_sim::objects::MoveSpec {
            locomotor,
            crusher: matches!(thing.field("CrusherLevel"), Some(Value::Int(v)) if *v > 0),
            crusher_level: match thing.field("CrusherLevel") {
                Some(Value::Int(v)) => *v,
                _ => 0,
            },
            close_enough,
            close_enough_3d: matches!(field("CloseEnoughDist3D"), Some(Value::Bool(true))),
            group_priority: match field("GroupMovementPriority") {
                None => 1,
                Some(Value::Index(v)) => *v,
                _ => return Err(Error("unsupported GroupMovementPriority".into())),
            },
            surfaces: mask,
            alternates,
            bounding_radius,
            infantry: thing.is_kind_of("INFANTRY"),
            line_of_sight: self.globals.attack_uses_line_of_sight
                && thing.is_kind_of("ATTACK_NEEDS_LINE_OF_SIGHT"),
            taxi: None,
            upgraded: None,
            panic: None,
            supersonic: None,
            sluggish: None,
            freefall: None,
            wander: None,
        }))
    }
    /// One pristine bone position of the default model (`getPristineBonePositions`).
    pub fn pristine_bone(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
        bone: &str,
    ) -> Result<Option<[f32; 3]>> {
        let Some(model) = self.default_model(name)? else {
            return Ok(None);
        };
        let path = format!("art/w3d/{}.w3d", model.to_ascii_lowercase());
        let bones = rgenerals_assets::w3d::pristine_bones(vfs, &path).unwrap_or_default();
        Ok(bones.into_iter().find(|(b, _)| b == bone).map(|(_, p)| p))
    }
    /// GeometryInfo getMaxHeightAbovePosition and getZDeltaToCenterPosition
    /// (template default: sphere, radius/height 1).
    fn player_field(&self, name: &str, token: &str) -> Result<Option<&Value>> {
        let blocks = self.catalog.definitions("PlayerTemplate", name);
        if blocks.is_empty() {
            return Err(Error(format!("missing player template {name}")));
        }
        Ok(blocks
            .iter()
            .flat_map(|b| b.fields.iter())
            .rev()
            .find(|e| e.token == token)
            .map(|e| &e.value))
    }
    /// PlayerTemplate Side.
    pub fn player_side(&self, name: &str) -> Result<String> {
        Ok(self
            .player_field(name, "Side")?
            .and_then(Value::str)
            .unwrap_or_default()
            .to_string())
    }
    /// PlayerTemplate PreferredColor; None without the template.
    pub fn player_color(&self, name: &str) -> Option<[i32; 3]> {
        match self.player_field(name, "PreferredColor").ok()?? {
            Value::Ints(v) if v.len() >= 3 => Some([v[0], v[1], v[2]]),
            _ => None,
        }
    }
    /// PlayerTemplate BaseSide, empty for none.
    pub fn player_base_side(&self, name: &str) -> String {
        self.player_field(name, "BaseSide")
            .ok()
            .flatten()
            .and_then(Value::str)
            .unwrap_or_default()
            .to_string()
    }
    /// PlayerTemplate PlayableSide (`Player::isPlayableSide`; no template is not).
    pub fn player_playable(&self, name: &str) -> bool {
        matches!(
            self.player_field(name, "PlayableSide").ok().flatten(),
            Some(Value::Bool(true))
        )
    }
    /// PlayerTemplate StartingBuilding, the set StartingUnit0..9 and StartMoney.
    pub fn player_template(&self, name: &str) -> Result<(String, Vec<String>, u32)> {
        self.player_field(name, "Side")?;
        let field = |token: &str| self.player_field(name, token).ok().flatten();
        let text = |token: &str| field(token).and_then(Value::str).unwrap_or_default();
        let units = (0..10)
            .map(|i| text(&format!("StartingUnit{i}")).to_string())
            .filter(|u| !u.is_empty())
            .collect();
        // parseStartMoney: one unsigned amount.
        let money = match field("StartMoney") {
            None => 0,
            Some(Value::Tokens(t)) if t.len() == 1 => t[0]
                .parse()
                .map_err(|_| Error(format!("invalid StartMoney {}", t[0])))?,
            Some(v) => return Err(Error(format!("unsupported StartMoney {v:?}"))),
        };
        Ok((text("StartingBuilding").to_string(), units, money))
    }
    /// ThingTemplate PlacementViewAngle (radians).
    pub fn placement_view_angle(&self, name: &str) -> Result<f32> {
        Ok(self
            .thing(name)?
            .field("PlacementViewAngle")
            .and_then(Value::real)
            .unwrap_or(0.0))
    }
    /// AIData's base-building values, `side`'s SkirmishBuildList, its
    /// difficulty's ResourceGatherers and BaseDefenseStructure1 (TAiData: a later list or
    /// SideInfo of a side replaces the earlier one).
    pub fn skirmish_ai(
        &self,
        side: &str,
        difficulty: rgenerals_sim::scripts::Difficulty,
    ) -> Result<(
        rgenerals_sim::objects::skirmish_ai::Rules,
        Vec<rgenerals_sim::objects::skirmish_ai::Structure>,
        i32,
        Option<String>,
    )> {
        use factory::{boolean, int, real};
        let ai: Vec<Entry> = self
            .catalog
            .of_kind("AIData")
            .flat_map(|b| b.fields.iter().cloned())
            .collect();
        let block = |token: &str| {
            ai.iter().rev().find_map(|e| match &e.value {
                Value::Block { args, fields }
                    if e.token == token && args.first().is_some_and(|a| a == side) =>
                {
                    Some(fields.clone())
                }
                _ => None,
            })
        };
        let list = block("SkirmishBuildList")
            .ok_or_else(|| Error(format!("no SkirmishBuildList for side {side}")))?;
        let mut structures = vec![];
        for e in &list {
            let Value::Block { args, fields } = &e.value else {
                return Err(Error("unsupported SkirmishBuildList entry".into()));
            };
            let location = match factory::last(fields, "Location") {
                Some(Value::Reals(v)) if v.len() == 2 => [v[0], v[1]],
                _ => [0.0; 2],
            };
            structures.push(rgenerals_sim::objects::skirmish_ai::Structure {
                template: args.first().cloned().unwrap_or_default(),
                location,
                rebuilds: int(fields, "Rebuilds", 0) as u32,
                angle: real(fields, "Angle", 0.0),
                initially_built: boolean(fields, "InitiallyBuilt", false),
                automatic: boolean(fields, "AutomaticallyBuild", true),
                name: String::new(),
                health: 100,
                unsellable: false,
            });
        }
        let (gatherers, defense) = self.ai_side_info(side, difficulty);
        Ok((self.ai_rules(), structures, gatherers, defense))
    }
    /// The AIData values every AIPlayer reads.
    pub fn ai_rules(&self) -> rgenerals_sim::objects::skirmish_ai::Rules {
        use factory::{boolean, int, real};
        let ai: Vec<Entry> = self
            .catalog
            .of_kind("AIData")
            .flat_map(|b| b.fields.iter().cloned())
            .collect();
        rgenerals_sim::objects::skirmish_ai::Rules {
            structure_seconds: real(&ai, "StructureSeconds", 0.0),
            resources_poor: int(&ai, "Poor", 0),
            resources_wealthy: int(&ai, "Wealthy", 0),
            structures_poor_mod: real(&ai, "StructuresPoorRate", 0.0),
            structures_wealthy_mod: real(&ai, "StructuresWealthyRate", 0.0),
            rebuild_delay_seconds: int(&ai, "RebuildDelayTimeSeconds", 10),
            supply_center_safe_radius: real(&ai, "SupplyCenterSafeRadius", 250.0),
            rotate_skirmish_bases: boolean(&ai, "RotateSkirmishBases", false),
            base_defense_extra_distance: real(&ai, "SkirmishBaseDefenseExtraDistance", 0.0),
        }
    }
    /// A side's AIData SideInfo: its ResourceGatherers for `difficulty` and its
    /// BaseDefenseStructure1 (None without a SideInfo).
    pub fn ai_side_info(
        &self,
        side: &str,
        difficulty: rgenerals_sim::scripts::Difficulty,
    ) -> (i32, Option<String>) {
        use factory::int;
        let info = self
            .catalog
            .of_kind("AIData")
            .flat_map(|b| b.fields.iter())
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .find_map(|e| match &e.value {
                Value::Block { args, fields }
                    if e.token == "SideInfo" && args.first().is_some_and(|a| a == side) =>
                {
                    Some(fields.clone())
                }
                _ => None,
            });
        let field = match difficulty {
            rgenerals_sim::scripts::Difficulty::Easy => "ResourceGatherersEasy",
            rgenerals_sim::scripts::Difficulty::Normal => "ResourceGatherersNormal",
            rgenerals_sim::scripts::Difficulty::Hard => "ResourceGatherersHard",
        };
        let gatherers = info.as_ref().map_or(0, |f| int(f, field, 0));
        let defense = info.map(|f| match factory::last(&f, "BaseDefenseStructure1") {
            Some(Value::Str(t)) => t.clone(),
            Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
            _ => String::new(),
        });
        (gatherers, defense)
    }
    /// AISideInfo SkillSet1..5 of `side`.
    pub fn ai_skill_sets(&self, side: &str) -> Vec<Vec<String>> {
        let ai: Vec<&Entry> = self
            .catalog
            .of_kind("AIData")
            .flat_map(|b| b.fields.iter())
            .collect();
        let Some(info) = ai.iter().rev().find_map(|e| match &e.value {
            Value::Block { args, fields }
                if e.token == "SideInfo" && args.first().is_some_and(|a| a == side) =>
            {
                Some(fields)
            }
            _ => None,
        }) else {
            return vec![];
        };
        (1..=5)
            .map(|n| {
                let token = format!("SkillSet{n}");
                info.iter()
                    .rev()
                    .find_map(|e| match &e.value {
                        Value::Block { fields, .. } if e.token == token => Some(
                            fields
                                .iter()
                                .filter(|f| f.token == "Science")
                                .filter_map(|f| match &f.value {
                                    Value::Str(s) => Some(s.clone()),
                                    Value::Tokens(t) | Value::Strings(t) => t.first().cloned(),
                                    _ => None,
                                })
                                .collect::<Vec<_>>(),
                        ),
                        _ => None,
                    })
                    .unwrap_or_default()
            })
            .collect()
    }
    pub fn team_rules(&self) -> rgenerals_sim::teams::Rules {
        let ai: Vec<Entry> = self
            .catalog
            .of_kind("AIData")
            .flat_map(|b| b.fields.iter().cloned())
            .collect();
        rgenerals_sim::teams::Rules {
            seconds: factory::real(&ai, "TeamSeconds", 10.0),
            poor_rate: factory::real(&ai, "TeamsPoorRate", 1.0),
            wealthy_rate: factory::real(&ai, "TeamsWealthyRate", 1.0),
            resources_to_build: factory::real(&ai, "TeamResourcesToStart", 1.0),
            max_recruit_distance: factory::real(&ai, "MaxRecruitRadius", 500.0),
            attack_priority_distance: factory::real(&ai, "AttackPriorityDistanceModifier", 0.0),
        }
    }
    /// getBoundingSphereRadius.
    pub fn bounding_sphere(&self, name: &str) -> Result<f32> {
        let g = self.geometry(name)?;
        let [height, _] = self.geometry_heights(name)?;
        Ok(rgenerals_sim::projectile::bounds(g.shape, g.major, g.minor, height).sphere)
    }
    pub fn geometry_heights(&self, name: &str) -> Result<[f32; 2]> {
        use rgenerals_sim::partition::Shape;
        let g = self.geometry(name)?;
        let height = self
            .thing(name)?
            .field("GeometryHeight")
            .and_then(Value::real)
            .unwrap_or(1.0);
        Ok(match g.shape {
            Shape::Sphere => [g.major, 0.0],
            _ => [height, height * 0.5],
        })
    }
    /// One pristine bone position of a condition state's model (`findBestInfo` of
    /// exactly that state), else the default model's.
    pub fn state_bone(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
        state: &str,
        bone: &str,
    ) -> Result<Option<[f32; 3]>> {
        let thing = self.thing(name)?;
        let model = thing.draws.iter().find_map(|m| {
            m.module
                .fields
                .iter()
                .find_map(|e| match (&e.token[..], &e.value) {
                    ("ConditionState", Value::Block { args, fields })
                        if args.len() == 1 && args[0].eq_ignore_ascii_case(state) =>
                    {
                        fields.iter().find_map(|f| match (&f.token[..], &f.value) {
                            ("Model", Value::Tokens(t)) if t.len() == 1 => Some(t[0].clone()),
                            _ => None,
                        })
                    }
                    _ => None,
                })
        });
        let Some(model) = model.map_or_else(|| self.default_model(name), |m| Ok(Some(m)))? else {
            return Ok(None);
        };
        let path = format!("art/w3d/{}.w3d", model.to_ascii_lowercase());
        let bones = rgenerals_assets::w3d::pristine_bones(vfs, &path).unwrap_or_default();
        let bone = bone.to_ascii_lowercase();
        Ok(bones.into_iter().find(|(b, _)| *b == bone).map(|(_, p)| p))
    }
    /// The model of the default (or NONE) condition state, if any.
    fn default_model(&self, name: &str) -> Result<Option<String>> {
        let thing = self.thing(name)?;
        Ok(thing.draws.iter().find_map(|m| {
            // The first Model entry; a model named NONE is no model.
            let model = |fields: &[rgenerals_assets::data::Entry]| {
                fields
                    .iter()
                    .find_map(|f| match (&f.token[..], &f.value) {
                        ("Model", Value::Tokens(t)) if t.len() == 1 => Some(t[0].clone()),
                        _ => None,
                    })
                    .filter(|m| !m.eq_ignore_ascii_case("none"))
            };
            m.module
                .fields
                .iter()
                .find_map(|e| match (&e.token[..], &e.value) {
                    ("DefaultConditionState", Value::Block { fields, .. }) => model(fields),
                    ("ConditionState", Value::Block { args, fields })
                        if args.as_slice() == ["NONE"] =>
                    {
                        model(fields)
                    }
                    _ => None,
                })
        }))
    }
    /// `ParkingPlaceBehaviorModuleData` and the default model's parking/runway bones
    /// (`buildInfo`). None when a space or runway bone is missing.
    pub fn parking_spec(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
    ) -> Result<Option<rgenerals_sim::production::ParkingSpec>> {
        use rgenerals_sim::production::{ParkingSpec, Space};
        let thing = self.thing(name)?;
        let Some(m) = thing
            .behaviors
            .iter()
            .find(|m| m.module.name == "ParkingPlaceBehavior")
        else {
            return Ok(None);
        };
        let field = |token: &str| m.module.fields.iter().rev().find(|e| e.token == token);
        let int = |token: &str| match field(token).map(|e| &e.value) {
            Some(Value::Int(n)) => *n,
            _ => 0,
        };
        let real = |token: &str| field(token).and_then(|e| e.value.real()).unwrap_or(0.0);
        let flag = |token: &str| matches!(field(token).map(|e| &e.value), Some(Value::Bool(true)));
        if real("LandingDeckHeightOffset") != 0.0 {
            return Ok(None);
        }
        let Some(model) = self.default_model(name)? else {
            return Ok(None);
        };
        let bones = rgenerals_assets::w3d::pristine_bone_transforms(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )?;
        // Matrix3D::Get_Z_Rotation of the pristine bone.
        let bone = |n: String| {
            bones.iter().find(|(b, _)| *b == n).map(|(_, m)| {
                (
                    [m[0][3], m[1][3], m[2][3]],
                    rgenerals_compat::numeric::atan2(m[1][0], m[0][0]),
                )
            })
        };
        let (rows, cols) = (int("NumRows").max(0), int("NumCols").max(0));
        let mut spaces = vec![];
        for row in 0..rows {
            for col in 0..cols {
                let (r, c) = (row + 1, col + 1);
                let (Some(han), Some(park), Some(prep)) = (
                    bone(format!("runway{c}park{r}han")),
                    bone(format!("runway{c}parking{r}")),
                    bone(format!("runway{c}prep{r}")),
                ) else {
                    return Ok(None);
                };
                spaces.push(Space {
                    hangar: han.0,
                    hangar_angle: han.1,
                    location: park.0,
                    angle: park.1,
                    prep: prep.0,
                    runway: col as usize,
                });
            }
        }
        let mut runways = vec![];
        if flag("HasRunways") {
            for c in 1..=cols {
                let (Some(start), Some(end)) = (
                    bone(format!("runwaystart{c}")),
                    bone(format!("runwayend{c}")),
                ) else {
                    return Ok(None);
                };
                runways.push((start.0, end.0));
            }
        }
        Ok(Some(ParkingSpec {
            heli_park: bone("helipark01".into()),
            spaces,
            runways,
            approach_height: real("ApproachHeight"),
            park_in_hangars: flag("ParkInHangars"),
            heal_amount: real("HealAmountPerSecond"),
            deck: None,
        }))
    }
    /// FlightDeckBehavior's PayloadTemplate, created on the carrier deck.
    pub fn flight_deck_payload(&self, name: &str) -> Result<Option<String>> {
        let thing = self.thing(name)?;
        Ok(thing
            .behaviors
            .iter()
            .filter(|m| m.module.name == "FlightDeckBehavior")
            .flat_map(|m| m.module.fields.iter().rev())
            .find_map(|e| match (&e.token[..], &e.value) {
                ("PayloadTemplate", Value::Str(s)) => Some(s.clone()),
                _ => None,
            }))
    }
    /// `FlightDeckBehaviorModuleData` and the default model's logical bones
    /// (`buildInfo`): an aircraft carrier's parking. None when a bone is missing.
    pub fn flight_deck_spec(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
    ) -> Result<Option<rgenerals_sim::production::ParkingSpec>> {
        use rgenerals_sim::production::{DeckRunway, DeckSpace, DeckSpec, ParkingSpec};
        let thing = self.thing(name)?;
        let Some(m) = thing
            .behaviors
            .iter()
            .find(|m| m.module.name == "FlightDeckBehavior")
        else {
            return Ok(None);
        };
        let field = |token: &str| m.module.fields.iter().rev().find(|e| e.token == token);
        let int = |token: &str| match field(token).map(|e| &e.value) {
            Some(Value::Int(n)) => (*n).max(0) as usize,
            _ => 0,
        };
        let frames = |token: &str| match field(token).map(|e| &e.value) {
            Some(Value::UInt(n)) => *n,
            _ => 0,
        };
        let real = |token: &str| field(token).and_then(|e| e.value.real()).unwrap_or(0.0);
        let names = |token: &str| match field(token).map(|e| &e.value) {
            Some(Value::Strings(v) | Value::Tokens(v)) => v.clone(),
            _ => vec![],
        };
        let Some(model) = self.default_model(name)? else {
            return Ok(None);
        };
        let bones = rgenerals_assets::w3d::pristine_bone_transforms(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )?;
        // getSingleLogicalBonePosition and Matrix3D::Get_Z_Rotation.
        let bone = |n: &str| {
            let n = n.to_ascii_lowercase();
            bones.iter().find(|(b, _)| *b == n).map(|(_, m)| {
                (
                    [m[0][3], m[1][3], m[2][3]],
                    rgenerals_compat::numeric::atan2(m[1][0], m[0][0]),
                )
            })
        };
        let (rows, cols) = (int("NumSpacesPerRunway"), int("NumRunways").min(2));
        let mut spaces = vec![];
        for row in 0..rows {
            for col in 0..cols {
                let names = names(&format!("Runway{}Spaces", col + 1));
                let Some((prep, angle)) = names.get(row).and_then(|n| bone(n)) else {
                    return Ok(None);
                };
                spaces.push(DeckSpace {
                    prep,
                    angle,
                    runway: col,
                });
            }
        }
        let mut runways = vec![];
        for col in 1..=cols {
            let strip = |kind: &str| {
                let names = names(&format!("Runway{col}{kind}"));
                Some((bone(names.first()?)?.0, bone(names.get(1)?)?.0))
            };
            let (Some((start, end)), Some((landing_start, landing_end))) =
                (strip("Takeoff"), strip("Landing"))
            else {
                return Ok(None);
            };
            let list = |kind: &str| -> Option<Vec<([f32; 3], f32)>> {
                names(&format!("Runway{col}{kind}"))
                    .iter()
                    .map(|n| bone(n))
                    .collect()
            };
            let (Some(taxi), Some(creation)) = (list("Taxi"), list("Creation")) else {
                return Ok(None);
            };
            runways.push(DeckRunway {
                start,
                end,
                landing_start,
                landing_end,
                taxi: taxi.iter().map(|b| b.0).collect(),
                start_angle: creation.first().map_or(0.0, |b| b.1),
                creation: creation.iter().map(|b| b.0).collect(),
            });
        }
        let payload = match field("PayloadTemplate").map(|e| &e.value) {
            Some(Value::Str(s)) => s.clone(),
            _ => String::new(),
        };
        Ok(Some(ParkingSpec {
            heli_park: None,
            spaces: vec![],
            runways: vec![],
            approach_height: real("ApproachHeight"),
            park_in_hangars: false,
            heal_amount: real("HealAmountPerSecond"),
            deck: Some(Box::new(DeckSpec {
                spaces,
                runways,
                payload,
                deck_offset: real("LandingDeckHeightOffset"),
                cleanup_frames: frames("ParkingCleanupPeriod"),
                human_follow_frames: frames("HumanFollowPeriod"),
                replacement_frames: frames("ReplacementDelay"),
                dock_animation_frames: frames("DockAnimationDelay"),
                launch_wave_frames: frames("LaunchWaveDelay"),
                launch_ramp_frames: frames("LaunchRampDelay"),
                lower_ramp_frames: frames("LowerRampDelay"),
                catapult_fire_frames: frames("CatapultFireDelay"),
            })),
        }))
    }
    /// `ParkingPlaceBehavior`'s HeliPark01 bone (pristine position and Z rotation of
    /// the default model), where helipad aircraft are created.
    pub fn heli_park(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
    ) -> Result<Option<([f32; 3], f32)>> {
        let Some(model) = self.default_model(name)? else {
            return Ok(None);
        };
        let bones = rgenerals_assets::w3d::pristine_bone_transforms(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )?;
        // Matrix3D::Get_Z_Rotation.
        Ok(bones.iter().find(|(b, _)| b == "helipark01").map(|(_, m)| {
            (
                [m[0][3], m[1][3], m[2][3]],
                rgenerals_compat::numeric::atan2(m[1][0], m[0][0]),
            )
        }))
    }
    /// `Drawable::getPristineBonePositions(prefix, 1, ..., max)`: the default model's
    /// PREFIX01.. bones up to the first missing one, as positions and Z rotations.
    pub fn numbered_bones(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
        prefix: &str,
        max: usize,
    ) -> Result<Vec<([f32; 3], f32)>> {
        let Some(model) = self.default_model(name)? else {
            return Ok(vec![]);
        };
        let bones = rgenerals_assets::w3d::pristine_bone_transforms(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )?;
        let prefix = prefix.to_ascii_lowercase();
        Ok((1..=max)
            .map_while(|i| {
                let m = bones
                    .iter()
                    .find(|(b, _)| *b == format!("{prefix}{i:02}"))?
                    .1;
                Some((
                    [m[0][3], m[1][3], m[2][3]],
                    rgenerals_compat::numeric::atan2(m[1][0], m[0][0]),
                ))
            })
            .collect())
    }
    /// ChinookCombatDropState pristine RopeStart and RopeEnd transforms.
    pub fn rappel_bones(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
    ) -> Result<Vec<([f32; 3], rgenerals_sim::matrix::Matrix)>> {
        let Some(model) = self.default_model(name)? else {
            return Ok(vec![]);
        };
        let bones = rgenerals_assets::w3d::pristine_bone_transforms(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )?;
        Ok((1..=32)
            .map_while(|i| {
                let start = bones
                    .iter()
                    .find(|(b, _)| *b == format!("ropestart{i:02}"))?
                    .1;
                let end = bones
                    .iter()
                    .find(|(b, _)| *b == format!("ropeend{i:02}"))?
                    .1;
                Some((
                    [start[0][3], start[1][3], start[2][3]],
                    rgenerals_sim::matrix::Matrix(end),
                ))
            })
            .collect())
    }
    /// The pristine position of TURRET_MAIN's bone (the default condition state's
    /// `Turret`), as `getProjectileLaunchOffset` returns it; the origin without one.
    pub fn turret_bone(&self, vfs: &VirtualFileSystem, name: &str) -> Result<[f32; 3]> {
        let thing = self.thing(name)?;
        let bone = thing.draws.iter().find_map(|m| {
            m.module
                .fields
                .iter()
                .find_map(|e| match (&e.token[..], &e.value) {
                    ("DefaultConditionState", Value::Block { fields, .. }) => Some(fields),
                    ("ConditionState", Value::Block { args, fields })
                        if args.as_slice() == ["NONE"] =>
                    {
                        Some(fields)
                    }
                    _ => None,
                })
        });
        let bone = bone.and_then(|fields| {
            fields
                .iter()
                .rev()
                .find_map(|f| match (&f.token[..], &f.value) {
                    ("Turret", Value::Tokens(t)) => t.first().map(|b| b.to_lowercase()),
                    _ => None,
                })
        });
        let (Some(bone), Some(model)) = (bone, self.default_model(name)?) else {
            return Ok([0.0; 3]);
        };
        let bones = rgenerals_assets::w3d::pristine_bone_transforms(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )?;
        Ok(bones
            .iter()
            .find(|(b, _)| *b == bone)
            .map_or([0.0; 3], |(_, m)| [m[0][3], m[1][3], m[2][3]]))
    }
    /// The condition states whose own model's FIREPOINTnn positions differ from
    /// `default` (`OpenContain::putObjAtNextFirePoint` reads the current state).
    pub fn fire_point_states(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
        default: &[[f32; 3]],
    ) -> Result<Vec<rgenerals_sim::objects::FirePointState>> {
        let mut out = vec![];
        for (conditions, fields) in logic_states(self.thing(name)?) {
            let Some(model) = state_model(&fields) else {
                continue;
            };
            let bones = rgenerals_assets::w3d::pristine_bone_transforms(
                vfs,
                &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
            )?;
            let points: Vec<[f32; 3]> = (1..)
                .map_while(|i| {
                    let bone = format!("firepoint{i:02}");
                    bones
                        .iter()
                        .find(|(b, _)| *b == bone)
                        .map(|(_, m)| [m[0][3], m[1][3], m[2][3]])
                })
                .collect();
            out.push((conditions, points));
        }
        if out.iter().all(|(_, p)| p == default) {
            out.clear();
        }
        Ok(out)
    }
    /// `OpenContain::exitObjectViaDoor`'s pristine ExitStart/ExitEnd bone positions
    /// (numbered 01.. when there are several paths), from the default model.
    /// Also returns the FIREPOINT01.. positions (`getMultiLogicalBonePosition`).
    pub fn exit_bones(
        &self,
        vfs: &VirtualFileSystem,
        name: &str,
        paths: i32,
    ) -> Result<ContainBones> {
        let Some(model) = self.default_model(name)? else {
            return Ok((vec![([0.0; 3], [0.0; 3]); paths.max(0) as usize], vec![]));
        };
        let bones = rgenerals_assets::w3d::pristine_bone_transforms(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )?;
        let find = |n: &str| {
            bones
                .iter()
                .find(|(b, _)| b == n)
                .map(|(_, m)| [m[0][3], m[1][3], m[2][3]])
        };
        let fire_points: Vec<[f32; 3]> = (1..)
            .map_while(|i| find(&format!("firepoint{i:02}")))
            .collect();
        let mut out = vec![];
        for i in 1..=paths.max(0) {
            let suffix = if paths > 1 {
                format!("{i:02}")
            } else {
                String::new()
            };
            // Object::getSingleLogicalBonePosition falls back to the object's
            // position separately for each missing bone.
            out.push((
                find(&format!("exitstart{suffix}")).unwrap_or([0.0; 3]),
                find(&format!("exitend{suffix}")).unwrap_or([0.0; 3]),
            ));
        }
        Ok((out, fire_points))
    }
    /// `GarrisonContain::loadGarrisonPoints`: FIREPOINTnn of the models drawn for
    /// GARRISONED, DAMAGED GARRISONED and REALLYDAMAGED GARRISONED. The drawable's
    /// condition matching is reduced to an exact flag-set match, then the set without
    /// GARRISONED, then the default state. Also returns `loadStationGarrisonPoints`'
    /// STATIONnn positions of the pristine GARRISONED model.
    pub fn garrison_points(&self, vfs: &VirtualFileSystem, name: &str) -> Result<GarrisonBones> {
        let thing = self.thing(name)?;
        let states: Vec<(Vec<String>, String)> = thing
            .draws
            .iter()
            .flat_map(|m| m.module.fields.iter())
            .filter_map(|e| match (&e.token[..], &e.value) {
                ("ConditionState" | "DefaultConditionState", Value::Block { args, fields }) => {
                    let model = fields.iter().find_map(|f| match (&f.token[..], &f.value) {
                        ("Model", Value::Tokens(t)) if t.len() == 1 => Some(t[0].clone()),
                        _ => None,
                    })?;
                    let mut flags: Vec<String> =
                        args.iter().filter(|a| *a != "NONE").cloned().collect();
                    flags.sort();
                    Some((flags, model))
                }
                _ => None,
            })
            .collect();
        let find = |flags: &[&str]| {
            let mut want: Vec<String> = flags.iter().map(|f| f.to_string()).collect();
            want.sort();
            states
                .iter()
                .find(|(f, _)| *f == want)
                .map(|(_, m)| m.clone())
        };
        let mut out: [Vec<[f32; 3]>; 3] = Default::default();
        let mut stations = vec![];
        for (i, damage) in [None, Some("DAMAGED"), Some("REALLYDAMAGED")]
            .into_iter()
            .enumerate()
        {
            let with: Vec<&str> = damage.into_iter().chain(["GARRISONED"]).collect();
            let without: Vec<&str> = damage.into_iter().collect();
            let Some(model) = find(&with).or_else(|| find(&without)).or_else(|| find(&[])) else {
                continue;
            };
            let bones = rgenerals_assets::w3d::pristine_bone_transforms(
                vfs,
                &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
            )?;
            let bone = |n: &str| {
                bones
                    .iter()
                    .find(|(b, _)| b == n)
                    .map(|(_, m)| [m[0][3], m[1][3], m[2][3]])
            };
            out[i] = (1..)
                .map_while(|k| bone(&format!("firepoint{k:02}")))
                .collect();
            if i == 0 {
                stations = (1..)
                    .map_while(|k| bone(&format!("station{k:02}")))
                    .collect();
            }
        }
        Ok((out, stations))
    }
    /// Launch data and geometry height of one template (see `ProjectileSpec`).
    pub fn projectile_spec(
        &self,
        vfs: &VirtualFileSystem,
        template: &ThingTemplate,
    ) -> Result<rgenerals_sim::objects::ProjectileSpec> {
        let thing = self.thing(&template.name)?;
        let height = thing
            .field("GeometryHeight")
            .and_then(Value::real)
            .unwrap_or(1.0);
        // Weapon slots that launch projectiles (PRIMARY, SECONDARY, TERTIARY).
        let launches: Vec<bool> = (0..3)
            .map(|slot| {
                template
                    .weapon_sets
                    .iter()
                    .filter_map(|s| s.definitions.as_ref())
                    .any(|d| d.slot(slot).is_some_and(|w| w.projectile.is_some()))
            })
            .collect();
        // A MissileAIUpdate template flies on its THRUST locomotor.
        let missile_locomotor = if template
            .modules
            .iter()
            .any(|m| matches!(m.data, rgenerals_sim::objects::ModuleData::Missile { .. }))
        {
            self.ground_locomotor(&template.name)
                .ok()
                .filter(|l| l.thrust.is_some())
        } else {
            None
        };
        let barrels = self.barrels(vfs, template, None);
        let empty = rgenerals_sim::objects::ProjectileSpec {
            launch: None,
            extra_launch: [None, None],
            height,
            barrels,
            missile_locomotor,
            variants: vec![],
        };
        if !launches.contains(&true) {
            // A weaponless launcher (the Nuke Silo) fires temp projectile weapons from
            // its PRIMARY launch bone.
            let primary_bone = thing.draws.iter().any(|m| {
                m.module.fields.iter().any(|e| match &e.value {
                    Value::Block { fields, .. } => fields.iter().any(|e| {
                        e.token == "WeaponLaunchBone"
                            && matches!(&e.value, Value::Tokens(t) if t.first().is_some_and(|s| s == "PRIMARY"))
                    }),
                    _ => false,
                })
            });
            if !primary_bone {
                return Ok(empty);
            }
            let Ok([launch, a, b]) =
                self.launch_specs(vfs, template, thing, &[true, false, false], None)
            else {
                return Ok(empty);
            };
            // MissileLauncherBuildingUpdate's door states: the Nuke Silo's open door
            // launches from its raised missile's RockPos (PRISTINE_BONE_POS_IN_FINAL_FRAME).
            let mut variants = vec![];
            for (conditions, fields) in logic_states(thing) {
                if !conditions.iter().any(|c| c.starts_with("DOOR_1_")) {
                    continue;
                }
                if let Ok(own) =
                    self.launch_specs(vfs, template, thing, &[true, false, false], Some(&fields))
                    && own != [launch.clone(), a.clone(), b.clone()]
                {
                    variants.push(rgenerals_sim::objects::LaunchVariant {
                        conditions,
                        launch: own,
                        barrels: empty.barrels,
                    });
                }
            }
            return Ok(rgenerals_sim::objects::ProjectileSpec {
                launch,
                extra_launch: [a, b],
                variants,
                ..empty
            });
        }
        let [launch, a, b] = self.launch_specs(vfs, template, thing, &launches, None)?;
        // W3DModelDraw::getProjectileLaunchOffset reads the current condition state
        // (findBestInfo): a weapon set, rider or damage state launches from its own
        // model's bones (the Marauder's crate-upgraded twin barrels, the Scud's crate
        // warhead bones, a really damaged Crusader's AVLeopard_D turret).
        let mut variants = vec![];
        for (conditions, fields) in logic_states(thing) {
            let Ok(own) = self.launch_specs(vfs, template, thing, &launches, Some(&fields)) else {
                continue;
            };
            variants.push(rgenerals_sim::objects::LaunchVariant {
                conditions,
                launch: own,
                barrels: self.barrels(vfs, template, Some(&fields)),
            });
        }
        // Every state launching as the default one needs no variants.
        if variants.iter().all(|v| {
            v.launch == [launch.clone(), a.clone(), b.clone()] && v.barrels == empty.barrels
        }) {
            variants.clear();
        }
        Ok(rgenerals_sim::objects::ProjectileSpec {
            launch,
            extra_launch: [a, b],
            variants,
            ..empty
        })
    }
    /// The launch data of each slot in `launches` from the model draw's default
    /// condition state.
    fn launch_specs(
        &self,
        vfs: &VirtualFileSystem,
        template: &ThingTemplate,
        thing: &rgenerals_assets::data::ThingTemplate,
        launches: &[bool],
        variant: Option<&[Entry]>,
    ) -> Result<[Option<rgenerals_sim::projectile::LaunchSpec>; 3]> {
        use rgenerals_sim::matrix::Matrix;
        use rgenerals_sim::projectile::LaunchSpec;
        // Without a model draw, state or model (a mod's invisible turret) there are no
        // bones: every weapon launches from the object's origin.
        let origin = || {
            [0, 1, 2].map(|slot| {
                launches[slot].then(|| LaunchSpec {
                    bone: Matrix(rgenerals_sim::matrix::IDENTITY.0),
                    barrels: vec![],
                    turret_position: [0.0; 3],
                    pitch_position: [0.0; 3],
                    art_angle: 0.0,
                    art_pitch: 0.0,
                })
            })
        };
        // W3DModelDraw's default ConditionState: the tank draw's model and bone names.
        let Some(module) = thing.draws.iter().find(|m| {
            matches!(
                m.module.name.as_str(),
                "W3DModelDraw"
                    | "W3DTruckDraw"
                    | "W3DTankDraw"
                    | "W3DTankTruckDraw"
                    | "W3DOverlordTankDraw"
                    | "W3DOverlordAircraftDraw"
                    | "W3DDependencyModelDraw"
            )
        }) else {
            return Ok(origin());
        };
        let state = module
            .module
            .fields
            .iter()
            .find_map(|e| match (&e.token[..], &e.value) {
                ("DefaultConditionState", Value::Block { fields, .. }) => Some(fields),
                ("ConditionState", Value::Block { args, fields })
                    if args.as_slice() == ["NONE"] =>
                {
                    Some(fields)
                }
                _ => None,
            });
        let Some(state) = variant.or(state.map(Vec::as_slice)) else {
            return Ok(origin());
        };
        let tokens = |token: &str| -> Option<Vec<String>> {
            state.iter().rev().find_map(|e| match &e.value {
                Value::Tokens(t) if e.token == token => Some(t.clone()),
                _ => None,
            })
        };
        let angle = |token: &str| {
            state
                .iter()
                .rev()
                .find(|e| e.token == token)
                .and_then(|e| e.value.real())
                .unwrap_or(0.0)
        };
        let Some(model) = state_model(state) else {
            return Ok(origin());
        };
        let turret_bone = tokens("Turret").and_then(|t| t.first().map(|b| b.to_lowercase()));
        let pitch_bone = tokens("TurretPitch").and_then(|t| t.first().map(|b| b.to_lowercase()));
        let bones = rgenerals_assets::w3d::pristine_bone_transforms(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )?;
        let find = |name: &str| bones.iter().find(|(n, _)| n == name).map(|(_, m)| *m);
        let position = |name: Option<String>| -> Result<[f32; 3]> {
            match name {
                None => Ok([0.0; 3]),
                Some(n) => find(&n)
                    .map(|m| [m[0][3], m[1][3], m[2][3]])
                    .ok_or_else(|| Error(format!("{}: turret bone {n} not found", template.name))),
            }
        };
        let launch = |slot: usize| -> Result<Option<LaunchSpec>> {
            if !launches[slot] {
                return Ok(None);
            }
            let slot_name = ["PRIMARY", "SECONDARY", "TERTIARY"][slot];
            // A weapon set upgrade's bones may live only in its own condition state.
            let all_states = module.module.fields.iter().flat_map(|e| match &e.value {
                Value::Block { fields, .. } => fields.as_slice(),
                _ => &[],
            });
            let declares = |fields: &[Entry]| {
                fields
                    .iter()
                    .filter(|e| e.token == "WeaponLaunchBone")
                    .find_map(|e| match &e.value {
                        Value::Tokens(t) if t.len() == 2 && t[0] == slot_name => {
                            Some(t[1].to_lowercase())
                        }
                        _ => None,
                    })
            };
            let launch_bone = declares(state)
                .or_else(|| declares(&all_states.clone().cloned().collect::<Vec<_>>()))
                .unwrap_or_default();
            // validateWeaponBarrelInfo: numbered bones first, then the unadorned name.
            // The upgraded state's model is not loaded here: such a bone launches from
            // the object's origin. A weaponless launcher's bone comes from the pristine
            // model of the first state declaring it (the original reads the current,
            // animated state).
            let mut bone = find(&format!("{launch_bone}01")).or_else(|| find(&launch_bone));
            // validateWeaponBarrelInfo's numbered barrels: one per index while any of
            // the slot's fire FX, recoil, muzzle flash or launch bones has it, each
            // launching from its own numbered launch bone (else the model origin).
            let names: Vec<String> = [
                "WeaponFireFXBone",
                "WeaponRecoilBone",
                "WeaponMuzzleFlash",
                "WeaponLaunchBone",
            ]
            .iter()
            .filter_map(|token| {
                state.iter().rev().find_map(|e| match &e.value {
                    Value::Tokens(t) if e.token == *token && t.len() == 2 && t[0] == slot_name => {
                        Some(t[1].to_lowercase())
                    }
                    _ => None,
                })
            })
            .collect();
            let mut barrels: Vec<Matrix> = (1..=99)
                .take_while(|i| names.iter().any(|n| find(&format!("{n}{i:02}")).is_some()))
                .map(|i| {
                    let m = (!launch_bone.is_empty())
                        .then(|| find(&format!("{launch_bone}{i:02}")))
                        .flatten();
                    Matrix(m.unwrap_or(rgenerals_sim::matrix::IDENTITY.0))
                })
                .collect();
            if barrels.len() < 2 {
                barrels.clear();
            }
            // The original reads the drawable's current, animated state
            // (validateCachedBones): the firing state's model, posed at its first
            // animation's start frame. The Scud Storm's raised missiles launch from
            // their own model's bone at its MANUAL animation's start frame; infantry
            // aim from their USING_WEAPON animation's pose, not the skeleton's base
            // pose with its arms out.
            // A condition state matched at the shot (`variant`) poses its own model
            // at its own first animation.
            let pose = match variant {
                Some(fields) => Some((None, first_animation(fields), pristine_final_frame(fields))),
                None => firing_model(&module.module.fields, slot),
            };
            if let Some((firing, clip, last)) = pose {
                let own = firing.as_ref().filter(|f| !f.eq_ignore_ascii_case(&model));
                let posed = clip.as_deref().and_then(|c| c.split_once('.'));
                if own.is_some() || posed.is_some() {
                    let path =
                        format!("art/w3d/{}.w3d", own.unwrap_or(&model).to_ascii_lowercase());
                    // W3DModelDraw skips an animation it cannot find (a mod's missing
                    // clip): the model keeps its unposed bones.
                    let clip = posed
                        .map(|(_, clip)| format!("art/w3d/{}.w3d", clip.to_ascii_lowercase()))
                        .filter(|clip| vfs.source(clip).is_ok());
                    let bones = match clip {
                        Some(clip) => rgenerals_assets::w3d::animation::bone_transforms_at(
                            vfs, &path, &clip, last,
                        )?,
                        None => rgenerals_assets::w3d::pristine_bone_transforms(vfs, &path)?,
                    };
                    let find = |name: &str| bones.iter().find(|(n, _)| n == name).map(|(_, m)| *m);
                    bone = find(&format!("{launch_bone}01"))
                        .or_else(|| find(&launch_bone))
                        .or(bone);
                    // validateWeaponBarrelInfo reads the barrels from the same posed
                    // model (the Scud Storm's nine raised missiles).
                    barrels = (1..=99)
                        .take_while(|i| names.iter().any(|n| find(&format!("{n}{i:02}")).is_some()))
                        .map(|i| {
                            let m = (!launch_bone.is_empty())
                                .then(|| find(&format!("{launch_bone}{i:02}")))
                                .flatten();
                            Matrix(m.unwrap_or(rgenerals_sim::matrix::IDENTITY.0))
                        })
                        .collect();
                    if barrels.len() < 2 {
                        barrels.clear();
                    }
                }
            }
            let weaponless = !template
                .weapon_sets
                .iter()
                .filter_map(|s| s.definitions.as_ref())
                .any(|d| (0..3).any(|k| d.slot(k).is_some()));
            if bone.is_none() && weaponless {
                let model = module.module.fields.iter().find_map(|e| match &e.value {
                    Value::Block { fields, .. } if declares(fields).is_some() => {
                        fields.iter().find_map(|e| match (&e.token[..], &e.value) {
                            ("Model", Value::Tokens(t)) if t.len() == 1 => Some(t[0].clone()),
                            _ => None,
                        })
                    }
                    _ => None,
                });
                if let Some(model) = model {
                    let bones = rgenerals_assets::w3d::pristine_bone_transforms(
                        vfs,
                        &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
                    )?;
                    let find = |name: &str| bones.iter().find(|(n, _)| n == name).map(|(_, m)| *m);
                    bone = find(&format!("{launch_bone}01")).or_else(|| find(&launch_bone));
                }
            }
            let bone = bone.unwrap_or(rgenerals_sim::matrix::IDENTITY.0);
            Ok(Some(LaunchSpec {
                bone: Matrix(bone),
                barrels,
                turret_position: position(turret_bone.clone())?,
                pitch_position: position(pitch_bone.clone())?,
                art_angle: angle("TurretArtAngle"),
                art_pitch: angle("TurretArtPitch"),
            }))
        };
        Ok([launch(0)?, launch(1)?, launch(2)?])
    }
    /// `ModelConditionInfo::validateWeaponBarrelInfo` for the first model draw's
    /// default condition state: barrels 01.. while any of the numbered fire FX,
    /// recoil, muzzle flash or launch bones exists, else one barrel for an
    /// unadorned bone. Each slot also carries its weapon's ShotsPerBarrel.
    fn barrels(
        &self,
        vfs: &VirtualFileSystem,
        template: &ThingTemplate,
        variant: Option<&[Entry]>,
    ) -> [rgenerals_sim::objects::Barrels; 3] {
        use rgenerals_sim::objects::Barrels;
        let mut out = [Barrels::default(); 3];
        let Some(thing) = self.thing(&template.name).ok() else {
            return out;
        };
        let Some(mut model) = template.draw.as_ref().map(|d| d.model.to_ascii_lowercase()) else {
            return out;
        };
        if let Some(own) = variant.and_then(state_model) {
            model = own.to_ascii_lowercase();
        }
        let state: Vec<&Entry> = if let Some(v) = variant {
            v.iter().collect()
        } else {
            thing
                .draws
                .iter()
                .take(1)
                .flat_map(|d| d.module.fields.iter())
                .flat_map(|e| match (&e.token[..], &e.value) {
                    ("DefaultConditionState", Value::Block { fields, .. }) => {
                        fields.iter().collect()
                    }
                    ("ConditionState", Value::Block { args, fields })
                        if args.as_slice() == ["NONE"] =>
                    {
                        fields.iter().collect()
                    }
                    _ => vec![],
                })
                .collect()
        };
        let bones = rgenerals_assets::w3d::pristine_bones(vfs, &format!("art/w3d/{model}.w3d"))
            .unwrap_or_default();
        let has = |n: &str| bones.iter().any(|(b, _)| b == n);
        for (slot, barrels) in out.iter_mut().enumerate() {
            let slot_name = ["PRIMARY", "SECONDARY", "TERTIARY"][slot];
            let names: Vec<String> = [
                "WeaponFireFXBone",
                "WeaponRecoilBone",
                "WeaponMuzzleFlash",
                "WeaponLaunchBone",
            ]
            .iter()
            .filter_map(|token| {
                state.iter().rev().find_map(|e| match &e.value {
                    Value::Tokens(t) if e.token == *token && t.len() == 2 && t[0] == slot_name => {
                        Some(t[1].to_ascii_lowercase())
                    }
                    _ => None,
                })
            })
            .collect();
            let numbered = (1..=99)
                .take_while(|i| names.iter().any(|n| has(&format!("{n}{i:02}"))))
                .count() as u32;
            barrels.count = if numbered > 0 {
                numbered
            } else {
                u32::from(names.iter().any(|n| has(n)))
            };
            // The default set's weapon in the slot, else the first set's that has one.
            let weapon = template
                .default_weapons()
                .and_then(|d| d.slot(slot))
                .or_else(|| {
                    template
                        .weapon_sets
                        .iter()
                        .filter_map(|s| s.definitions.as_ref())
                        .find_map(|d| d.slot(slot))
                })
                .map(|w| w.weapon.clone());
            barrels.shots = weapon
                .and_then(|w| crate::definitions::weapon_fields(&self.catalog, &w))
                .and_then(|fields| {
                    fields
                        .iter()
                        .rev()
                        .find(|e| e.token == "ShotsPerBarrel")
                        .and_then(|e| match e.value {
                            Value::Int(n) => Some(n.max(0) as u32),
                            Value::UInt(n) => Some(n),
                            _ => None,
                        })
                })
                .unwrap_or(1);
        }
        out
    }
    pub fn physics(&self, name: &str) -> Result<Option<rgenerals_sim::physics::Definition>> {
        let thing = self.thing(name)?;
        let Some(m) = thing
            .behaviors
            .iter()
            .find(|m| m.module.name == "PhysicsBehavior")
        else {
            return Ok(None);
        };
        let field = |token| {
            m.module
                .fields
                .iter()
                .rev()
                .find(|e| e.token == token)
                .map(|e| &e.value)
        };
        let flag = |token| matches!(field(token), Some(Value::Bool(true)));
        let scalar = |token, default| -> Result<f32> {
            match field(token) {
                None => Ok(default),
                Some(Value::Real(v)) => Ok(*v),
                Some(Value::Tokens(t)) if t.len() == 1 => rgenerals_assets::ini::scan_real(&t[0]),
                _ => Err(Error(format!(
                    "unsupported physics scalar {token} for {name}"
                ))),
            }
        };
        let friction = |token, default| -> Result<f32> {
            if field(token).is_none() {
                Ok(default)
            } else {
                Ok(scalar(token, 0.0)? * (1.0_f32 / 30.0))
            }
        };
        let height = scalar("MinFallHeightForDamage", 40.0)?;
        Ok(Some(rgenerals_sim::physics::Definition {
            mass: scalar("Mass", 1.0)?,
            gravity: self.globals.gravity,
            forward_friction: friction("ForwardFriction", 0.15)?,
            lateral_friction: friction("LateralFriction", 0.15)?,
            aerodynamic_friction: friction("AerodynamicFriction", 0.0)?,
            min_fall_speed: (2.0 * self.globals.gravity * height).abs().sqrt(),
            fall_damage_factor: scalar("FallHeightDamageFactor", 1.0)?,
            allow_bounce: flag("AllowBouncing"),
            kill_when_resting: flag("KillWhenRestingOnGround"),
            pitch_roll_yaw_factor: scalar("PitchRollYawFactor", 2.0)?,
            center_of_mass_offset: scalar("CenterOfMassOffset", 0.0)?,
            ground_stiffness: self.globals.ground_stiffness,
            no_collide_force: matches!(field("AllowCollideForce"), Some(Value::Bool(false))),
            shock: [
                scalar("ShockResistance", 0.0)?,
                scalar("ShockMaxYaw", rgenerals_sim::physics::DEFAULT_SHOCK[1])?,
                scalar("ShockMaxPitch", rgenerals_sim::physics::DEFAULT_SHOCK[2])?,
                scalar("ShockMaxRoll", rgenerals_sim::physics::DEFAULT_SHOCK[3])?,
            ],
        }))
    }
    /// AIData WallHeight.
    pub fn wall_height(&self) -> f32 {
        self.globals.wall_height
    }
    /// GeometryInfo INI setters assign fields independently (changing Geometry
    /// does not normalize minor radius as GeometryInfo::set would).
    pub fn geometry(&self, name: &str) -> Result<rgenerals_sim::partition::Geometry> {
        use rgenerals_sim::partition::{Geometry, Shape};
        let thing = self.thing(name)?;
        let shape = match thing.field("Geometry") {
            None | Some(Value::Index(0)) => Shape::Sphere,
            Some(Value::Index(1)) => Shape::Cylinder,
            Some(Value::Index(2)) => Shape::Box,
            _ => return Err(Error(format!("unsupported geometry for {name}"))),
        };
        let real = |token| thing.field(token).and_then(Value::real).unwrap_or(1.0);
        Ok(Geometry {
            shape,
            small: matches!(thing.field("GeometryIsSmall"), Some(Value::Bool(true))),
            major: real("GeometryMajorRadius"),
            minor: real("GeometryMinorRadius"),
        })
    }
    pub(crate) fn thing(&self, name: &str) -> Result<&rgenerals_assets::data::ThingTemplate> {
        self.things
            .get(name)
            .ok_or_else(|| Error(format!("missing object definition {name}")))
    }
    fn missile_without_thrust(&self, shell: &str) -> bool {
        let missile = self.thing(shell).is_ok_and(|t| {
            t.behaviors
                .iter()
                .any(|m| m.module.name == "MissileAIUpdate")
        });
        // An inert locomotor applies no force, so physics alone flies the shell.
        let inert = |l: &rgenerals_sim::locomotor::Definition| {
            [l.speed, l.acceleration, l.braking, l.turn_rate]
                .iter()
                .all(|v| *v == 0.0)
                && l.air.as_ref().is_none_or(|a| a.lift == 0.0)
        };
        missile
            && self
                .ground_locomotor(shell)
                .is_ok_and(|l| l.thrust.is_none() && !inert(&l))
    }
    pub fn load_unit(&mut self, name: &str) -> Result<&ThingTemplate> {
        if !self.templates.contains_key(name) {
            let mut template = factory::template(&self.catalog, &self.globals, self.thing(name)?)?;
            // MissileAIUpdate shells fly only on a THRUST locomotor here; a set firing
            // one on another locomotor (a mod's free-falling grenade) is not ported.
            for set in &mut template.weapon_sets {
                let shells: Vec<String> = (set.definitions.iter())
                    .flat_map(|d| d.slots.iter().flatten())
                    .filter_map(|w| w.projectile.as_ref().map(|p| p.template.clone()))
                    .collect();
                if let Some(shell) = shells.iter().find(|s| self.missile_without_thrust(s)) {
                    set.definitions = None;
                    set.unported = Some(format!("missile {shell} flies without THRUST"));
                }
            }
            self.templates.insert(name.to_owned(), template);
        }
        Ok(&self.templates[name])
    }
}
/// TheWeaponSlotTypeNamesLookupList.
fn slot_index(name: &str) -> usize {
    match name {
        "SECONDARY" => 1,
        "TERTIARY" => 2,
        _ => 0,
    }
}
fn token(value: &Value) -> Option<&str> {
    match value {
        Value::Tokens(t) if t.len() == 1 => Some(&t[0]),
        _ => None,
    }
}
/// validateTurretInfo's bones of the default state (TURRET slot one).
fn draw_turret(fields: &[Entry]) -> Option<rgenerals_sim::objects::DrawTurret> {
    let default_state = fields.iter().find_map(|e| match (&e.token[..], &e.value) {
        ("DefaultConditionState", Value::Block { fields, .. }) => Some(fields),
        ("ConditionState", Value::Block { args, fields }) if args.as_slice() == ["NONE"] => {
            Some(fields)
        }
        _ => None,
    });
    default_state.and_then(|state| {
        let bone = |name: &str| {
            state
                .iter()
                .rev()
                .find(|f| f.token == name)
                .and_then(|f| token(&f.value))
                .map(str::to_owned)
        };
        let angle = |name: &str| {
            state
                .iter()
                .rev()
                .find(|f| f.token == name)
                .and_then(|f| f.value.real())
                .unwrap_or(0.0)
        };
        let (angle_bone, pitch_bone) = (bone("Turret"), bone("TurretPitch"));
        (angle_bone.is_some() || pitch_bone.is_some()).then(|| rgenerals_sim::objects::DrawTurret {
            angle_bone,
            pitch_bone,
            art_angle: angle("TurretArtAngle"),
            art_pitch: angle("TurretArtPitch"),
        })
    })
}
/// Shared ModelConditionInfo projection for the body and auxiliary scaffolds.
fn condition_draw(fields: &[Entry]) -> Result<DrawData> {
    // parseConditionState: normal states copy the default state's model; aliases add
    // flag sets to the previous state; transitions do not take part in matching.
    let mut condition_models: Vec<rgenerals_sim::objects::ConditionModel> = vec![];
    let mut transitions = vec![];
    let mut ignore_conditions = vec![];
    let mut default_state: Option<rgenerals_sim::objects::ConditionModel> = None;
    let flag_names = |v: &Value| -> Vec<String> {
        match v {
            Value::Tokens(t) | Value::Strings(t) | Value::Flags(t) => t.clone(),
            Value::Block { args, .. } => args.clone(),
            Value::Str(s) => s.split_whitespace().map(str::to_owned).collect(),
            _ => vec![],
        }
    };
    // parseConditionState's fields for model selection: Model, and ShowSubObject /
    // HideSubObject (parseShowHideSubObject: None clears, a listed name flips).
    let apply = |state: &mut rgenerals_sim::objects::ConditionModel,
                 fields: &[Entry]|
     -> Result<()> {
        let mut copied_animations = true;
        for f in fields {
            match f.token.as_str() {
                "Model" => {
                    if let Some(m) = token(&f.value) {
                        state.model = if m.eq_ignore_ascii_case("None") {
                            String::new()
                        } else {
                            m.to_owned()
                        };
                    }
                }
                "WeaponLaunchBone" | "WeaponHideShowBone" | "WeaponFireFXBone"
                | "WeaponRecoilBone" | "WeaponMuzzleFlash" => {
                    let values = flag_names(&f.value);
                    if let [slot, name] = values.as_slice()
                        && let Some(index) = rgenerals_assets::data::table::names(
                            "TheWeaponSlotTypeNames",
                        )
                        .and_then(|names| names.iter().position(|n| n.eq_ignore_ascii_case(slot)))
                    {
                        let bones = match f.token.as_str() {
                            "WeaponLaunchBone" => &mut state.projectile_launch,
                            "WeaponHideShowBone" => &mut state.projectile_hide_show,
                            "WeaponFireFXBone" => &mut state.fire_fx,
                            "WeaponRecoilBone" => &mut state.recoil,
                            _ => &mut state.muzzle,
                        };
                        bones[index] = if name.eq_ignore_ascii_case("None") {
                            String::new()
                        } else {
                            name.to_ascii_lowercase()
                        };
                    }
                }
                "ParticleSysBone" => {
                    let values = flag_names(&f.value);
                    if let [bone, system] = values.as_slice()
                        && !system.eq_ignore_ascii_case("None")
                    {
                        state
                            .particles
                            .push((bone.to_ascii_lowercase(), system.clone()));
                    }
                }
                "Animation" | "IdleAnimation" => {
                    if copied_animations {
                        state.animations.clear();
                        copied_animations = false;
                    }
                    let values = flag_names(&f.value);
                    let distance = values
                        .get(1)
                        .map(|v| rgenerals_assets::ini::scan_real(v))
                        .transpose()?
                        .unwrap_or(0.0);
                    let repeats = values
                        .get(2)
                        .map(|v| rgenerals_assets::ini::scan_int(v))
                        .transpose()?
                        .unwrap_or(1)
                        .max(1);
                    if let Some(name) = values.first().filter(|n| !n.eq_ignore_ascii_case("None")) {
                        for _ in 0..repeats {
                            state
                                .animations
                                .push(rgenerals_sim::objects::DrawAnimation {
                                    name: name.to_ascii_lowercase(),
                                    idle: f.token == "IdleAnimation",
                                    distance,
                                });
                        }
                    }
                }
                "AnimationMode" => {
                    if let Value::Index(i) = f.value
                        && let Some(mode) = rgenerals_assets::data::table::names("TheAnimModeNames")
                            .and_then(|names| names.get(i as usize))
                    {
                        state.animation_mode = (*mode).into();
                    }
                }
                "Flags" => {
                    state.animation_flags = rgenerals_assets::data::objects::apply_flags(
                        &state.animation_flags,
                        &flag_names(&f.value),
                        rgenerals_assets::data::table::names("ACBitsNames").unwrap_or_default(),
                    )
                }
                "AnimationSpeedFactorRange" => {
                    let values = flag_names(&f.value);
                    if values.len() == 2 {
                        state.speed_factor = [
                            rgenerals_assets::ini::scan_real(&values[0])?,
                            rgenerals_assets::ini::scan_real(&values[1])?,
                        ];
                    } else if let Value::Reals(values) = &f.value
                        && let [lo, hi] = values.as_slice()
                    {
                        state.speed_factor = [*lo, *hi];
                    }
                }
                // parseBoneNameKey bones, m_turrets[0] and AltTurret's m_turrets[1];
                // angles already in radians.
                "Turret" | "TurretPitch" | "AltTurret" | "AltTurretPitch" => {
                    let bone = token(&f.value).map(str::to_owned);
                    let turret = if f.token.starts_with("Alt") {
                        &mut state.alt_turret
                    } else {
                        &mut state.turret
                    };
                    if f.token.ends_with("Pitch") {
                        turret.pitch_bone = bone;
                    } else {
                        turret.angle_bone = bone;
                    }
                }
                "TurretArtAngle" | "TurretArtPitch" | "AltTurretArtAngle" | "AltTurretArtPitch" => {
                    let angle = f.value.real().unwrap_or(0.0);
                    let turret = if f.token.starts_with("Alt") {
                        &mut state.alt_turret
                    } else {
                        &mut state.turret
                    };
                    if f.token.ends_with("Pitch") {
                        turret.art_pitch = angle;
                    } else {
                        turret.art_angle = angle;
                    }
                }
                "TransitionKey" | "WaitForStateToFinishIfPossible" => {
                    let key = token(&f.value)
                        .filter(|k| !k.eq_ignore_ascii_case("None"))
                        .map(str::to_ascii_lowercase);
                    if f.token == "TransitionKey" {
                        state.transition_key = key;
                    } else {
                        state.finish_key = key;
                    }
                }
                "ShowSubObject" | "HideSubObject" => {
                    let hide = f.token == "HideSubObject";
                    let names = flag_names(&f.value);
                    if names
                        .first()
                        .is_some_and(|n| n.eq_ignore_ascii_case("None"))
                    {
                        state.hide_show.clear();
                        continue;
                    }
                    for name in names.iter().map(|n| n.to_ascii_lowercase()) {
                        match state.hide_show.iter_mut().find(|(n, _)| *n == name) {
                            Some(entry) => entry.1 = hide,
                            None => state.hide_show.push((name, hide)),
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    };
    for e in fields {
        match (e.token.as_str(), &e.value) {
            ("DefaultConditionState", Value::Block { fields, .. }) => {
                let mut state = rgenerals_sim::objects::ConditionModel {
                    flags: vec![vec![]],
                    ..Default::default()
                };
                apply(&mut state, fields)?;
                default_state = Some(state.clone());
                condition_models.push(state);
            }
            ("ConditionState", Value::Block { args, fields }) => {
                let mut state = default_state.clone().unwrap_or_default();
                state.flags = vec![args.iter().filter(|a| *a != "NONE").cloned().collect()];
                apply(&mut state, fields)?;
                condition_models.push(state);
            }
            ("TransitionState", Value::Block { args, fields }) if args.len() == 2 => {
                let mut state = default_state.clone().unwrap_or_default();
                state.flags.clear();
                state.transition_key = None;
                state.finish_key = None;
                state.transition =
                    Some((args[0].to_ascii_lowercase(), args[1].to_ascii_lowercase()));
                apply(&mut state, fields)?;
                transitions.push(state);
            }
            ("AliasConditionState", v) => {
                if let Some(last) = condition_models.last_mut() {
                    last.flags
                        .push(flag_names(v).into_iter().filter(|a| a != "NONE").collect());
                }
            }
            ("IgnoreConditionStates", v) => ignore_conditions = flag_names(v),
            _ => {}
        }
    }
    let model = condition_models
        .iter()
        .find(|s| !s.model.is_empty())
        .map_or_else(String::new, |s| s.model.clone());
    let feedback = fields
        .iter()
        .filter(|f| f.token == "ProjectileBoneFeedbackEnabledSlots")
        .fold(vec![], |flags, f| {
            rgenerals_assets::data::objects::apply_flags(
                &flags,
                &flag_names(&f.value),
                rgenerals_assets::data::table::names("TheWeaponSlotTypeNames").unwrap_or_default(),
            )
        });
    let projectile_feedback = std::array::from_fn(|i| {
        rgenerals_assets::data::table::names("TheWeaponSlotTypeNames")
            .and_then(|names| names.get(i))
            .is_some_and(|name| feedback.iter().any(|f| f == name))
    });
    // parseStaticGameLODLevel's names in StaticGameLODLevel order.
    let min_lod = fields
        .iter()
        .rfind(|f| f.token == "MinLODRequired")
        .and_then(|f| f.value.str().or_else(|| token(&f.value)))
        .and_then(|s| {
            ["LOW", "MEDIUM", "HIGH", "CUSTOM"]
                .iter()
                .position(|n| n.eq_ignore_ascii_case(s))
        })
        .unwrap_or(0) as u8;
    Ok(DrawData {
        min_lod,
        projectile_feedback,
        turret: draw_turret(fields),
        animated_particles: crate::factory::boolean(
            fields,
            "ParticlesAttachedToAnimatedBones",
            false,
        ),
        recoil: rgenerals_sim::objects::DrawRecoil {
            initial: crate::factory::real(fields, "InitialRecoilSpeed", 2.0),
            maximum: crate::factory::real(fields, "MaxRecoilDistance", 3.0),
            damping: crate::factory::real(fields, "RecoilDamping", 0.4),
            settle: crate::factory::real(fields, "RecoilSettleSpeed", 0.065),
        },
        animations_require_power: crate::factory::boolean(fields, "AnimationsRequirePower", true),
        supply_bone_prefix: fields
            .iter()
            .rfind(|f| f.token == "SupplyBonePrefix")
            .and_then(|f| f.value.str().or_else(|| token(&f.value)))
            .and_then(|p| p.split_whitespace().next())
            .map(str::to_owned),
        attach_bone: fields
            .iter()
            .rfind(|f| f.token == "AttachToBoneInContainer")
            .and_then(|f| f.value.str().or_else(|| token(&f.value)))
            .map(str::to_owned),
        attach_to_bone: fields
            .iter()
            .rfind(|f| f.token == "AttachToBoneInAnotherModule")
            .and_then(|f| f.value.str().or_else(|| token(&f.value)))
            .map(str::to_ascii_lowercase),
        model,
        condition_models,
        transitions,
        ignore_conditions,
        ..Default::default()
    })
}

/// The client update that makes `draw`'s module follow animated bones with its
/// ParticleSysBone systems.
pub const ANIMATED_BONE_UPDATE: &str = "AnimatedParticleSysBoneClientUpdate";

/// W3DModelDraw and the subclasses `draw` reads.
pub const MODEL_DRAWS: &[&str] = &[
    "W3DModelDraw",
    "W3DTruckDraw",
    "W3DTankDraw",
    "W3DTankTruckDraw",
    "W3DOverlordTankDraw",
    "W3DOverlordTruckDraw",
    "W3DOverlordAircraftDraw",
    "W3DDependencyModelDraw",
    "W3DScienceModelDraw",
    "W3DPoliceCarDraw",
    "W3DSupplyDraw",
];

/// Default model and plain primary-weapon animation of the first W3DModelDraw (or
/// subclass: truck, tank, Overlord, supply pile).
pub fn draw(thing: &rgenerals_assets::data::ThingTemplate) -> Result<Option<DrawData>> {
    let Some(module) = thing
        .draws
        .iter()
        .find(|m| MODEL_DRAWS.contains(&m.module.name.as_str()))
    else {
        return Ok(None);
    };
    let mut model = None;
    let mut animation = None;
    let mut mode = None;
    let mut firing_only = false;
    let mut fire_key = None;
    let mut finish_key = None;
    let mut moving = None;
    let mut dying = None;
    let (mut damaged_model, mut rubble_model) = (None, None);
    let DrawData {
        animations_require_power,
        projectile_feedback,
        recoil,
        animated_particles,
        condition_models,
        transitions,
        ignore_conditions,
        supply_bone_prefix,
        turret,
        attach_bone,
        ..
    } = condition_draw(&module.module.fields)?;
    let vehicle = draw_vehicle(&module.module.name, &module.module.fields);
    let mut idle_animation = None;
    let mut moving_count = 0;
    for e in &module.module.fields {
        let Value::Block { args, fields } = &e.value else {
            continue;
        };
        let state: &[Entry] = fields;
        if e.token == "DefaultConditionState"
            || (e.token == "ConditionState" && args.as_slice() == ["NONE"])
        {
            if let Some(m) = state
                .iter()
                .filter(|f| f.token == "Model")
                .find_map(|f| token(&f.value))
            {
                model = Some(m.to_owned());
            }
            idle_animation = idle_animation.or_else(|| {
                state
                    .iter()
                    .filter(|f| matches!(f.token.as_str(), "IdleAnimation" | "Animation"))
                    .find_map(|f| match &f.value {
                        Value::Tokens(t) => t.first().cloned(),
                        Value::Str(s) => Some(s.clone()),
                        _ => None,
                    })
            });
        } else if e.token == "ConditionState" && args.len() == 1 && args[0] == "REALLYDAMAGED" {
            damaged_model = state
                .iter()
                .filter(|f| f.token == "Model")
                .find_map(|f| token(&f.value))
                .map(str::to_owned);
        } else if e.token == "ConditionState" && args.len() == 1 && args[0] == "RUBBLE" {
            rubble_model = state
                .iter()
                .filter(|f| f.token == "Model")
                .find_map(|f| token(&f.value))
                .map(str::to_owned);
        } else if e.token == "ConditionState" && args.len() == 1 && args[0] == "DYING" {
            // First clip is an explicit preview boundary (Drawable's client random
            // animation selection is not part of this simulation checkpoint).
            dying = state
                .iter()
                .filter(|f| f.token == "Animation")
                .find_map(|f| token(&f.value))
                .map(str::to_owned);
        } else if e.token == "ConditionState" && args.len() == 1 && args[0] == "MOVING" {
            // Animation = name [DistanceCovered] (INI::scanReal, default 0).
            for f in state.iter().filter(|f| f.token == "Animation") {
                let Value::Tokens(t) = &f.value else { continue };
                let distance = match t.get(1) {
                    Some(d) => rgenerals_assets::ini::scan_real(d)?,
                    None => 0.0,
                };
                // Several MOVING animations are a client random choice (unported):
                // leave such templates without a run clip.
                moving_count += 1;
                moving = t.first().map(|name| (name.clone(), distance));
            }
        } else if e.token == "ConditionState" && args.as_slice() == ["BETWEEN_FIRING_SHOTS_A"] {
            finish_key = state
                .iter()
                .find(|f| f.token == "WaitForStateToFinishIfPossible")
                .and_then(|f| token(&f.value))
                .map(str::to_owned);
        } else if e.token == "ConditionState"
            && args.len() == 1
            && matches!(args[0].as_str(), "USING_WEAPON_A" | "FIRING_A")
        {
            // Random firing clip choice is outside the plain single-clip subset,
            // just as multiple MOVING clips are. Do not reject the whole roster.
            if args[0] == "FIRING_A" {
                let clips: Vec<_> = state.iter().filter(|f| f.token == "Animation").collect();
                if clips.len() != 1 || token(&clips[0].value).is_none() {
                    continue;
                }
            }
            // FIRING_A is more specific than USING_WEAPON_A in Drawable matching.
            if firing_only && args[0] == "USING_WEAPON_A" {
                continue;
            }
            firing_only = args[0] == "FIRING_A";
            animation = None;
            mode = None;
            fire_key = state
                .iter()
                .find(|f| f.token == "TransitionKey")
                .and_then(|f| token(&f.value))
                .map(str::to_owned);
            for f in state {
                match f.token.as_str() {
                    "Animation" => {
                        let name = token(&f.value).filter(|_| animation.is_none());
                        animation = Some(
                            name.ok_or_else(|| Error("ambiguous primary animation".into()))?
                                .to_owned(),
                        );
                    }
                    "AnimationMode" => {
                        if let Value::Index(i) = f.value {
                            let names = rgenerals_assets::data::table::names("TheAnimModeNames")
                                .unwrap_or_default();
                            mode = names.get(i as usize).map(|n| (*n).to_owned());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    // `Model = None` draws nothing (invisible markers).
    let model = model.filter(|m| !m.eq_ignore_ascii_case("None"));
    // AnimatedParticleSysBoneClientUpdate::clientUpdate: the first draw module with
    // an ObjectDrawInterface (this one) repositions its bone systems every frame.
    let animated_particles = animated_particles
        || thing
            .client_updates
            .iter()
            .any(|m| m.module.name == ANIMATED_BONE_UPDATE);
    Ok(model.map(|model| DrawData {
        min_lod: 0,
        animations_require_power,
        projectile_feedback,
        recoil,
        animated_particles,
        turret,
        model,
        primary_animation: animation,
        primary_mode: mode,
        primary_firing_only: firing_only,
        primary_finish_between: fire_key
            .zip(finish_key)
            .is_some_and(|(a, b)| a.eq_ignore_ascii_case(&b)),
        moving_animation: moving.filter(|_| moving_count == 1),
        idle_animation,
        damaged_model,
        rubble_model,
        condition_models,
        transitions,
        ignore_conditions,
        dying_animation: dying,
        supply_bone_prefix,
        vehicle,
        attach_bone,
        attach_to_bone: None,
        // W3DScienceModelDraw: drawn only for players with RequiredScience.
        required_science: (module.module.name == "W3DScienceModelDraw")
            .then(|| {
                module
                    .module
                    .fields
                    .iter()
                    .rfind(|f| f.token == "RequiredScience")
                    .and_then(|f| f.value.str().or_else(|| token(&f.value)))
                    .map(str::to_owned)
            })
            .flatten(),
        asset_scale: 1.0,
        ok_to_change_color: module
            .module
            .fields
            .iter()
            .rfind(|f| f.token == "OkToChangeModelColor")
            .is_some_and(|f| matches!(f.value, Value::Bool(true))),
    }))
}
/// W3DTruckDrawModuleData's and W3DTankDrawModuleData's fields of the drawing module.
fn draw_vehicle(module: &str, fields: &[Entry]) -> Option<rgenerals_sim::objects::DrawVehicle> {
    use rgenerals_sim::objects::{DrawTank, DrawTruck, DrawVehicle};
    let text = |name: &str| {
        fields
            .iter()
            .rfind(|f| f.token == name)
            .and_then(|f| f.value.str().or_else(|| token(&f.value)))
            .unwrap_or_default()
            .to_owned()
    };
    let real = |name, default| crate::factory::real(fields, name, default);
    let pair = |side: &str| [text(&format!("Left{side}")), text(&format!("Right{side}"))];
    let truck = || {
        Box::new(DrawTruck {
            dust: text("Dust"),
            dirt: text("DirtSpray"),
            powerslide: text("PowerslideSpray"),
            tires: [
                pair("FrontTireBone"),
                pair("RearTireBone"),
                [text("MidLeftFrontTireBone"), text("MidRightFrontTireBone")],
                [text("MidLeftRearTireBone"), text("MidRightRearTireBone")],
                [text("MidLeftMidTireBone"), text("MidRightMidTireBone")],
            ],
            rotation: real("TireRotationMultiplier", 0.0),
            powerslide_rotation: real("PowerslideRotationAddition", 0.0),
            police: false,
            cab: text("CabBone"),
            trailer: if text("CabBone").is_empty() {
                String::new()
            } else {
                text("TrailerBone")
            },
            // The module data constructor leaves these unset; every stock truck
            // with a cab sets them.
            cab_rotation: real("CabRotationMultiplier", 0.0),
            trailer_rotation: real("TrailerRotationMultiplier", 0.0),
            damping: real("RotationDamping", 0.0),
        })
    };
    let tank = || {
        let d = DrawTank::default();
        let name = |token: &str, default: &str| {
            if fields.iter().any(|f| f.token == token) {
                text(token)
            } else {
                default.to_owned()
            }
        };
        DrawTank {
            debris: [
                name("TreadDebrisLeft", &d.debris[0]),
                name("TreadDebrisRight", &d.debris[1]),
            ],
            rate: real("TreadAnimationRate", d.rate),
            pivot_fraction: real("TreadPivotSpeedFraction", d.pivot_fraction),
            drive_fraction: real("TreadDriveSpeedFraction", d.drive_fraction),
        }
    };
    match module {
        "W3DTruckDraw" | "W3DOverlordTruckDraw" => Some(DrawVehicle::Truck(truck())),
        "W3DPoliceCarDraw" => {
            let mut t = truck();
            t.police = true;
            Some(DrawVehicle::Truck(t))
        }
        "W3DTankDraw" | "W3DOverlordTankDraw" => Some(DrawVehicle::Tank(tank())),
        // MidLeftMidTireBone is not one of its fields.
        "W3DTankTruckDraw" => {
            let mut t = truck();
            t.tires[4] = Default::default();
            Some(DrawVehicle::TankTruck(t, tank()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgenerals_assets::install;
    /// Local integration: BridgeBehavior's die effects look up their bones in the
    /// dead bridge's RUBBLE model. The Tsing Ma bridge's CMTsingMa_a has
    /// EXPLOSION01 but no EXPLOSION02, which then plays at the object's position.
    #[test]
    fn tsing_ma_rubble_model_holds_its_die_effect_bones() {
        let Some(install) = install::local() else {
            return;
        };
        let mut session = crate::Session::default();
        let vfs = session.mount(&install).unwrap();
        let store = Store::new(vfs).unwrap();
        let bone = |name: &str| {
            store
                .state_bone(vfs, "TsingMaLandmarkBridge", "RUBBLE", name)
                .unwrap()
        };
        assert!(bone("Explosion01").is_some());
        assert!(bone("Splash01").is_some());
        assert_eq!(bone("Explosion02"), None);
    }
    /// Local integration with the ShockWave mod: its America Helipad lists
    /// ParkingPlaceBehavior before a DefaultProductionExitUpdate, and
    /// getObjectExitInterface takes the first, so helicopters leave by the HeliPark01
    /// bone and the pad heals them.
    #[test]
    fn shockwave_helipad_exits_by_its_parking_place() {
        let shockwave =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Mods/ShockWave");
        let Some(install) = install::local().filter(|_| shockwave.is_dir()) else {
            return;
        };
        let install = install.with_mod(&shockwave).unwrap();
        let mut session = crate::Session::default();
        let vfs = session.mount(&install).unwrap();
        let store = Store::new(vfs).unwrap();
        let spec = store
            .production_spec(vfs, "AirF_AmericaHelipad")
            .unwrap()
            .unwrap();
        let rgenerals_sim::production::Exit::Parking(parking) = spec.exit else {
            panic!("{:?}", spec.exit);
        };
        assert!(parking.heli_park.is_some());
    }
    /// Local integration: the paradrop and Daisy Cutter planes' TransportContain
    /// ExitBone (WeaponA01, the bomb bay) is in their default models, so riders leave
    /// from it rather than from the plane's origin.
    #[test]
    fn transport_planes_have_their_exit_bone() {
        let Some(install) = install::local() else {
            return;
        };
        let mut session = crate::Session::default();
        let vfs = session.mount(&install).unwrap();
        let store = Store::new(vfs).unwrap();
        for plane in [
            "AmericaJetCargoPlane",
            "AmericaJetB52",
            "ChinaJetCargoPlane",
        ] {
            let bone = store.state_bone(vfs, plane, "", "WeaponA01").unwrap();
            assert!(bone.is_some_and(|b| b != [0.0; 3]), "{plane}: {bone:?}");
        }
    }
    /// Local integration: the stock launchers' NIGHT and SNOW models keep the default
    /// model's launch bones, so the client-only conditions a shot does not hold move
    /// no stock launch.
    #[test]
    fn stock_night_and_snow_launchers_keep_their_launch_bones() {
        let Some(install) = install::local() else {
            return;
        };
        let mut session = crate::Session::default();
        let vfs = session.mount(&install).unwrap();
        let store = Store::new(vfs).unwrap();
        // Every stock weapon carrier with NIGHT, SNOW or GARRISONED states.
        let launchers = [
            "AmericaAircraftCarrier",
            "GLASneakAttackTunnelNetwork",
            "GLASneakAttackTunnelNetworkStart",
            "Chem_GLASneakAttackTunnelNetwork",
            "Demo_GLABarracks",
            "TechArtilleryPlatform",
        ];
        let mut compared = 0;
        for name in launchers {
            let thing = store.thing(name).unwrap();
            let mut bones = vec![];
            for m in &thing.draws {
                for e in &m.module.fields {
                    if let ("DefaultConditionState", Value::Block { fields, .. }) =
                        (&e.token[..], &e.value)
                    {
                        for f in fields {
                            if let ("WeaponLaunchBone", Value::Tokens(t)) = (&f.token[..], &f.value)
                                && let Some(bone) = t.get(1)
                            {
                                bones.extend([bone.clone(), format!("{bone}01")]);
                            }
                        }
                    }
                }
            }
            for bone in &bones {
                let Some(day) = store.state_bone(vfs, name, "", bone).unwrap() else {
                    continue;
                };
                for state in ["NIGHT", "SNOW", "CAPTURED", "GARRISONED"] {
                    if let Some(other) = store.state_bone(vfs, name, state, bone).unwrap() {
                        assert_eq!(other, day, "{name} {state} {bone}");
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 0);
    }
    /// Local integration: the GarrisonGun drawable draws its EXGunBrrl barrel always
    /// and its EXMzlFlash muzzle flash only in FIRING_A (its default state has none).
    #[test]
    fn garrison_gun_draws_a_barrel_and_a_firing_flash() {
        let Some(install) = install::local() else {
            return;
        };
        let mut session = crate::Session::default();
        let vfs = session.mount(&install).unwrap();
        let store = Store::new(vfs).unwrap();
        let bar = store.control_bar(vfs, &[]);
        let models: Vec<(&str, Vec<&str>)> = bar
            .garrison_gun
            .iter()
            .map(|d| {
                let states = d
                    .condition_models
                    .iter()
                    .map(|c| c.model.as_str())
                    .collect();
                (d.model.as_str(), states)
            })
            .collect();
        assert_eq!(
            models,
            [
                ("EXGunBrrl", vec!["EXGunBrrl", "EXGunBrrl"]),
                ("EXMzlFlash", vec!["", "EXMzlFlash"])
            ],
            "{models:?}"
        );
    }
    /// Local integration: the Overlord's PassengersInTurret fire point sits 15 behind
    /// its TURRET01 bone, about which it turns with the turret.
    #[test]
    fn overlord_fire_point_sits_behind_its_turret_bone() {
        let Some(install) = install::local() else {
            return;
        };
        let mut session = crate::Session::default();
        let vfs = session.mount(&install).unwrap();
        let store = Store::new(vfs).unwrap();
        let (_, points) = store.exit_bones(vfs, "ChinaTankOverlord", 1).unwrap();
        let pivot = store.turret_bone(vfs, "ChinaTankOverlord").unwrap();
        assert_eq!(
            (points.len(), pivot[2] > 10.0),
            (1, true),
            "{points:?} {pivot:?}"
        );
        assert!(
            (points[0][0] - pivot[0] + 15.0).abs() < 0.01,
            "{points:?} {pivot:?}"
        );
    }
    #[test]
    fn named_templates_share_cached_data_and_reject_unknown_blocks() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../target/test-templates/{}",
            std::process::id()
        ));
        let zh = root.join("zh");
        let generals = root.join("generals");
        std::fs::create_dir_all(zh.join("data/ini/object")).unwrap();
        std::fs::create_dir_all(&generals).unwrap();
        let object = |unit: &str, health: u32| {
            format!(
                "Object {unit}\nBody = ActiveBody body\nMaxHealth = {health}\nInitialHealth = {health}\nEnd\nBehavior = AIUpdateInterface ai\nEnd\nWeaponSet\nConditions = None\nWeapon = PRIMARY gun\nEnd\nArmorSet\nConditions = None\nArmor = armor\nEnd\nGeometry = CYLINDER\nGeometryMajorRadius = 7\nDraw = W3DModelDraw draw\nProjectileBoneFeedbackEnabledSlots = PRIMARY TERTIARY\nDefaultConditionState\nWeaponLaunchBone = PRIMARY WeaponA\nWeaponLaunchBone = SECONDARY Rack\nWeaponHideShowBone = PRIMARY Missile\nModel = MODEL\nHideSubObject = Turret Barrel\nIdleAnimation = MODEL.IDLE 0 2\nAnimationMode = ONCE\nTransitionKey = IDLE\nFlags = START_FRAME_FIRST\nEnd\nConditionState = USING_WEAPON_A\nAnimation = MODEL.FIRE\nAnimationMode = LOOP\nTransitionKey = FIRE\nFlags = +MAINTAIN_FRAME_ACROSS_STATES\nShowSubObject = TURRET\nEnd\nAliasConditionState = FIRING_A\nConditionState = DAMAGED\nWeaponHideShowBone = PRIMARY None\nWeaponLaunchBone = SECONDARY DamagedRack\nHideSubObject = None\nShowSubObject = Hatch\nAnimation = None\nAnimation = MODEL.HURT 12.5 0\nAnimationMode = ONCE_BACKWARDS\nAnimationSpeedFactorRange = 0.5 1.5\nWaitForStateToFinishIfPossible = FIRE\nEnd\nTransitionState = IDLE FIRE\nAnimation = MODEL.TURN 0 3\nEnd\nEnd\nEnd\n"
            )
        };
        std::fs::write(
            zh.join("data/ini/object/units.ini"),
            object("First", 180).replace(
                "Draw = W3DModelDraw draw\n",
                "Draw = W3DModelDraw draw\nAnimationsRequirePower = No\n",
            ) + &object("Second", 300),
        )
        .unwrap();
        std::fs::write(zh.join("data/ini/weapon.ini"),"Weapon gun\nPrimaryDamage = 5\nDelayBetweenShots = 100\nClipReloadTime = 700\nClipSize = 3\nDamageType = SMALL_ARMS\nAttackRange = 100\nEnd\n").unwrap();
        std::fs::write(
            zh.join("data/ini/armor.ini"),
            "Armor armor\nArmor = Default 100%\nEnd\n",
        )
        .unwrap();
        let vfs = VirtualFileSystem::mount(
            &rgenerals_assets::install::Installation::new(&zh, &generals).unwrap(),
        )
        .unwrap();
        let mut store = Store::new(&vfs).unwrap();
        let initial_health = |t: &ThingTemplate| {
            t.modules.iter().find_map(|m| match m.data {
                rgenerals_sim::objects::ModuleData::ActiveBody { initial_health, .. } => {
                    Some(initial_health)
                }
                _ => None,
            })
        };
        let first = store.load_unit("First").unwrap();
        assert_eq!(initial_health(first), Some(180.0));
        assert!(!first.draw.as_ref().unwrap().animations_require_power);
        // Source-derived parseShowHideSubObject: default inheritance, case-insensitive
        // replacement in place, aliases, and None clearing the inherited list.
        let states = &first.draw.as_ref().unwrap().condition_models;
        assert_eq!(
            states[0].hide_show,
            [("turret".into(), true), ("barrel".into(), true)]
        );
        assert_eq!(
            states[1].hide_show,
            [("turret".into(), false), ("barrel".into(), true)]
        );
        assert_eq!(states[1].flags[1], ["FIRING_A"]);
        assert_eq!(
            first.draw.as_ref().unwrap().projectile_feedback,
            [true, false, true]
        );
        assert_eq!(states[0].projectile_launch, ["weapona", "rack", ""]);
        assert_eq!(states[1].projectile_hide_show, ["missile", "", ""]);
        assert_eq!(states[2].projectile_hide_show, ["", "", ""]);
        assert_eq!(states[2].projectile_launch, ["weapona", "damagedrack", ""]);
        assert_eq!(
            first.draw.as_ref().unwrap().transitions[0].projectile_hide_show[0],
            "missile"
        );

        assert_eq!(states[2].hide_show, [("hatch".into(), false)]);
        assert_eq!(states[0].animations.len(), 2);
        assert!(
            states[0]
                .animations
                .iter()
                .all(|a| a.idle && a.name == "model.idle")
        );
        assert_eq!(
            states[1].animations.len(),
            1,
            "first Animation replaces inherited idle list"
        );
        assert_eq!(states[1].animations[0].name, "model.fire");
        assert_eq!(
            states[1].animation_flags,
            ["START_FRAME_FIRST", "MAINTAIN_FRAME_ACROSS_STATES"]
        );
        assert_eq!(
            states[2].animations.len(),
            1,
            "None clears, and repeats below one clamp to one"
        );
        assert_eq!(states[2].animations[0].distance, 12.5);
        assert_eq!(states[2].animation_mode, "ONCE_BACKWARDS");
        assert_eq!(states[2].speed_factor, [0.5, 1.5]);
        assert_eq!(states[2].finish_key.as_deref(), Some("fire"));
        let transition = &first.draw.as_ref().unwrap().transitions[0];
        assert_eq!(transition.transition, Some(("idle".into(), "fire".into())));
        assert!(transition.flags.is_empty());
        assert_eq!(
            transition.transition_key, None,
            "transitions clear default's keys"
        );
        assert_eq!(transition.animations.len(), 3);
        assert_eq!(transition.animations[0].name, "model.turn");

        assert_eq!(
            first.draw.as_ref().unwrap().primary_animation.as_deref(),
            Some("MODEL.FIRE")
        );
        // Object::Object helpers precede the template's Body and AI modules.
        let tags: Vec<_> = first.modules.iter().map(|m| m.data.tag()).collect();
        assert_eq!(tags[0], "ModuleTag_SMCHelper");
        assert_eq!(&tags[tags.len() - 2..], ["body", "ai"]);
        assert!(matches!(
            first.modules.last().unwrap().data,
            rgenerals_sim::objects::ModuleData::AiUpdate { .. }
        ));
        let address = first as *const ThingTemplate;
        assert_eq!(store.load_unit("First").unwrap() as *const _, address);
        assert_eq!(
            initial_health(store.load_unit("Second").unwrap()),
            Some(300.0)
        );
        assert!(
            store
                .load_unit("Second")
                .unwrap()
                .draw
                .as_ref()
                .unwrap()
                .animations_require_power
        );
        assert!(store.load_unit("Missing").is_err());
        assert_eq!(store.partition_cell_size(), 0.0);
        assert_eq!(
            store.geometry("First").unwrap(),
            rgenerals_sim::partition::Geometry {
                shape: rgenerals_sim::partition::Shape::Cylinder,
                small: false,
                major: 7.0,
                minor: 1.0,
            }
        );
        // Zero Hour's block table has no ChildObject: INI::load rejects it.
        std::fs::write(
            zh.join("data/ini/object/child.ini"),
            "ChildObject Child First\nEnd\n",
        )
        .unwrap();
        let vfs = VirtualFileSystem::mount(
            &rgenerals_assets::install::Installation::new(&zh, &generals).unwrap(),
        )
        .unwrap();
        let error = Store::new(&vfs).err().unwrap().0;
        assert!(error.contains("unknown block 'ChildObject'"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpawnClass {
    /// ThingTemplate::isBridge: a landmark bridge.
    pub bridge: bool,
    /// KINDOF_WALK_ON_TOP_OF_WALL: a wall piece of the pathfinder's wall layer.
    pub wall: bool,
    pub optimized_tree: bool,
    pub prop: bool,
    pub fluff: bool,
    pub shrubbery: bool,
}

/// The model draw's condition states keyed only by the model conditions the logic's
/// bone reads follow here (weapon set and rider flags, DAMAGED and REALLYDAMAGED),
/// in file order, each with its conditions and its effective fields:
/// `parseConditionState` starts a state as a copy of DefaultConditionState when there
/// is one, and an AliasConditionState adds another condition set to the state before it.
fn logic_states(thing: &rgenerals_assets::data::ThingTemplate) -> Vec<(Vec<String>, Vec<Entry>)> {
    let Some(module) = thing.draws.iter().find(|m| {
        matches!(
            m.module.name.as_str(),
            "W3DModelDraw"
                | "W3DTruckDraw"
                | "W3DTankDraw"
                | "W3DTankTruckDraw"
                | "W3DOverlordTankDraw"
                | "W3DOverlordAircraftDraw"
                | "W3DDependencyModelDraw"
        )
    }) else {
        return vec![];
    };
    let keyed = |args: &[String]| !args.is_empty() && !(args.len() == 1 && args[0] == "NONE");
    let (mut default, mut previous, mut out) = (None::<&[Entry]>, None::<Vec<Entry>>, vec![]);
    for e in &module.module.fields {
        match (&e.token[..], &e.value) {
            ("DefaultConditionState", Value::Block { fields, .. }) => default = Some(fields),
            ("ConditionState", Value::Block { args, fields }) => {
                // parseAnimation (ANIMS_COPIED_FROM_DEFAULT_STATE): a state's own
                // Animation/IdleAnimation replaces the animations it copied.
                let anim = |e: &Entry| matches!(&e.token[..], "Animation" | "IdleAnimation");
                let replaces = fields.iter().any(anim);
                let mut own: Vec<Entry> = default
                    .unwrap_or_default()
                    .iter()
                    .filter(|e| !(replaces && anim(e)))
                    .cloned()
                    .collect();
                own.extend(fields.iter().cloned());
                if keyed(args) {
                    out.push((args.clone(), own.clone()));
                }
                previous = Some(own);
            }
            ("AliasConditionState", Value::Flags(args) | Value::Tokens(args)) => {
                if let Some(own) = &previous
                    && keyed(args)
                {
                    out.push((args.clone(), own.clone()));
                }
            }
            _ => {}
        }
    }
    out
}

/// A condition state's own `Model`.
/// The state's Model; W3DModelDraw's parseConditionState clears a model named NONE.
fn state_model(fields: &[Entry]) -> Option<String> {
    fields
        .iter()
        .rev()
        .find_map(|e| match (&e.token[..], &e.value) {
            ("Model", Value::Tokens(t)) if t.len() == 1 => Some(t[0].clone()),
            _ => None,
        })
        .filter(|m| !m.eq_ignore_ascii_case("none"))
}

/// validateCachedBones poses the state's first animation (m_animations holds
/// Animation and IdleAnimation entries in INI order).
fn first_animation(state: &[Entry]) -> Option<String> {
    state.iter().find_map(|e| match &e.value {
        Value::Tokens(t) if matches!(&e.token[..], "Animation" | "IdleAnimation") => {
            t.first().cloned()
        }
        _ => None,
    })
}
/// validateCachedBones' PRISTINE_BONE_POS_IN_FINAL_FRAME: the bones are read at the
/// animation's last frame instead of its first.
fn pristine_final_frame(state: &[Entry]) -> bool {
    state.iter().any(|e| {
        e.token == "Flags"
            && matches!(&e.value, Value::Tokens(t) | Value::Flags(t) if t.iter().any(|f| f == "PRISTINE_BONE_POS_IN_FINAL_FRAME"))
    })
}
/// The model (None: the default state's), first animation and START_FRAME_LAST flag
/// of the W3DModelDraw condition state the drawable shows while the slot fires: the
/// state of its FIRING_<A|B|C> condition, else of USING_WEAPON_<A|B|C> (rebels and
/// other infantry define only that one). A state is a ConditionState naming the
/// condition, or the state an AliasConditionState with it follows.
fn firing_model(fields: &[Entry], slot: usize) -> Option<(Option<String>, Option<String>, bool)> {
    let conditions = [
        ["FIRING_A", "FIRING_B", "FIRING_C"][slot],
        ["USING_WEAPON_A", "USING_WEAPON_B", "USING_WEAPON_C"][slot],
    ];
    conditions.iter().find_map(|&condition| {
        let mut last: Option<&[Entry]> = None;
        for e in fields {
            match (&e.token[..], &e.value) {
                ("ConditionState", Value::Block { args, fields }) => {
                    last = Some(fields);
                    if !args.iter().any(|a| a == condition) {
                        continue;
                    }
                }
                ("AliasConditionState", Value::Flags(t)) if t.iter().any(|a| a == condition) => {}
                _ => continue,
            }
            let state = last?;
            let token = |name: &str| {
                state.iter().rev().find_map(|e| match &e.value {
                    Value::Tokens(t) if e.token == name && t.len() == 1 => Some(t[0].clone()),
                    _ => None,
                })
            };
            return Some((
                token("Model"),
                first_animation(state),
                pristine_final_frame(state),
            ));
        }
        None
    })
}
