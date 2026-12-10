//! Construction crew commentary roles, Kokoro voice setup, and callout helpers.

use hearken::voice::{Role, Voice, VoiceConfig};
use hearken::{Ctx, EventPriority, Game, Line};

use crate::{IronAndGradeGame, SiteCategory};

/// Role id for the on-site spotter and foreman.
pub const ROLE_FOREMAN: &str = "foreman";

/// Role id for radio dispatch and career office updates.
pub const ROLE_DISPATCH: &str = "dispatch";

/// Role id for the building and safety inspector.
pub const ROLE_INSPECTOR: &str = "inspector";

/// Crew voice roles exposed to Hearken's voice settings and Kokoro synthesizer.
pub const CREW: &[Role] = &[
    Role {
        id: ROLE_FOREMAN,
        label: "Site foreman",
        default_voice: "am_michael",
        sample: "Check your grade stake and hold clear of the marked utility line.",
    },
    Role {
        id: ROLE_DISPATCH,
        label: "Site dispatch",
        default_voice: "af_sarah",
        sample: "Dispatch copy. New work order is open at the north lot.",
    },
    Role {
        id: ROLE_INSPECTOR,
        label: "Building inspector",
        default_voice: "bm_george",
        sample: "Inspector on site. Checking compaction density and elevation tolerances.",
    },
];

/// Creates a commentary line spoken by the site foreman.
pub fn foreman(text: impl Into<String>) -> Line<SiteCategory> {
    Line::new(ROLE_FOREMAN, text).category(SiteCategory::Spotter)
}

/// Creates a commentary line spoken by site dispatch.
pub fn dispatch(text: impl Into<String>) -> Line<SiteCategory> {
    Line::new(ROLE_DISPATCH, text).category(SiteCategory::Dispatch)
}

/// Creates a commentary line spoken by the building inspector.
pub fn inspector(text: impl Into<String>) -> Line<SiteCategory> {
    Line::new(ROLE_INSPECTOR, text)
        .category(SiteCategory::Dispatch)
        .priority(EventPriority::Important)
}

/// Installs the Kokoro crew voice commentary service on `ctx`.
pub fn install_crew_voice(ctx: &mut Ctx<IronAndGradeGame>) {
    ctx.set_commentary(Box::new(Voice::new(ctx, VoiceConfig::new(CREW))));
}

/// Pre-warms common shift callouts into the commentary cache without speaking them.
pub fn prime_common_lines<G: Game<Category = SiteCategory>>(ctx: &mut Ctx<G>) {
    let lines = [
        foreman("Grade locked.").terse("Locked."),
        foreman("Utility line ahead, hold cut.")
            .category(SiteCategory::Hazard)
            .terse("Utility ahead."),
        foreman("Compaction target reached.").terse("Compacted."),
        foreman("Load rigged, clear the swing zone.").terse("Rigged."),
        foreman("Load set on target.").terse("Placed."),
        foreman("Concrete pour active.").terse("Pouring."),
        foreman("Concrete vibrator running.").terse("Vibrating."),
        foreman("Outriggers deployed.").terse("Outriggers out."),
        foreman("Outriggers stowed.").terse("Outriggers in."),
        foreman("Overload warning, reduce boom radius.")
            .category(SiteCategory::Hazard)
            .terse("Overload warning."),
        foreman("Low fuel warning.")
            .category(SiteCategory::Hazard)
            .terse("Low fuel."),
        dispatch("Phase complete. Move to next work order.").terse("Phase complete."),
        dispatch("Shift complete. Standing by for site inspection."),
        inspector("Site inspection passed."),
    ];
    ctx.prime_commentary(&lines);
}
