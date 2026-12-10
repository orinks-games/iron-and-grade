//! Soundtrack track catalog and album export configuration.

use hearken::soundtrack::AlbumOptions;
use hearken::{Ctx, Game, Track};

pub const KEY_TITLE: &str = "music/title";
pub const KEY_OFFICE: &str = "music/office";
pub const KEY_TIER1_GRADE: &str = "music/tier1_grade";
pub const KEY_TIER2_MUNICIPAL: &str = "music/tier2_municipal";
pub const KEY_TIER3_COMMERCIAL: &str = "music/tier3_commercial";
pub const KEY_TIER4_CIVIL: &str = "music/tier4_civil";
pub const KEY_TIER5_MEGA: &str = "music/tier5_mega";
pub const KEY_EMERGENCY: &str = "music/emergency";

/// Returns the music clip key corresponding to a career contract tier (`1..=5`).
pub fn key_for_tier(tier: u8) -> &'static str {
    match tier {
        1 => KEY_TIER1_GRADE,
        2 => KEY_TIER2_MUNICIPAL,
        3 => KEY_TIER3_COMMERCIAL,
        4 => KEY_TIER4_CIVIL,
        _ => KEY_TIER5_MEGA,
    }
}

/// All 8 unlockable tracks in Iron & Grade's soundtrack.
pub fn tracks() -> Vec<Track> {
    vec![
        Track::clip("title", "Morning Roll Call", KEY_TITLE)
            .about("Plays on the main title screen before starting a shift.")
            .hint("Open the game and listen on the title menu.")
            .unlocked_by([KEY_TITLE])
            .open(),
        Track::clip("office", "Blueprints and Coffee", KEY_OFFICE)
            .about("Plays in the site office while reviewing contracts, fleet, and bids.")
            .hint("Visit the career site office menu.")
            .unlocked_by([KEY_OFFICE]),
        Track::clip("tier1_grade", "Dirt and Diesel", KEY_TIER1_GRADE)
            .about("Plays during Tier 1 Grade and Earthworks contracts.")
            .hint("Start a Tier 1 Grade & Earthworks job.")
            .unlocked_by([KEY_TIER1_GRADE]),
        Track::clip("tier2_municipal", "Fresh Asphalt", KEY_TIER2_MUNICIPAL)
            .about("Plays during Tier 2 Municipal Roads contracts.")
            .hint("Start a Tier 2 Municipal Roads job.")
            .unlocked_by([KEY_TIER2_MUNICIPAL]),
        Track::clip("tier3_commercial", "Steel Horizon", KEY_TIER3_COMMERCIAL)
            .about("Plays during Tier 3 Commercial Sites contracts.")
            .hint("Start a Tier 3 Commercial Sites job.")
            .unlocked_by([KEY_TIER3_COMMERCIAL]),
        Track::clip("tier4_civil", "Spanning the River", KEY_TIER4_CIVIL)
            .about("Plays during Tier 4 Civil Bridges and Channels contracts.")
            .hint("Start a Tier 4 Civil Bridges & Channels job.")
            .unlocked_by([KEY_TIER4_CIVIL]),
        Track::clip("tier5_mega", "Skyline Iron", KEY_TIER5_MEGA)
            .about("Plays during Tier 5 Mega Projects contracts.")
            .hint("Start a Tier 5 Mega Projects job.")
            .unlocked_by([KEY_TIER5_MEGA]),
        Track::clip("emergency", "Red-Light Dispatch", KEY_EMERGENCY)
            .about("Plays during Emergency Dispatch operations.")
            .hint("Respond to an Emergency Dispatch shift.")
            .unlocked_by([KEY_EMERGENCY]),
    ]
}

/// Enables album export from the Soundtrack menu once all tracks are unlocked.
pub fn configure_album<G: Game>(ctx: &mut Ctx<G>) {
    ctx.soundtrack.set_album(
        "",
        AlbumOptions {
            export: true,
            vary_export: false,
        },
    );
}
