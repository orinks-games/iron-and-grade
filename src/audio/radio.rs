//! Cab audio controller: Soundtrack, Dynamic Band, and live internet Cab Radio
//! routed through Hearken's [`CabSpeakers`] bus insert.

use std::time::Duration;

use hearken::audio::{CabSpeakers, CabSpeakersParams, Insert, Start};
use hearken::band::Feel;
use hearken::radio::{Stream, StreamOptions, StreamState};
use hearken::{Audio, Bus, Sound};

use crate::audio::band::{SiteBand, StyleKind};
use crate::{CabAudioMode, RadioStation, BUS_RADIO};

/// Verified HTTP 200 internet radio presets (`audio/mpeg` streams).
pub const PRESET_STATIONS: &[(&str, &str)] = &[
    (
        "SomaFM Boot Liquor (Americana)",
        "https://ice6.somafm.com/bootliquor-128-mp3",
    ),
    (
        "SomaFM Left Coast 70s (Classic Rock)",
        "https://ice6.somafm.com/seventies-128-mp3",
    ),
    (
        "Radio Paradise Rock Mix",
        "https://stream.radioparadise.com/rock-192",
    ),
    (
        "Radio Paradise Main Mix",
        "https://stream.radioparadise.com/mp3-192",
    ),
    (
        "SomaFM Seven Inch Soul",
        "https://ice6.somafm.com/7soul-128-mp3",
    ),
    (
        "SomaFM Folk Forward",
        "https://ice6.somafm.com/folkfwd-128-mp3",
    ),
    (
        "SomaFM Groove Salad",
        "https://ice6.somafm.com/groovesalad-128-mp3",
    ),
    (
        "SomaFM Metal Detector",
        "https://ice6.somafm.com/metal-128-mp3",
    ),
    (
        "SomaFM Sonic Universe (Jazz)",
        "https://ice6.somafm.com/sonicuniverse-128-mp3",
    ),
    (
        "KEXP 90.3 FM Seattle",
        "https://kexp-mp3-128.streamguys1.com/kexp128.mp3",
    ),
    (
        "Classical MPR / YourClassical",
        "https://cms.stream.publicradio.org/cms.mp3",
    ),
];

/// Returns all preset stations followed by valid user-added stations.
pub fn all_stations(custom: &[RadioStation]) -> Vec<RadioStation> {
    let mut stations: Vec<RadioStation> = PRESET_STATIONS
        .iter()
        .map(|&(name, url)| RadioStation::new(name, url))
        .collect();
    for entry in custom {
        let name = entry.name.trim();
        let url = entry.url.trim();
        if !url.is_empty() {
            let display = if name.is_empty() { url } else { name };
            stations.push(RadioStation::new(display, url));
        }
    }
    stations
}

/// Manages cab music, dynamic band, live internet radio, and the cab speaker
/// insert on [`BUS_RADIO`].
pub struct CabAudioController {
    pub cab_speakers: Option<CabSpeakers>,
    pub mode: CabAudioMode,
    pub music_sound: Sound,
    pub radio_stream: Option<Stream>,
    pub radio_sound: Sound,
    pub band: SiteBand,
    pub station_index: usize,
    pub last_radio_state: Option<StreamState>,
    pub last_title: Option<String>,
    active_music_key: Option<String>,
    window_open: bool,
}

impl CabAudioController {
    pub fn new() -> Self {
        Self {
            cab_speakers: None,
            mode: CabAudioMode::Soundtrack,
            music_sound: Sound::NONE,
            radio_stream: None,
            radio_sound: Sound::NONE,
            band: SiteBand::new(),
            station_index: 0,
            last_radio_state: None,
            last_title: None,
            active_music_key: None,
            window_open: false,
        }
    }

    /// Attaches [`CabSpeakers`] insert onto [`BUS_RADIO`] with the given initial
    /// window position (`true` = open, `false` = closed).
    pub fn attach_cab_insert(&mut self, audio: &mut Audio, window_open: bool) {
        let cab = CabSpeakers::new(CabSpeakersParams::default());
        cab.set_window(if window_open { 1.0 } else { 0.0 }, 0);
        audio.set_bus_insert(BUS_RADIO, Some(Insert::CabSpeakers(cab.clone())));
        self.cab_speakers = Some(cab);
        self.window_open = window_open;
    }

