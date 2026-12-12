//! Iron & Grade: Hearken engine shell, settings, actions, categories, and title menu.

pub mod audio;
pub mod career;
pub mod crew;
pub mod modes;
pub mod sim;
mod yard;

use hearken::menu::{Label, Menu, MenuCore, MenuItem};
use hearken::screens::{HelpScreen, SettingsScreen};
use hearken::voice::{HasVoiceSettings, VoiceSettings};
use hearken::{
    platform, Action, Bus, Category, Chord, ControllerButton, Ctx, Game, Key, Level, PadChord,
    Rule, SettingsRow, SoundConfig, SpatialConfig, Verbosity,
};
use serde::{Deserialize, Serialize};

/// The compiled help document read by F1 / Help.
pub const HELP: &str = include_str!("../help.md");

/// Audio bus for the cab radio and soundtrack stream.
pub const BUS_RADIO: Bus = Bus("radio");

/// Audio bus for continuous tone, pulse, and grade audio gauges.
pub const BUS_GAUGES: Bus = Bus("gauges");

/// Measurement system used for distances, depths, speeds, and weights.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum UnitSystem {
    #[default]
    Imperial,
    Metric,
}

impl UnitSystem {
    const ALL: [UnitSystem; 2] = [UnitSystem::Imperial, UnitSystem::Metric];

    pub fn label(self) -> &'static str {
        match self {
            UnitSystem::Imperial => "Imperial",
            UnitSystem::Metric => "Metric",
        }
    }

    pub fn step(self, delta: i32) -> Self {
        let idx = Self::ALL.iter().position(|&u| u == self).unwrap_or(0) as i32;
        Self::ALL[(idx + delta).rem_euclid(Self::ALL.len() as i32) as usize]
    }
}

/// Audio source playing inside the machine cab.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CabAudioMode {
    #[default]
    Soundtrack,
    DynamicBand,
    CabRadio,
    Off,
}

impl CabAudioMode {
    const ALL: [CabAudioMode; 4] = [
        CabAudioMode::Soundtrack,
        CabAudioMode::DynamicBand,
        CabAudioMode::CabRadio,
        CabAudioMode::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CabAudioMode::Soundtrack => "Soundtrack",
            CabAudioMode::DynamicBand => "Dynamic band",
            CabAudioMode::CabRadio => "Cab radio",
            CabAudioMode::Off => "Off",
        }
    }

    pub fn step(self, delta: i32) -> Self {
        let idx = Self::ALL.iter().position(|&m| m == self).unwrap_or(0) as i32;
        Self::ALL[(idx + delta).rem_euclid(Self::ALL.len() as i32) as usize]
    }
}

/// Detail level for site spotter guidance and callouts.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpotterLevel {
    #[default]
    Full,
    Standard,
    Minimal,
}

impl SpotterLevel {
    const ALL: [SpotterLevel; 3] = [
        SpotterLevel::Full,
        SpotterLevel::Standard,
        SpotterLevel::Minimal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SpotterLevel::Full => "Full",
            SpotterLevel::Standard => "Standard",
            SpotterLevel::Minimal => "Minimal",
        }
    }

    pub fn step(self, delta: i32) -> Self {
        let idx = Self::ALL.iter().position(|&s| s == self).unwrap_or(0) as i32;
        Self::ALL[(idx + delta).rem_euclid(Self::ALL.len() as i32) as usize]
    }
}

/// Saved internet radio station entry.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RadioStation {
    pub name: String,
    pub url: String,
}

impl RadioStation {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
        }
    }
}

/// Game-specific settings serialized under `"game"` in `settings.json`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct IronSettings {
    pub voice: VoiceSettings,
    pub units: UnitSystem,
    pub cab_audio: CabAudioMode,
    pub cab_window_open: bool,
    pub spotter_level: SpotterLevel,
    pub custom_stations: Vec<RadioStation>,
}

impl HasVoiceSettings for IronSettings {
    fn voice_settings(&self) -> &VoiceSettings {
        &self.voice
    }

