//! Audio subsystems: synthesis recipes, dynamic band, cab radio, and soundtrack.

pub mod band;
pub mod radio;
pub mod soundtrack;
pub mod synth;

pub use band::{construction_bank, emergency_rush, heavy_iron, steady_grade, SiteBand, StyleKind};
pub use radio::{all_stations, CabAudioController, PRESET_STATIONS};
pub use soundtrack::{configure_album, key_for_tier, tracks};
pub use synth::{
    builtin_clips, compactor_drum, diesel_engine, grade_laser, hydraulic_system, lmi_alarm,
    mixer_drum, utility_locator, BUILTIN_CLIP_KEYS,
};
