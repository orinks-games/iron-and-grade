//! Quick Job mode exposing all 20 career contracts plus 7 single-machine drills.

use serde::{Deserialize, Serialize};

use crate::audio::band::StyleKind;
use crate::audio::soundtrack;
use crate::career::contracts::{
    build_site_for_contract, contract_by_id, curated_contracts, spawn_positions_for_site,
    HaulOption,
};
use crate::modes::certification::build_training_site;
use crate::modes::{GameModeKind, SiteSession};
use crate::sim::{MachineKind, MachineState, WeatherKind};

/// Kind of standalone shift listed on the Quick Job board.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuickJobCategory {
    Contract,
    MachineDrill,
}

/// Entry selectable in Quick Job mode.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct QuickJobEntry {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: QuickJobCategory,
    pub tier: u8,
    pub primary_machine: MachineKind,
    pub required_machines: Vec<MachineKind>,
    pub contract_id: Option<String>,
    pub drill_machine: Option<MachineKind>,
    pub base_payout: i64,
}

/// Returns all 27 Quick Job entries (20 contracts across Tiers 1..=5 plus 7 single-machine drills).
pub fn all_quick_jobs() -> Vec<QuickJobEntry> {
    let mut entries = Vec::with_capacity(27);

    for spec in curated_contracts() {
        let primary_machine = spec
            .required_machines
            .first()
            .copied()
            .unwrap_or(MachineKind::SkidSteer);
        entries.push(QuickJobEntry {
            id: spec.id.clone(),
            title: spec.title,
            description: spec.summary,
            category: QuickJobCategory::Contract,
            tier: spec.tier,
            primary_machine,
            required_machines: spec.required_machines,
            contract_id: Some(spec.id),
            drill_machine: None,
            base_payout: spec.base_payout,
        });
    }

    for &kind in MachineKind::all() {
        entries.push(QuickJobEntry {
            id: format!("drill_{}", kind.short_code().to_ascii_lowercase()),
            title: format!("{} Precision Drill", kind.label()),
            description: drill_description(kind).to_string(),
            category: QuickJobCategory::MachineDrill,
            tier: kind.tier(),
            primary_machine: kind,
            required_machines: vec![kind],
            contract_id: None,
            drill_machine: Some(kind),
            base_payout: 3_500 + (kind.tier() as i64) * 1_500,
        });
    }

    entries
}

fn drill_description(kind: MachineKind) -> &'static str {
    match kind {
        MachineKind::SkidSteer => "Focused debris scoop and dump cycle drill.",
        MachineKind::Excavator => "Focused trench cut beside a marked 811 gas line.",
        MachineKind::DumpTruck => "Focused muddy haul-road round trip drill.",
        MachineKind::Dozer => "Focused cut-to-fill finish grade lock drill.",
        MachineKind::Compactor => "Focused vibratory compaction density drill.",
        MachineKind::ConcreteMixer => "Focused slump-timed concrete pour and vibration drill.",
        MachineKind::Crane => {
            "Focused outrigger deployment, steel hoisting, and sway control drill."
        }
    }
}

/// Starts a playable [`SiteSession`] for `entry` under `weather`, supplying all required machinery.
pub fn start_quick_job(entry: &QuickJobEntry, weather: WeatherKind) -> SiteSession {
    if let Some(spec) = entry.contract_id.as_deref().and_then(contract_by_id) {
        let site = build_site_for_contract(&spec, weather, HaulOption::PaidDelivery);
        let spawns = spawn_positions_for_site(&site, &spec.required_machines);
        let machines: Vec<MachineState> = spec
            .required_machines
            .iter()
            .zip(spawns)
            .enumerate()
            .map(|(idx, (&kind, pos))| {
                let mut ms = MachineState::for_kind(
                    idx + 1,
                    format!("{} {}", kind.short_code(), idx + 1),
                    kind,
                    pos,
                );
                if kind == MachineKind::DumpTruck {
                    ms.heading_deg = 90.0;
                }
                ms
            })
            .collect();

        let style_kind = if spec.tier >= 3 {
            StyleKind::HeavyIron
        } else {
            StyleKind::SteadyGrade
        };

        return SiteSession {
            mode: GameModeKind::QuickJob,
            title: spec.title,
            briefing: format!("{} — {}", spec.client, spec.summary),
            style_kind,
            music_key: soundtrack::key_for_tier(spec.tier),
            site,
            machines,
            active_machine_idx: 0,
            base_payout: spec.base_payout,
            bonus: spec.deadline_bonus,
            penalty: spec.late_penalty,
            career_contract_id: None,
            cert_machine: None,
            cert_lesson_steps: Vec::new(),
            emergency_id: None,
            unlimited_resources: false,
            time_limit_s: Some(spec.shift_time_limit_s),
        };
    }

    let kind = entry.drill_machine.unwrap_or(entry.primary_machine);
    let time_limit = 150.0 + (kind.tier() as f64) * 20.0;
    let (mut site, machine) = build_training_site(kind, true, Some(time_limit));
    site.weather = weather;
    site.wind_mps = weather.base_wind_mps();
    site.wind_gust_mps = weather.base_wind_mps() * 1.25;

    let style_kind = if kind.tier() >= 3 {
        StyleKind::HeavyIron
    } else {
        StyleKind::SteadyGrade
    };

    SiteSession {
        mode: GameModeKind::QuickJob,
        title: entry.title.clone(),
        briefing: entry.description.clone(),
        style_kind,
        music_key: soundtrack::key_for_tier(entry.tier),
        site,
        machines: vec![machine],
        active_machine_idx: 0,
        base_payout: entry.base_payout,
        bonus: 1_000,
        penalty: 750,
        career_contract_id: None,
        cert_machine: None,
        cert_lesson_steps: Vec::new(),
        emergency_id: None,
        unlimited_resources: false,
        time_limit_s: Some(time_limit),
    }
}