    fn voice_settings_mut(&mut self) -> &mut VoiceSettings {
        &mut self.voice
    }
}

/// Rebindable player controls across machines, cab audio, and site tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IronAction {
    DriveForward,
    ReverseBrake,
    SteerLeft,
    SteerRight,
    WorkPrimaryUp,
    WorkPrimaryDown,
    WorkSecondaryUp,
    WorkSecondaryDown,
    WorkTertiaryToggle,
    SlewLeft,
    SlewRight,
    AuxToggle,
    Horn,
    BeaconScan,
    StatusReadout,
    SwitchMachine,
    CycleCabAudio,
    ToggleCabWindow,
    RadioPrev,
    RadioNext,
}

impl IronAction {
    const ALL: [IronAction; 20] = [
        IronAction::DriveForward,
        IronAction::ReverseBrake,
        IronAction::SteerLeft,
        IronAction::SteerRight,
        IronAction::WorkPrimaryUp,
        IronAction::WorkPrimaryDown,
        IronAction::WorkSecondaryUp,
        IronAction::WorkSecondaryDown,
        IronAction::WorkTertiaryToggle,
        IronAction::SlewLeft,
        IronAction::SlewRight,
        IronAction::AuxToggle,
        IronAction::Horn,
        IronAction::BeaconScan,
        IronAction::StatusReadout,
        IronAction::SwitchMachine,
        IronAction::CycleCabAudio,
        IronAction::ToggleCabWindow,
        IronAction::RadioPrev,
        IronAction::RadioNext,
    ];
}

