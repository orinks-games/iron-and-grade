use std::collections::HashSet;
use std::time::{Duration, Instant};

use hearken::audio::{probe_clip, Call, Insert, RecordingBackend};
use hearken::band::Feel;
use hearken::radio::StreamState;
use hearken::synth::{Params, Recipe, Voice, SAMPLE_RATE};
use hearken::voice::FakeVoice;
use hearken::{Audio, Headless};
use iron_and_grade::audio::band::{
    construction_bank, emergency_rush, heavy_iron, steady_grade, SiteBand, StyleKind,
};
use iron_and_grade::audio::radio::{all_stations, CabAudioController, PRESET_STATIONS};
use iron_and_grade::audio::soundtrack::{configure_album, key_for_tier, tracks};
use iron_and_grade::audio::synth::{
    builtin_clips, compactor_drum, diesel_engine, grade_laser, hydraulic_system, lmi_alarm,
    mixer_drum, utility_locator, BUILTIN_CLIP_KEYS,
};
use iron_and_grade::crew::{
    dispatch, foreman, inspector, prime_common_lines, CREW, ROLE_DISPATCH, ROLE_FOREMAN,
    ROLE_INSPECTOR,
};
use iron_and_grade::{
    CabAudioMode, GameData, IronAndGradeGame, RadioStation, SiteCategory, TitleScreen, BUS_RADIO,
};

fn assert_valid_wav(key: &str, bytes: &[u8]) {
    assert!(
        bytes.len() > 44,
        "{key}: WAV too short ({} bytes)",
        bytes.len()
    );
    assert_eq!(&bytes[..4], b"RIFF", "{key}: missing RIFF header");
    assert_eq!(&bytes[8..16], b"WAVEfmt ", "{key}: missing WAVEfmt header");
    let info = probe_clip(std::sync::Arc::from(bytes.to_vec()))
        .unwrap_or_else(|e| panic!("{key}: failed to decode WAV: {e}"));
    assert_eq!(info.sample_rate, SAMPLE_RATE, "{key}: sample rate mismatch");
    assert!(
        info.length_s.is_some_and(|s| s > 0.01),
        "{key}: empty audio"
    );
}

#[test]
fn all_three_band_styles_validate_against_construction_bank() {
    let bank = construction_bank();
    for (name, style) in [
        ("steady_grade", steady_grade()),
        ("heavy_iron", heavy_iron()),
        ("emergency_rush", emergency_rush()),
    ] {
        let problems = style.problems(&bank);
        assert!(
            problems.is_empty(),
            "style {name} has problems: {problems:?}"
        );
    }
}

#[test]
fn every_band_bank_key_loads_valid_wav_bytes() {
    let bank = construction_bank();
    let mut clips = builtin_clips();
    let keys = bank.keys();
    assert!(!keys.is_empty());
    for key in &keys {
        let bytes = clips
            .load(key)
            .unwrap_or_else(|| panic!("missing band sample key: {key}"));
        assert_valid_wav(key, &bytes);
    }
}

#[test]
fn every_sfx_ambience_and_music_key_loads_valid_wav_bytes() {
    let mut clips = builtin_clips();
    assert_eq!(BUILTIN_CLIP_KEYS.len(), 26);
    for &key in BUILTIN_CLIP_KEYS {
        let bytes = clips
            .load(key)
            .unwrap_or_else(|| panic!("missing builtin clip key: {key}"));
        assert_valid_wav(key, &bytes);
    }
}

#[test]
fn soundtrack_tracks_have_unique_ids_and_valid_builtin_keys() {
    let list = tracks();
    assert_eq!(list.len(), 8);
    let mut ids = HashSet::new();
    let mut clips = builtin_clips();

    for track in &list {
        assert!(
            ids.insert(track.id.clone()),
            "duplicate track id {}",
            track.id
        );
        assert!(
            !track.title.trim().is_empty(),
            "empty title on {}",
            track.id
        );
        assert!(
            !track.about.trim().is_empty(),
            "empty about on {}",
            track.id
        );
        assert!(!track.hint.trim().is_empty(), "empty hint on {}", track.id);
        assert!(
            !track.unlocked_by.is_empty(),
            "missing unlocked_by on {}",
            track.id
        );
        for key in &track.unlocked_by {
            assert!(
                clips.load(key).is_some(),
                "track {} references missing clip key {}",
                track.id,
                key
            );
        }
    }

    assert_eq!(key_for_tier(1), "music/tier1_grade");
    assert_eq!(key_for_tier(2), "music/tier2_municipal");
    assert_eq!(key_for_tier(3), "music/tier3_commercial");
    assert_eq!(key_for_tier(4), "music/tier4_civil");
    assert_eq!(key_for_tier(5), "music/tier5_mega");
}