    /// Smoothly opens or closes the cab window tone over 350 ms.
    pub fn set_window(&mut self, open: bool) {
        self.window_open = open;
        if let Some(cab) = &self.cab_speakers {
            cab.set_window(if open { 1.0 } else { 0.0 }, 350);
        }
    }

    pub fn window_open(&self) -> bool {
        self.window_open
    }

    /// Returns the currently selected station name and URL, if available.
    pub fn current_station(&self, custom_stations: &[RadioStation]) -> Option<RadioStation> {
        let stations = all_stations(custom_stations);
        if stations.is_empty() {
            return None;
        }
        Some(stations[self.station_index % stations.len()].clone())
    }

    /// Switches cab playback cleanly to `mode` and starts the corresponding
    /// audio source. Returns an optional status line for speech readout.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_mode(
        &mut self,
        audio: &mut Audio,
        mode: CabAudioMode,
        music_key: &str,
        style_kind: StyleKind,
        band_seed: u64,
        feel: Feel,
        custom_stations: &[RadioStation],
    ) -> Option<String> {
        self.mode = mode;

        // Clear any standalone slot music started by outer menus so it does
        // not overlap with cab audio.
        if audio.music_sound().is_some() {
            audio.play_music(None, false);
        }

        match mode {
            CabAudioMode::Soundtrack => {
                self.stop_band(audio, 250);
                self.stop_radio(audio, 200);
                self.start_soundtrack_key(audio, music_key);
                Some("Cab audio: Soundtrack.".to_string())
            }
            CabAudioMode::DynamicBand => {
                self.stop_music(audio, 250);
                self.stop_radio(audio, 200);
                if self.band.style_kind() != Some(style_kind) || !self.band.is_active() {
                    self.band.start_style(audio, style_kind, band_seed, feel);
                }
                Some(format!("Cab audio: Dynamic band, {}.", style_kind.label()))
            }
            CabAudioMode::CabRadio => {
                self.stop_music(audio, 250);
                self.stop_band(audio, 250);
                self.tune_current_station(audio, custom_stations)
            }
            CabAudioMode::Off => {
                self.stop_all(audio, 250);
                Some("Cab audio: Off.".to_string())
            }
        }
    }

    /// Updates active cab audio for this frame and returns any radio status or
    /// now-playing title update suitable for speech announcement.
    pub fn update(
        &mut self,
        audio: &mut Audio,
        music_key: &str,
        feel: Feel,
        dt: f64,
        custom_stations: &[RadioStation],
    ) -> Option<String> {
        match self.mode {
            CabAudioMode::Soundtrack => {
                let needs_restart = self.active_music_key.as_deref() != Some(music_key)
                    || (self.music_sound != Sound::NONE && !audio.is_playing(self.music_sound));
                if needs_restart {
                    self.start_soundtrack_key(audio, music_key);
                }
                None
            }
            CabAudioMode::DynamicBand => {
                self.band.follow(audio, feel, dt);
                None
            }
            CabAudioMode::CabRadio => self.poll_radio(audio, custom_stations),
            CabAudioMode::Off => None,
        }
    }

    /// Steps to the previous preset or custom radio station.
    pub fn prev_station(
        &mut self,
        audio: &mut Audio,
        custom_stations: &[RadioStation],
    ) -> Option<String> {
        let stations = all_stations(custom_stations);
        if stations.is_empty() {
            return Some("No radio stations configured.".to_string());
        }
        let current = self.station_index % stations.len();
        self.station_index = (current + stations.len() - 1) % stations.len();
        if self.mode == CabAudioMode::CabRadio {
            self.tune_current_station(audio, custom_stations)
        } else {
            Some(format!(
                "Radio station: {}.",
                stations[self.station_index].name
            ))
        }
    }

    /// Steps to the next preset or custom radio station.
    pub fn next_station(
        &mut self,
        audio: &mut Audio,
        custom_stations: &[RadioStation],
    ) -> Option<String> {
        let stations = all_stations(custom_stations);
        if stations.is_empty() {
            return Some("No radio stations configured.".to_string());
        }
        self.station_index = (self.station_index + 1) % stations.len();
        if self.mode == CabAudioMode::CabRadio {
            self.tune_current_station(audio, custom_stations)
        } else {
            Some(format!(
                "Radio station: {}.",
                stations[self.station_index].name
            ))
        }
    }

    /// Stops all cab audio sources cleanly over `fade_ms`.
    pub fn stop_all(&mut self, audio: &mut Audio, fade_ms: u32) {
        self.stop_music(audio, fade_ms);
        self.stop_band(audio, fade_ms);
        self.stop_radio(audio, fade_ms);
    }

    fn start_soundtrack_key(&mut self, audio: &mut Audio, key: &str) {
        if self.active_music_key.as_deref() == Some(key)
            && self.music_sound != Sound::NONE
            && audio.is_playing(self.music_sound)
        {
            return;
        }
        self.stop_music(audio, 300);
        if !key.is_empty() {
            self.music_sound = audio.start_with(key, Bus::MUSIC, Start::LOOP.volume(0.8));
            self.active_music_key = Some(key.to_string());
        }
    }

    fn stop_music(&mut self, audio: &mut Audio, fade_ms: u32) {
        if self.music_sound != Sound::NONE {
            audio.stop(self.music_sound, fade_ms);
            self.music_sound = Sound::NONE;
        }
        self.active_music_key = None;
    }

    fn stop_band(&mut self, audio: &mut Audio, fade_ms: u32) {
        self.band.stop(audio, fade_ms);
    }

    fn stop_radio(&mut self, audio: &mut Audio, fade_ms: u32) {
        if self.radio_sound != Sound::NONE {
            audio.stop(self.radio_sound, fade_ms);
            self.radio_sound = Sound::NONE;
        }
        self.radio_stream = None;
        self.last_radio_state = None;
        self.last_title = None;
    }

    fn tune_current_station(
        &mut self,
        audio: &mut Audio,
        custom_stations: &[RadioStation],
    ) -> Option<String> {
        self.stop_radio(audio, 150);
        let stations = all_stations(custom_stations);
        if stations.is_empty() {
            return Some("No radio stations available.".to_string());
        }
        self.station_index %= stations.len();
        let station = &stations[self.station_index];

        let options = StreamOptions {
            timeout: Duration::from_secs(10),
            user_agent: "IronAndGrade/0.1".to_string(),
            ..StreamOptions::default()
        };
        let stream = Stream::open_with(&station.url, options);
        let sound = audio.start_feed(stream.feed(), None, BUS_RADIO);
        self.radio_sound = sound;
        self.radio_stream = Some(stream);
        self.last_radio_state = Some(StreamState::Connecting);
        self.last_title = None;
        Some(format!("Cab radio: {}, connecting.", station.name))
    }

    fn poll_radio(
        &mut self,
        audio: &mut Audio,
        custom_stations: &[RadioStation],
    ) -> Option<String> {
        let stream = self.radio_stream.as_ref()?;
        let state = stream.state();
        let title = stream.title();
        let station_name = self
            .current_station(custom_stations)
            .map(|s| s.name)
            .unwrap_or_else(|| "Cab radio".to_string());

        if self.last_radio_state.as_ref() != Some(&state) {
            self.last_radio_state = Some(state.clone());
            match state {
                StreamState::Connecting => return None,
                StreamState::Playing => {
                    if let Some(t) = title {
                        self.last_title = Some(t.clone());
                        return Some(format!("{station_name}: {t}."));
                    }
                    return Some(format!("{station_name} playing."));
                }
                StreamState::Reconnecting => {
                    return Some(format!("{station_name} reconnecting."));
                }
                StreamState::Failed(reason) => {
                    log::warn!("cab radio stream failed ({station_name}): {reason}");
                    if self.radio_sound != Sound::NONE {
                        audio.stop(self.radio_sound, 100);
                        self.radio_sound = Sound::NONE;
                    }
                    self.radio_stream = None;
                    return Some(format!("{station_name} unavailable: {reason}."));
                }
            }
        }

        if state == StreamState::Playing {
            if let Some(t) = title {
                if self.last_title.as_ref() != Some(&t) {
                    self.last_title = Some(t.clone());
                    return Some(format!("Now playing: {t}."));
                }
            }
        }

        None
    }
}

impl Default for CabAudioController {
    fn default() -> Self {
        Self::new()
    }
}