impl Action for IronAction {
    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn id(self) -> &'static str {
        match self {
            IronAction::DriveForward => "drive_forward",
            IronAction::ReverseBrake => "reverse_brake",
            IronAction::SteerLeft => "steer_left",
            IronAction::SteerRight => "steer_right",
            IronAction::WorkPrimaryUp => "work_primary_up",
            IronAction::WorkPrimaryDown => "work_primary_down",
            IronAction::WorkSecondaryUp => "work_secondary_up",
            IronAction::WorkSecondaryDown => "work_secondary_down",
            IronAction::WorkTertiaryToggle => "work_tertiary_toggle",
            IronAction::SlewLeft => "slew_left",
            IronAction::SlewRight => "slew_right",
            IronAction::AuxToggle => "aux_toggle",
            IronAction::Horn => "horn",
            IronAction::BeaconScan => "beacon_scan",
            IronAction::StatusReadout => "status_readout",
            IronAction::SwitchMachine => "switch_machine",
            IronAction::CycleCabAudio => "cycle_cab_audio",
            IronAction::ToggleCabWindow => "toggle_cab_window",
            IronAction::RadioPrev => "radio_prev",
            IronAction::RadioNext => "radio_next",
        }
    }

    fn label(self) -> &'static str {
        match self {
            IronAction::DriveForward => "Drive forward",
            IronAction::ReverseBrake => "Reverse and brake",
            IronAction::SteerLeft => "Steer left",
            IronAction::SteerRight => "Steer right",
            IronAction::WorkPrimaryUp => "Primary implement up",
            IronAction::WorkPrimaryDown => "Primary implement down",
            IronAction::WorkSecondaryUp => "Secondary implement up",
            IronAction::WorkSecondaryDown => "Secondary implement down",
            IronAction::WorkTertiaryToggle => "Tertiary tool toggle",
            IronAction::SlewLeft => "Swing left",
            IronAction::SlewRight => "Swing right",
            IronAction::AuxToggle => "Auxiliary toggle",
            IronAction::Horn => "Horn",
            IronAction::BeaconScan => "Beacon scan",
            IronAction::StatusReadout => "Status readout",
            IronAction::SwitchMachine => "Switch machine",
            IronAction::CycleCabAudio => "Cycle cab audio",
            IronAction::ToggleCabWindow => "Toggle cab window",
            IronAction::RadioPrev => "Previous radio station",
            IronAction::RadioNext => "Next radio station",
        }
    }

    fn default_keys(self) -> &'static [Chord] {
        match self {
            IronAction::DriveForward => const { &[Chord::plain(Key::Up)] },
            IronAction::ReverseBrake => const { &[Chord::plain(Key::Down)] },
            IronAction::SteerLeft => const { &[Chord::plain(Key::Left)] },
            IronAction::SteerRight => const { &[Chord::plain(Key::Right)] },
            IronAction::WorkPrimaryUp => const { &[Chord::plain(Key::W)] },
            IronAction::WorkPrimaryDown => const { &[Chord::plain(Key::S)] },
            IronAction::WorkSecondaryUp => const { &[Chord::plain(Key::E)] },
            IronAction::WorkSecondaryDown => const { &[Chord::plain(Key::Q)] },
            IronAction::WorkTertiaryToggle => const { &[Chord::plain(Key::Space)] },
            IronAction::SlewLeft => const { &[Chord::plain(Key::A)] },
            IronAction::SlewRight => const { &[Chord::plain(Key::D)] },
            IronAction::AuxToggle => const { &[Chord::plain(Key::F)] },
            IronAction::Horn => const { &[Chord::plain(Key::H)] },
            IronAction::BeaconScan => const { &[Chord::plain(Key::B)] },
            IronAction::StatusReadout => const { &[Chord::plain(Key::R)] },
            IronAction::SwitchMachine => const { &[Chord::plain(Key::Tab)] },
            IronAction::CycleCabAudio => const { &[Chord::plain(Key::C)] },
            IronAction::ToggleCabWindow => const { &[Chord::plain(Key::O)] },
            IronAction::RadioPrev => const { &[Chord::plain(Key::LeftBracket)] },
            IronAction::RadioNext => const { &[Chord::plain(Key::RightBracket)] },
        }
    }

    fn default_pad(self) -> &'static [PadChord] {
        match self {
            IronAction::DriveForward => {
                const { &[PadChord::plain(ControllerButton::RightTrigger)] }
            }
            IronAction::ReverseBrake => const { &[PadChord::plain(ControllerButton::LeftTrigger)] },
            IronAction::SteerLeft => const { &[PadChord::plain(ControllerButton::LeftStickLeft)] },
            IronAction::SteerRight => {
                const { &[PadChord::plain(ControllerButton::LeftStickRight)] }
            }
            IronAction::WorkPrimaryUp => {
                const { &[PadChord::plain(ControllerButton::RightStickUp)] }
            }
            IronAction::WorkPrimaryDown => {
                const { &[PadChord::plain(ControllerButton::RightStickDown)] }
            }
            IronAction::WorkSecondaryUp => {
                const { &[PadChord::modified(ControllerButton::RightStickUp)] }
            }
            IronAction::WorkSecondaryDown => {
                const { &[PadChord::modified(ControllerButton::RightStickDown)] }
            }
            IronAction::WorkTertiaryToggle => const { &[PadChord::plain(ControllerButton::A)] },
            IronAction::SlewLeft => const { &[PadChord::plain(ControllerButton::RightStickLeft)] },
            IronAction::SlewRight => {
                const { &[PadChord::plain(ControllerButton::RightStickRight)] }
            }
            IronAction::AuxToggle => const { &[PadChord::plain(ControllerButton::X)] },
            IronAction::Horn => const { &[PadChord::plain(ControllerButton::LeftStick)] },
            IronAction::BeaconScan => const { &[PadChord::plain(ControllerButton::LeftShoulder)] },
            IronAction::StatusReadout => const { &[PadChord::plain(ControllerButton::Y)] },
            IronAction::SwitchMachine => {
                const { &[PadChord::modified(ControllerButton::LeftShoulder)] }
            }
            IronAction::CycleCabAudio => const { &[PadChord::plain(ControllerButton::DPadUp)] },
            IronAction::ToggleCabWindow => const { &[PadChord::plain(ControllerButton::DPadDown)] },
            IronAction::RadioPrev => const { &[PadChord::plain(ControllerButton::DPadLeft)] },
            IronAction::RadioNext => const { &[PadChord::plain(ControllerButton::DPadRight)] },
        }
    }
}

