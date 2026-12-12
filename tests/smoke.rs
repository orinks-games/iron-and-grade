use std::collections::HashSet;

use hearken::bindings::{key_reason, pad_reason};
use hearken::voice::HasVoiceSettings;
use hearken::{Action, Bus, Category, Game, Headless, Key};
use iron_and_grade::{
    CabAudioMode, GameData, IronAction, IronAndGradeGame, IronSettings, RadioStation, SiteCategory,
    SpotterLevel, TitleScreen, UnitSystem, BUS_GAUGES, BUS_RADIO, HELP,
};

fn start() -> Headless<IronAndGradeGame> {
    Headless::new(GameData::new(), TitleScreen::new())
}

#[test]
fn title_screen_announces_and_opens_help_and_settings() {
    let mut h = start();
    assert_eq!(h.spoken(), ["Iron & Grade.", "Practice Yard. 1 of 4."]);
    h.press(Key::Down);

    h.clear();
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "settings");
    assert!(!h.spoken().is_empty());

    h.clear();
    h.press(Key::Escape);
    assert_eq!(h.app.top_name(), "title");
    assert_eq!(h.spoken(), ["Iron & Grade.", "Settings. 2 of 4."]);

    h.press(Key::Down);
    h.clear();
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "help");
    assert_eq!(h.spoken(), ["Help.", "Controls. 1 of 7."]);

    h.clear();
    h.press(Key::Return);
    assert!(!h.spoken().is_empty());
    assert!(HELP.contains("## Controls"));
}

#[test]
fn escape_on_title_does_not_quit_and_quit_exits() {
    let mut h = start();
    h.press(Key::Down);
    h.clear();
    h.press(Key::Escape);
    assert_eq!(h.spoken(), ["Press Enter on Quit to leave."]);
    assert!(h.app.ctx.running);

    h.press(Key::End);
    h.press(Key::Return);
    assert!(!h.app.ctx.running);
}

#[test]
fn sound_and_verbosity_configuration_is_valid() {
    let sound = IronAndGradeGame::sound();
    assert_eq!(
        sound.buses,
        vec![(BUS_RADIO, "Cab radio"), (BUS_GAUGES, "Audio gauges")]
    );
    assert_eq!(sound.duck_buses, vec![Bus::MUSIC, Bus::AMBIENCE, BUS_RADIO]);
    assert!((sound.spatial.max_distance - 90.0).abs() < f32::EPSILON);

    let verbosity = IronAndGradeGame::verbosity();
    assert_eq!(verbosity.problems(), Vec::<String>::new());
    assert_eq!(verbosity.levels.len(), 3);
    assert_eq!(SiteCategory::all().len(), 5);
}

#[test]
fn actions_have_unique_non_reserved_keys_and_pad_bindings() {
    let mut ids = HashSet::new();
    let mut keys = HashSet::new();
    let mut pads = HashSet::new();

    for &action in IronAction::all() {
        assert!(ids.insert(action.id()), "duplicate id {}", action.id());
        assert!(
            !action.default_keys().is_empty(),
            "missing keys for {:?}",
            action
        );
        assert!(
            !action.default_pad().is_empty(),
            "missing pad for {:?}",
            action
        );

        for chord in action.default_keys() {
            assert_eq!(
                key_reason::<IronAction>(chord),
                None,
                "reserved key {:?} on {:?}",
                chord,
                action
            );
            assert!(
                keys.insert(*chord),
                "duplicate default key {:?} on {:?}",
                chord,
                action
            );
        }

        for pad in action.default_pad() {
            assert_eq!(
                pad_reason::<IronAction>(pad),
                None,
                "reserved pad {:?} on {:?}",
                pad,
                action
            );
            assert!(
                pads.insert(*pad),
                "duplicate default pad {:?} on {:?}",
                pad,
                action
            );
        }
    }
    assert_eq!(IronAction::all().len(), 20);
}

#[test]
fn iron_settings_round_trip_and_voice_trait() {
    let mut settings = IronSettings::default();
    assert_eq!(settings.units, UnitSystem::Imperial);
    assert_eq!(settings.cab_audio, CabAudioMode::Soundtrack);
    assert!(!settings.cab_window_open);
    assert_eq!(settings.spotter_level, SpotterLevel::Full);
    assert!(settings.custom_stations.is_empty());

    settings.units = UnitSystem::Metric;
    settings.cab_audio = CabAudioMode::CabRadio;
    settings.cab_window_open = true;
    settings.spotter_level = SpotterLevel::Minimal;
    settings.custom_stations.push(RadioStation::new(
        "Yard FM",
        "https://example.invalid/stream",
    ));
    settings.voice_settings_mut().rate = 1.2;

    let json = serde_json::to_string(&settings).unwrap();
    let decoded: IronSettings = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, settings);
    assert!((decoded.voice_settings().rate() - 1.2).abs() < 1e-6);

    let partial: IronSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(partial, IronSettings::default());
}

#[test]
fn settings_screen_adjusts_game_settings() {
    let mut h = start();
    h.press(Key::Down);
    h.press(Key::Return); // Settings
    assert_eq!(h.app.top_name(), "settings");

    // Jump to the bottom rows where game-specific settings live.
    h.press(Key::End); // Spotter detail
    h.clear();
    h.press(Key::Right);
    assert_eq!(
        h.app.ctx.settings.game.spotter_level,
        SpotterLevel::Standard
    );
    assert_eq!(h.spoken(), ["Standard."]);

    h.press(Key::Up); // Cab window
    h.clear();
    h.press(Key::Right);
    assert!(h.app.ctx.settings.game.cab_window_open);
    assert_eq!(h.spoken(), ["open."]);

    h.press(Key::Up); // Cab audio
    h.clear();
    h.press(Key::Right);
    assert_eq!(h.app.ctx.settings.game.cab_audio, CabAudioMode::DynamicBand);
    assert_eq!(h.spoken(), ["Dynamic band."]);

    h.press(Key::Up); // Units
    h.clear();
    h.press(Key::Right);
    assert_eq!(h.app.ctx.settings.game.units, UnitSystem::Metric);
    assert_eq!(h.spoken(), ["Metric."]);
}
