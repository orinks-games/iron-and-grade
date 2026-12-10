//! Procedural dynamic band bank, construction style sheets, and playback controller.

use hearken::band::{
    Band, BandState, Bank, Feel, Instrument, Kit, Part, Play, Role, Scale, Song, Style, Turn,
};
use hearken::Audio;

/// Named dynamic band style sheets tuned for job-site pacing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleKind {
    SteadyGrade,
    HeavyIron,
    EmergencyRush,
}

impl StyleKind {
    pub const ALL: [StyleKind; 3] = [
        StyleKind::SteadyGrade,
        StyleKind::HeavyIron,
        StyleKind::EmergencyRush,
    ];

    pub fn style(self) -> Style {
        match self {
            StyleKind::SteadyGrade => steady_grade(),
            StyleKind::HeavyIron => heavy_iron(),
            StyleKind::EmergencyRush => emergency_rush(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StyleKind::SteadyGrade => "Steady Grade",
            StyleKind::HeavyIron => "Heavy Iron",
            StyleKind::EmergencyRush => "Emergency Rush",
        }
    }
}

/// Instrument and drum kit bank used by all Iron & Grade dynamic band styles.
pub fn construction_bank() -> Bank {
    let mut bank = Bank::new("band");
    bank.instruments.push(Instrument {
        name: "bass".into(),
        low: 28,
        high: 55,
        samples: (28..=55).step_by(3).collect(),
        length_s: 2.5,
        release_ms: 85,
    });
    bank.instruments.push(Instrument {
        name: "guitar".into(),
        low: 45,
        high: 81,
        samples: (45..=81).step_by(3).collect(),
        length_s: 2.2,
        release_ms: 75,
    });
    bank.instruments.push(Instrument {
        name: "organ".into(),
        low: 48,
        high: 84,
        samples: (48..=84).step_by(3).collect(),
        length_s: 3.0,
        release_ms: 110,
    });
    bank.kits.push(Kit {
        name: "rock".into(),
        hits: ["kick", "snare", "hat", "open", "crash", "rim", "perc"]
            .iter()
            .map(|h| ((*h).to_string(), (*h).to_string()))
            .collect(),
    });
    bank
}

/// Mid-tempo earthwork and finish-grading band sheet.
pub fn steady_grade() -> Style {
    let mut style = Style::new(
        "iron-and-grade/steady_grade",
        (88.0, 108.0),
        &[Scale::Major, Scale::Mixolydian, Scale::Pentatonic],
    )
    .swing(0.0, 0.15)
    .busy(0.25, 0.55)
    .phrase_bars(4)
    .part(
        Part::new(
            Role::Base,
            Play::Bass {
                patterns: vec!["root_fifth".into(), "walk".into(), "rock".into()],
            },
            &["bass"],
        )
        .volume(0.85),
    )
    .part(
        Part::new(Role::Base, Play::Pad, &["organ"])
            .pan(-0.2)
            .volume(0.50)
            .range(48, 72),
    )
    .part(
        Part::new(
            Role::Pulse,
            Play::Drums {
                grooves: vec!["backbeat".into(), "train".into()],
            },
            &["rock"],
        )
        .volume(0.75),
    )
    .part(
        Part::new(Role::Melody, Play::Lead, &["guitar", "organ"])
            .pan(0.2)
            .volume(0.70)
            .range(54, 78),
    )
    .part(
        Part::new(Role::Lift, Play::Comp, &["guitar"])
            .pan(-0.35)
            .volume(0.58)
            .range(48, 72),
    )
    .part(
        Part::new(Role::Lift, Play::Counter, &["organ"])
            .pan(0.30)
            .volume(0.52)
            .range(52, 74),
    )
    .part(Part::new(Role::Hurry, Play::Rush, &["rock"]).volume(0.55))
    .part(
        Part::new(Role::Danger, Play::Drone, &["bass", "organ"])
            .volume(0.52)
            .range(36, 60),
    );
    style.volume = 0.78;
    style
}

/// Driving heavy-equipment and structural steel band sheet.
pub fn heavy_iron() -> Style {
    let mut style = Style::new(
        "iron-and-grade/heavy_iron",
        (108.0, 130.0),
        &[
            Scale::Dorian,
            Scale::Minor,
            Scale::Blues,
            Scale::MinorPentatonic,
        ],
    )
    .swing(0.0, 0.10)
    .busy(0.40, 0.72)
    .phrase_bars(4)
    .part(
        Part::new(
            Role::Base,
            Play::Bass {
                patterns: vec!["rock".into(), "pulse".into(), "dub".into()],
            },
            &["bass"],
        )
        .volume(0.90),
    )
    .part(
        Part::new(Role::Base, Play::Pad, &["organ"])
            .pan(-0.25)
            .volume(0.52)
            .range(48, 69),
    )
    .part(
        Part::new(
            Role::Pulse,
            Play::Drums {
                grooves: vec!["four".into(), "backbeat".into(), "break".into()],
            },
            &["rock"],
        )
        .volume(0.82),
    )
    .part(
        Part::new(Role::Melody, Play::Lead, &["guitar", "organ"])
            .pan(0.25)
            .volume(0.72)
            .range(52, 79),
    )
    .part(
        Part::new(Role::Lift, Play::Arp, &["guitar"])
            .pan(-0.30)
            .volume(0.58)
            .range(54, 76),
    )
    .part(
        Part::new(Role::Lift, Play::Counter, &["organ"])
            .pan(0.35)
            .volume(0.52)
            .range(52, 72),
    )
    .part(Part::new(Role::Hurry, Play::Rush, &["rock"]).volume(0.62))
    .part(
        Part::new(Role::Danger, Play::Drone, &["bass"])
            .volume(0.60)
            .range(28, 48),
    );
    style.volume = 0.78;
    style
}

/// Fast emergency dispatch and storm-clearing band sheet.
pub fn emergency_rush() -> Style {
    let mut style = Style::new(
        "iron-and-grade/emergency_rush",
        (132.0, 156.0),
        &[
            Scale::Minor,
            Scale::Phrygian,
            Scale::HarmonicMinor,
            Scale::Dorian,
        ],
    )
    .swing(0.0, 0.0)
    .busy(0.58, 0.88)
    .phrase_bars(4)
    .part(
        Part::new(
            Role::Base,
            Play::Bass {
                patterns: vec!["synth".into(), "pulse".into(), "rock".into()],
            },
            &["bass"],
        )
        .volume(0.90),
    )
    .part(
        Part::new(Role::Base, Play::Pad, &["organ"])
            .pan(-0.20)
            .volume(0.48)
            .range(48, 72),
    )
    .part(
        Part::new(
            Role::Pulse,
            Play::Drums {
                grooves: vec!["break".into(), "march".into(), "four".into()],
            },
            &["rock"],
        )
        .volume(0.86),
    )
    .part(
        Part::new(Role::Melody, Play::Lead, &["guitar", "organ"])
            .pan(0.20)
            .volume(0.72)
            .range(55, 81),
    )
    .part(
        Part::new(Role::Lift, Play::Arp, &["guitar", "organ"])
            .pan(-0.35)
            .volume(0.62)
            .range(55, 79),
    )
    .part(Part::new(Role::Hurry, Play::Rush, &["rock"]).volume(0.72))
    .part(
        Part::new(Role::Danger, Play::Drone, &["bass", "organ"])
            .volume(0.64)
            .range(36, 60),
    );
    style.hurry_speedup = 0.08;
    style.volume = 0.78;
    style
}

/// Runtime wrapper around [`hearken::band::Band`] for active job sites.
pub struct SiteBand {
    bank: Bank,
    band: Option<Band>,
    active_style: Option<StyleKind>,
}

impl SiteBand {
    pub fn new() -> Self {
        Self {
            bank: construction_bank(),
            band: None,
            active_style: None,
        }
    }