/// Spoken event categories for verbosity filtering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SiteCategory {
    Spotter,
    Telemetry,
    Hazard,
    Dispatch,
    Ambient,
}

impl Category for SiteCategory {
    fn all() -> &'static [Self] {
        &[
            SiteCategory::Spotter,
            SiteCategory::Telemetry,
            SiteCategory::Hazard,
            SiteCategory::Dispatch,
            SiteCategory::Ambient,
        ]
    }

    fn id(self) -> &'static str {
        match self {
            SiteCategory::Spotter => "spotter",
            SiteCategory::Telemetry => "telemetry",
            SiteCategory::Hazard => "hazard",
            SiteCategory::Dispatch => "dispatch",
            SiteCategory::Ambient => "ambient",
        }
    }
}

const VERBOSITY_LEVELS: &[Level<SiteCategory>] = &[
    Level {
        id: "full",
        label: "Full",
        rules: &[
            (SiteCategory::Spotter, Rule::Full),
            (SiteCategory::Telemetry, Rule::Full),
            (SiteCategory::Hazard, Rule::Full),
            (SiteCategory::Dispatch, Rule::Full),
            (SiteCategory::Ambient, Rule::Full),
        ],
    },
    Level {
        id: "standard",
        label: "Standard",
        rules: &[
            (SiteCategory::Spotter, Rule::Full),
            (SiteCategory::Telemetry, Rule::Terse),
            (SiteCategory::Hazard, Rule::Full),
            (SiteCategory::Dispatch, Rule::Full),
            (SiteCategory::Ambient, Rule::FirstTime),
        ],
    },
    Level {
        id: "quiet",
        label: "Quiet",
        rules: &[
            (SiteCategory::Spotter, Rule::Terse),
            (SiteCategory::Telemetry, Rule::Silent),
            (SiteCategory::Hazard, Rule::Full),
            (SiteCategory::Dispatch, Rule::Terse),
            (SiteCategory::Ambient, Rule::Silent),
        ],
    },
];

/// Shared runtime services and state held in `Ctx::game`.
#[derive(Clone, Debug, Default)]
pub struct GameData {
    pub active_station_index: usize,
    pub radio_muted: bool,
    pub active_site: Option<sim::SiteWorld>,
}

impl GameData {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Engine definition for Iron & Grade.
pub struct IronAndGradeGame;

impl Game for IronAndGradeGame {
    const TITLE: &'static str = "Iron & Grade";
    const DATA_DIR: &'static str = "IronAndGrade";
    const ENV_PREFIX: &'static str = "IRON_AND_GRADE";

    type Event = ();
    type Data = GameData;
    type Settings = IronSettings;
    type Action = IronAction;
    type Category = SiteCategory;

    fn sound() -> SoundConfig {
        SoundConfig {
            buses: vec![(BUS_RADIO, "Cab radio"), (BUS_GAUGES, "Audio gauges")],
            duck_buses: vec![Bus::MUSIC, Bus::AMBIENCE, BUS_RADIO],
            spatial: SpatialConfig {
                max_distance: 90.0,
                ..SpatialConfig::default()
            },
            ..SoundConfig::default()
        }
    }

    fn builtin_clips() -> Option<Box<dyn hearken::audio::ClipSource>> {
        Some(audio::synth::builtin_clips())
    }

    fn occluded(data: &Self::Data, listener: hearken::Vec3, pos: hearken::Vec3) -> bool {
        data.active_site
            .as_ref()
            .is_some_and(|site| site.is_occluded(listener, pos))
    }

    fn soundtrack() -> Vec<hearken::Track> {
        audio::soundtrack::tracks()
    }

    fn verbosity() -> Verbosity<Self::Category> {
        Verbosity {
            levels: VERBOSITY_LEVELS,
        }
    }