type RecipeCase<'a> = (&'a str, Recipe, &'a [(&'a str, f32)]);

#[test]
fn live_fundsp_recipes_have_zero_inputs_and_fill_finite_samples() {
    let cases: &[RecipeCase<'_>] = &[
        (
            "diesel_engine",
            diesel_engine,
            &[("rpm", 0.55), ("load", 0.7), ("heavy", 1.0)],
        ),
        (
            "hydraulic_system",
            hydraulic_system,
            &[("strain", 0.6), ("speed", 0.8)],
        ),
        (
            "compactor_drum",
            compactor_drum,
            &[("freq", 0.65), ("density", 0.5), ("active", 1.0)],
        ),
        ("mixer_drum", mixer_drum, &[("rpm", 0.75), ("slump", 0.4)]),
        (
            "grade_laser",
            grade_laser,
            &[("offset", 0.12), ("active", 1.0)],
        ),
        (
            "utility_locator",
            utility_locator,
            &[("proximity", 0.85), ("kind_pitch", 660.0)],
        ),
        ("lmi_alarm", lmi_alarm, &[("load_ratio", 1.05)]),
    ];

    for &(name, recipe, params) in cases {
        let unit = recipe(&Params::new(params));
        assert_eq!(unit.inputs(), 0, "{name} must take 0 inputs");
        assert!(
            (1..=2).contains(&unit.outputs()),
            "{name} must produce 1 or 2 outputs"
        );

        // Render active params and verify finite non-NaN output with audible signal.
        let mut voice = Voice::new(recipe, params);
        let mut buf = [0.0f32; 4096];
        voice.fill(&mut buf);
        assert!(
            buf.iter().all(|s| s.is_finite()),
            "{name} produced non-finite sample"
        );
        let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(
            peak > 1e-4,
            "{name} produced silence at active params (peak={peak})"
        );

        // Also verify empty/zero default params remain finite and non-NaN.
        let mut default_voice = Voice::new(recipe, &[]);
        let mut zero_buf = [0.0f32; 512];
        default_voice.fill(&mut zero_buf);
        assert!(
            zero_buf.iter().all(|s| s.is_finite()),
            "{name} produced non-finite sample on empty params"
        );
    }
}

#[test]
fn site_band_starts_follows_and_stops_on_music_bus() {
    let (backend, rec) = RecordingBackend::new();
    let mut audio = Audio::new(Box::new(backend), builtin_clips());
    let mut band = SiteBand::new();

    band.start_style(&mut audio, StyleKind::HeavyIron, 42, Feel::new(0.75));
    assert!(band.is_active());
    assert_eq!(band.style_kind(), Some(StyleKind::HeavyIron));

    for _ in 0..30 {
        audio.advance_take(1.0 / 60.0);
        band.follow(&mut audio, Feel::new(0.9), 1.0 / 60.0);
    }
    assert!(
        !rec.played().is_empty(),
        "dynamic band should schedule sample clips on the music bus"
    );

    band.stop(&mut audio, 200);
    assert!(!band.is_active());
    assert_eq!(band.style_kind(), None);
}