    pub fn bank(&self) -> &Bank {
        &self.bank
    }

    pub fn style_kind(&self) -> Option<StyleKind> {
        self.active_style
    }

    pub fn is_active(&self) -> bool {
        self.band
            .as_ref()
            .is_some_and(|b| matches!(b.state(), BandState::CountingIn | BandState::Playing))
    }

    /// Starts playing `style_kind` from `seed` at `feel`.
    pub fn start_style(&mut self, audio: &mut Audio, style_kind: StyleKind, seed: u64, feel: Feel) {
        if let Some(mut old) = self.band.take() {
            old.stop(audio, 180);
        }
        let style = style_kind.style();
        let song = Song::compose(&style, &self.bank, seed).live();
        let mut band = Band::new(song, self.bank.clone());
        band.start(audio, feel);
        self.band = Some(band);
        self.active_style = Some(style_kind);
    }

    /// Updates band intensity, layers, and note scheduling for this frame.
    pub fn follow(&mut self, audio: &mut Audio, feel: Feel, dt: f64) {
        if let Some(band) = self.band.as_mut() {
            band.follow(audio, feel, dt);
        }
    }

    /// Queues a drum fill over the end of the current bar.
    pub fn fill(&mut self, audio: &Audio) {
        if let Some(band) = self.band.as_mut() {
            band.fill(audio);
        }
    }

    /// Moves to the next section at the next bar line.
    pub fn next_section(&mut self) {
        if let Some(band) = self.band.as_mut() {
            band.next_section();
        }
    }

    /// Turns the live song toward `turn` at the next bar line.
    pub fn turn(&mut self, audio: &Audio, turn: Turn, salt: u64) {
        if let Some(band) = self.band.as_mut() {
            let next = band.song().turned(&self.bank, turn, salt);
            band.turn(audio, next);
        }
    }

    /// Stops all band playback over `fade_ms`.
    pub fn stop(&mut self, audio: &mut Audio, fade_ms: u32) {
        if let Some(mut band) = self.band.take() {
            band.stop(audio, fade_ms);
        }
        self.active_style = None;
    }
}

impl Default for SiteBand {
    fn default() -> Self {
        Self::new()
    }
}