    fn settings_rows(_ctx: &Ctx<Self>, mut rows: Vec<SettingsRow<Self>>) -> Vec<SettingsRow<Self>> {
        type S = SettingsScreen<IronAndGradeGame>;
        rows.extend(hearken::voice::settings_rows(crew::CREW));
        rows.push(
            SettingsRow::new(
                "units",
                MenuItem::new(
                    Label::dynamic(|_s: &S, ctx: &Ctx<Self>| {
                        format!("Units: {}", ctx.settings.game.units.label())
                    }),
                    |s: &mut S, ctx: &mut Ctx<Self>| {
                        ctx.settings.game.units = ctx.settings.game.units.step(1);
                        s.refresh(ctx, true);
                        s.speak_current(ctx);
                    },
                )
                .help("Switch measurements between imperial and metric. Enter, Left or Right changes it.")
                .adjustable(|_s: &mut S, ctx: &mut Ctx<Self>, delta| {
                    ctx.settings.game.units = ctx.settings.game.units.step(delta);
                }),
            )
            .value_first(|ctx| ctx.settings.game.units.label().to_string()),
        );
        rows.push(
            SettingsRow::new(
                "cab_audio",
                MenuItem::new(
                    Label::dynamic(|_s: &S, ctx: &Ctx<Self>| {
                        format!("Cab audio: {}", ctx.settings.game.cab_audio.label())
                    }),
                    |s: &mut S, ctx: &mut Ctx<Self>| {
                        ctx.settings.game.cab_audio = ctx.settings.game.cab_audio.step(1);
                        s.refresh(ctx, true);
                        s.speak_current(ctx);
                    },
                )
                .help("Select what plays in the machine cab: soundtrack, dynamic band, cab radio, or off.")
                .adjustable(|_s: &mut S, ctx: &mut Ctx<Self>, delta| {
                    ctx.settings.game.cab_audio = ctx.settings.game.cab_audio.step(delta);
                }),
            )
            .value_first(|ctx| ctx.settings.game.cab_audio.label().to_string()),
        );
        rows.push(
            SettingsRow::new(
                "cab_window_open",
                MenuItem::new(
                    Label::dynamic(|_s: &S, ctx: &Ctx<Self>| {
                        format!(
                            "Cab window: {}",
                            if ctx.settings.game.cab_window_open {
                                "open"
                            } else {
                                "closed"
                            }
                        )
                    }),
                    |s: &mut S, ctx: &mut Ctx<Self>| {
                        ctx.settings.game.cab_window_open = !ctx.settings.game.cab_window_open;
                        s.refresh(ctx, true);
                        s.speak_current(ctx);
                    },
                )
                .help("Whether the cab window starts open to exterior site sound.")
                .adjustable(|_s: &mut S, ctx: &mut Ctx<Self>, _| {
                    ctx.settings.game.cab_window_open = !ctx.settings.game.cab_window_open;
                }),
            )
            .value_first(|ctx| {
                if ctx.settings.game.cab_window_open {
                    "open".to_string()
                } else {
                    "closed".to_string()
                }
            }),
        );
        rows.push(
            SettingsRow::new(
                "spotter_level",
                MenuItem::new(
                    Label::dynamic(|_s: &S, ctx: &Ctx<Self>| {
                        format!(
                            "Spotter detail: {}",
                            ctx.settings.game.spotter_level.label()
                        )
                    }),
                    |s: &mut S, ctx: &mut Ctx<Self>| {
                        ctx.settings.game.spotter_level = ctx.settings.game.spotter_level.step(1);
                        s.refresh(ctx, true);
                        s.speak_current(ctx);
                    },
                )
                .help("How much guidance the site spotter calls out during machine operation.")
                .adjustable(|_s: &mut S, ctx: &mut Ctx<Self>, delta| {
                    ctx.settings.game.spotter_level = ctx.settings.game.spotter_level.step(delta);
                }),
            )
            .value_first(|ctx| ctx.settings.game.spotter_level.label().to_string()),
        );
        rows
    }
}

/// Root title menu for Iron & Grade.
pub struct TitleScreen {
    menu: MenuCore<Self, IronAndGradeGame>,
}

impl TitleScreen {
    pub fn new() -> Self {
        TitleScreen {
            menu: MenuCore::new(IronAndGradeGame::TITLE),
        }
    }
}

impl Default for TitleScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl Menu for TitleScreen {
    type Game = IronAndGradeGame;