#[test]
fn cab_audio_controller_switches_modes_attaches_insert_and_handles_offline_radio() {
    let (backend, rec) = RecordingBackend::new();
    let mut audio = Audio::new(Box::new(backend), builtin_clips());
    let mut cab = CabAudioController::new();

    cab.attach_cab_insert(&mut audio, false);
    assert!(cab.cab_speakers.is_some());
    assert!(!cab.window_open());
    assert!(matches!(
        audio.bus_insert(BUS_RADIO),
        Some(Insert::CabSpeakers(_))
    ));

    cab.set_window(true);
    assert!(cab.window_open());
    assert!(
        (cab.cab_speakers.as_ref().unwrap().window() - 1.0).abs() < 1e-6,
        "window target should be 1.0 when open"
    );

    let custom = vec![RadioStation::new(
        "Offline Local Test",
        "http://127.0.0.1:1/unreachable.mp3",
    )];
    let stations = all_stations(&custom);
    assert_eq!(stations.len(), PRESET_STATIONS.len() + 1);
    assert!(PRESET_STATIONS.len() >= 10);

    // Switch through Soundtrack, DynamicBand, and Off without network traffic.
    let status = cab.apply_mode(
        &mut audio,
        CabAudioMode::Soundtrack,
        "music/tier1_grade",
        StyleKind::SteadyGrade,
        7,
        Feel::new(0.3),
        &custom,
    );
    assert!(status.is_some());
    assert_ne!(cab.music_sound, hearken::Sound::NONE);

    let status = cab.apply_mode(
        &mut audio,
        CabAudioMode::DynamicBand,
        "music/tier1_grade",
        StyleKind::EmergencyRush,
        7,
        Feel {
            intensity: 0.8,
            hurry: true,
            danger: false,
        },
        &custom,
    );
    assert!(status.is_some());
    assert!(cab.band.is_active());

    // Station stepping wraps cleanly across presets + custom stations.
    cab.station_index = 0;
    let prev = cab.prev_station(&mut audio, &custom).unwrap();
    assert!(prev.contains("Offline Local Test"));
    assert_eq!(cab.station_index, PRESET_STATIONS.len());

    // Connecting to an unreachable local socket reports failure gracefully without panicking.
    let radio_status = cab.apply_mode(
        &mut audio,
        CabAudioMode::CabRadio,
        "music/tier1_grade",
        StyleKind::SteadyGrade,
        7,
        Feel::new(0.2),
        &custom,
    );
    assert!(radio_status.unwrap().contains("Offline Local Test"));
    let radio_ch = rec
        .channel_of("feed")
        .expect("radio feed started on BUS_RADIO");
    assert!(
        rec.inserted(radio_ch),
        "radio channel must carry CabSpeakers insert"
    );
    assert!(rec
        .calls()
        .iter()
        .any(|c| matches!(c, Call::Play { key, .. } if key == "feed")));

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut failed_msg = None;
    while Instant::now() < deadline {
        if let Some(msg) = cab.update(
            &mut audio,
            "music/tier1_grade",
            Feel::new(0.2),
            1.0 / 60.0,
            &custom,
        ) {
            failed_msg = Some(msg);
            break;
        }
        if matches!(cab.last_radio_state, Some(StreamState::Failed(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(
        failed_msg.is_some() || matches!(cab.last_radio_state, Some(StreamState::Failed(_))),
        "unreachable local station should fail cleanly"
    );

    let off_status = cab.apply_mode(
        &mut audio,
        CabAudioMode::Off,
        "music/tier1_grade",
        StyleKind::SteadyGrade,
        7,
        Feel::new(0.0),
        &custom,
    );
    assert_eq!(off_status.as_deref(), Some("Cab audio: Off."));
    assert!(!cab.band.is_active());
}

#[test]
fn crew_roles_and_commentary_priming_work_headless() {
    assert_eq!(CREW.len(), 3);
    assert_eq!(CREW[0].id, ROLE_FOREMAN);
    assert_eq!(CREW[0].default_voice, "am_michael");
    assert_eq!(CREW[1].id, ROLE_DISPATCH);
    assert_eq!(CREW[1].default_voice, "af_sarah");
    assert_eq!(CREW[2].id, ROLE_INSPECTOR);
    assert_eq!(CREW[2].default_voice, "bm_george");

    let f = foreman("Cut 2 tenths.");
    assert_eq!(f.speaker, ROLE_FOREMAN);
    assert_eq!(f.category, Some(SiteCategory::Spotter));

    let d = dispatch("New ticket.");
    assert_eq!(d.speaker, ROLE_DISPATCH);
    assert_eq!(d.category, Some(SiteCategory::Dispatch));

    let i = inspector("Grade passed.");
    assert_eq!(i.speaker, ROLE_INSPECTOR);
    assert_eq!(i.category, Some(SiteCategory::Dispatch));

    let mut h: Headless<IronAndGradeGame> = Headless::new(GameData::new(), TitleScreen::new());
    let (fake, log) = FakeVoice::new();
    h.app.ctx.set_commentary(Box::new(fake));
    prime_common_lines(&mut h.app.ctx);
    assert!(!log.primed().is_empty());

    h.app.ctx.commentate(f);
    h.app.ctx.commentate(d);
    h.app.ctx.commentate(i);
    assert_eq!(log.texts().len(), 3);

    configure_album(&mut h.app.ctx);
    assert!(h.app.ctx.soundtrack.album_options("").export);
    assert!(!h.app.ctx.soundtrack.album_options("").vary_export);
}