    fn name(&self) -> &'static str {
        "title"
    }

    fn allows_update_prompt(&self) -> bool {
        true
    }

    fn menu(&self) -> &MenuCore<Self, IronAndGradeGame> {
        &self.menu
    }

    fn menu_mut(&mut self) -> &mut MenuCore<Self, IronAndGradeGame> {
        &mut self.menu
    }

    fn build_items(
        &mut self,
        _ctx: &mut Ctx<IronAndGradeGame>,
    ) -> Vec<MenuItem<Self, IronAndGradeGame>> {
        let mut items = vec![
            MenuItem::new(
                "Practice Yard",
                |_s: &mut Self, ctx: &mut Ctx<IronAndGradeGame>| ctx.push(yard::Yard::default()),
            )
            .help("Drive and operate seven machines. Escape discards this practice session."),
            MenuItem::new(
                "Settings",
                |_s: &mut Self, ctx: &mut Ctx<IronAndGradeGame>| {
                    ctx.push(SettingsScreen::<IronAndGradeGame>::new())
                },
            )
            .help("Speech, sound buses, controls, units, and cab audio settings."),
            MenuItem::new("Help", |_s: &mut Self, ctx: &mut Ctx<IronAndGradeGame>| {
                ctx.push(HelpScreen::<IronAndGradeGame>::new(HELP))
            })
            .help("Controls, machines, gauges, modes, and settings guide."),
        ];
        if !platform::MOBILE {
            items.push(
                MenuItem::new("Quit", |_s: &mut Self, ctx: &mut Ctx<IronAndGradeGame>| {
                    ctx.quit()
                })
                .help("Close the game."),
            );
        }
        items
    }

    fn on_escape(&mut self, ctx: &mut Ctx<IronAndGradeGame>) {
        if !platform::MOBILE {
            ctx.say("Press Enter on Quit to leave.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hearken::Headless;

    #[test]
    fn game_wires_builtin_clips_soundtrack_and_occlusion() {
        let mut clips = IronAndGradeGame::builtin_clips().expect("builtin clips configured");
        assert!(clips.load("sfx/horn").is_some());
        assert!(clips.load("music/title").is_some());

        assert_eq!(IronAndGradeGame::soundtrack().len(), 8);

        let mut data = GameData::new();
        assert!(!IronAndGradeGame::occluded(
            &data,
            hearken::Vec3::new(0.0, 0.0, 1.0),
            hearken::Vec3::new(10.0, 0.0, 0.0)
        ));

        let mut world = sim::SiteWorld::new(6, 6, 4.0);
        world
            .structures
            .push((hearken::Vec3::new(5.0, 0.0, 0.0), 1.5));
        data.active_site = Some(world);
        assert!(IronAndGradeGame::occluded(
            &data,
            hearken::Vec3::new(0.0, 0.0, 1.0),
            hearken::Vec3::new(10.0, 0.0, 0.0)
        ));
    }

    #[test]
    fn game_settings_rows_prepend_crew_voices_before_game_rows() {
        let h: Headless<IronAndGradeGame> = Headless::new(GameData::new(), TitleScreen::new());
        let rows = IronAndGradeGame::settings_rows(&h.app.ctx, Vec::new());
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert!(ids.starts_with(&[
            "voice_mode",
            "voice_speaker_foreman",
            "voice_speaker_dispatch",
            "voice_speaker_inspector",
            "voice_rate",
        ]));
        assert!(ids.ends_with(&["units", "cab_audio", "cab_window_open", "spotter_level"]));
    }
}
