//! Timed Emergency Dispatch scenarios with Gold, Silver, Bronze, and Failed medal grading.

use hearken::Vec3;
use serde::{Deserialize, Serialize};

use crate::audio::band::StyleKind;
use crate::audio::soundtrack;
use crate::career::contracts::spawn_positions_for_site;
use crate::modes::{GameModeKind, SiteSession};
use crate::sim::{
    BuriedUtility, CraneTarget, InspectionGrade, InspectionReport, MachineKind, MachineState,
    SiteWorld, SoilType, UtilityKind, WeatherKind, WorkPhase, WorkPhaseKind,
};

/// Identifiers for the five Emergency Dispatch operations.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EmergencyKind {
    StormDebris,
    RoadWashout,
    EmergencyBridgeShoring,
    MudslideClearing,
    BurstMainRescue,
}

impl EmergencyKind {
    pub const ALL: [EmergencyKind; 5] = [
        EmergencyKind::StormDebris,
        EmergencyKind::RoadWashout,
        EmergencyKind::EmergencyBridgeShoring,
        EmergencyKind::MudslideClearing,
        EmergencyKind::BurstMainRescue,
    ];

    pub fn id(self) -> &'static str {
        match self {
            EmergencyKind::StormDebris => "storm_debris",
            EmergencyKind::RoadWashout => "road_washout",
            EmergencyKind::EmergencyBridgeShoring => "emergency_bridge_shoring",
            EmergencyKind::MudslideClearing => "mudslide_clearing",
            EmergencyKind::BurstMainRescue => "burst_main_rescue",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            EmergencyKind::StormDebris => "Storm Debris Roadblock",
            EmergencyKind::RoadWashout => "Arterial Road Washout",
            EmergencyKind::EmergencyBridgeShoring => "Bridge Pier Emergency Shoring",
            EmergencyKind::MudslideClearing => "Highway Mudslide Clearing",
            EmergencyKind::BurstMainRescue => "Burst Water Main Rescue",
        }
    }
}

/// Medal awarded upon finishing an Emergency Dispatch shift.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmergencyMedal {
    Gold,
    Silver,
    Bronze,
    Failed,
}

impl EmergencyMedal {
    pub fn label(self) -> &'static str {
        match self {
            EmergencyMedal::Gold => "Gold",
            EmergencyMedal::Silver => "Silver",
            EmergencyMedal::Bronze => "Bronze",
            EmergencyMedal::Failed => "Failed",
        }
    }
}

/// Static scenario descriptor for an Emergency Dispatch mission.
#[derive(Clone, Debug, PartialEq)]
pub struct EmergencyScenario {
    pub kind: EmergencyKind,
    pub id: &'static str,
    pub title: &'static str,
    pub briefing: &'static str,
    pub weather: WeatherKind,
    pub time_limit_s: f64,
    pub gold_time_s: f64,
    pub silver_time_s: f64,
    pub base_payout: i64,
    pub required_machines: &'static [MachineKind],
}

/// Scored outcome of a completed Emergency Dispatch shift.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct EmergencyResult {
    pub kind: EmergencyKind,
    pub medal: EmergencyMedal,
    pub overall_score: f32,
    pub safety_score: f32,
    pub elapsed_s: f64,
    pub time_limit_s: f64,
    pub payout: i64,
    pub summary: String,
}

/// Returns all 5 Emergency Dispatch scenarios.
pub fn all_emergencies() -> Vec<EmergencyScenario> {
    EmergencyKind::ALL
        .iter()
        .copied()
        .map(scenario_for)
        .collect()
}

/// Looks up the [`EmergencyScenario`] descriptor for `kind`.
pub fn scenario_for(kind: EmergencyKind) -> EmergencyScenario {
    match kind {
        EmergencyKind::StormDebris => EmergencyScenario {
            kind,
            id: kind.id(),
            title: kind.label(),
            briefing: "High winds felled trees and rubble across an emergency access road. Clear debris and re-level the gravel shoulder before the cutoff.",
            weather: WeatherKind::HighWind,
            time_limit_s: 150.0,
            gold_time_s: 85.0,
            silver_time_s: 120.0,
            base_payout: 12_000,
            required_machines: &[MachineKind::SkidSteer, MachineKind::Dozer],
        },
        EmergencyKind::RoadWashout => EmergencyScenario {
            kind,
            id: kind.id(),
            title: kind.label(),
            briefing: "Heavy rain washed out a county arterial embankment. Haul stone fill, regrade the lane, and compact to 95% Proctor density.",
            weather: WeatherKind::HeavyRain,
            time_limit_s: 240.0,
            gold_time_s: 140.0,
            silver_time_s: 195.0,
            base_payout: 24_000,
            required_machines: &[MachineKind::DumpTruck, MachineKind::Dozer, MachineKind::Compactor],
        },
        EmergencyKind::EmergencyBridgeShoring => EmergencyScenario {
            kind,
            id: kind.id(),
            title: kind.label(),
            briefing: "Scour undercut a river pier footing. Pour rapid-set concrete and hoist steel shoring bents under high wind gusts.",
            weather: WeatherKind::HighWind,
            time_limit_s: 240.0,
            gold_time_s: 145.0,
            silver_time_s: 200.0,
            base_payout: 36_000,
            required_machines: &[MachineKind::ConcreteMixer, MachineKind::Crane],
        },
        EmergencyKind::MudslideClearing => EmergencyScenario {
            kind,
            id: kind.id(),
            title: kind.label(),
            briefing: "A hillside mudslide buried two highway lanes over active power conduits. Excavate spoil cleanly, haul it off site, and sweep debris.",
            weather: WeatherKind::LightRain,
            time_limit_s: 220.0,
            gold_time_s: 130.0,
            silver_time_s: 180.0,
            base_payout: 28_000,
            required_machines: &[MachineKind::Excavator, MachineKind::DumpTruck, MachineKind::SkidSteer],
        },
        EmergencyKind::BurstMainRescue => EmergencyScenario {
            kind,
            id: kind.id(),
            title: kind.label(),
            briefing: "A ruptured municipal water main flooded the trench intersection beside live gas and electric lines. Excavate safely and compact backfill.",
            weather: WeatherKind::HeavyRain,
            time_limit_s: 210.0,
            gold_time_s: 125.0,
            silver_time_s: 175.0,
            base_payout: 26_000,
            required_machines: &[MachineKind::Excavator, MachineKind::Compactor],
        },
    }
}

fn phase(kind: WorkPhaseKind, machine: MachineKind, label: &str, target_trips: u32) -> WorkPhase {
    WorkPhase {
        kind,
        label: label.to_string(),
        required_machine: machine,
        progress: 0.0,
        completed: false,
        assigned_crew_id: None,
        target_trips,
        done_trips: 0,
    }
}

/// Launches a timed Emergency Dispatch [`SiteSession`] for `kind`.
pub fn start_emergency(kind: EmergencyKind) -> SiteSession {
    let sc = scenario_for(kind);
    let mut world = SiteWorld::new(12, 10, 4.0);
    world.weather = sc.weather;
    world.wind_mps = sc.weather.base_wind_mps();
    world.wind_gust_mps = sc.weather.base_wind_mps() * 1.30;
    world.deadline_s = Some(sc.time_limit_s);

    let width = world.cols as f32 * world.cell_size_m;
    let height = world.rows as f32 * world.cell_size_m;
    world.stockpile_pos = Vec3::new(8.0, 10.0, 0.0);
    world.dump_pos = Vec3::new(width - 6.0, 10.0, 0.0);
    world.haul_gate_pos = Vec3::new(width - 5.0, height * 0.55, 0.0);
    world.refuel_pos = Vec3::new(4.0, 4.0, 0.0);

    match kind {
        EmergencyKind::StormDebris => {
            for r in 3..=4 {
                for c in 2..=6 {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.soil = SoilType::Gravel;
                    cell.debris_tons = 1.4;
                    cell.elevation_m = 0.25;
                    cell.target_elevation_m = 0.0;
                }
            }
            world.phases = vec![
                phase(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Clear storm timber and debris",
                    0,
                ),
                phase(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Re-level emergency access lane",
                    0,
                ),
            ];
        }
        EmergencyKind::RoadWashout => {
            for r in 3..=5 {
                for c in 3..=6 {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.soil = if r == 4 {
                        SoilType::Mud
                    } else {
                        SoilType::Gravel
                    };
                    cell.elevation_m = -0.35;
                    cell.target_elevation_m = 0.0;
                    cell.compaction_pct = 62.0;
                }
            }
            // Add high cut material at edge cells so Dozer can cut & fill washout depressions.
            for c in 3..=6 {
                let cell = &mut world.cells[3 * world.cols + c];
                cell.elevation_m = 0.45;
            }
            world.phases = vec![
                phase(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul emergency stone fill",
                    2,
                ),
                phase(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Regrade washed roadbed",
                    0,
                ),
                phase(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact repaired arterial lanes",
                    0,
                ),
            ];
        }
        EmergencyKind::EmergencyBridgeShoring => {
            for r in 3..=4 {
                for c in 3..=4 {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.soil = SoilType::Gravel;
                    cell.concrete_poured_pct = 0.0;
                    cell.concrete_vibrated_pct = 0.0;
                }
            }
            let pad = Vec3::new(width * 0.50, height * 0.55, 0.0);
            world.crane_targets.push(CraneTarget {
                id: 1,
                label: "Shoring Bent North".to_string(),
                pickup: Vec3::new(pad.x - 10.0, pad.y + 4.0, 0.0),
                place: Vec3::new(pad.x + 9.0, pad.y + 5.0, 0.0),
                weight_tons: 9.0,
                rigged: false,
                placed: false,
            });
            world.crane_targets.push(CraneTarget {
                id: 2,
                label: "Shoring Bent South".to_string(),
                pickup: Vec3::new(pad.x, pad.y + 11.0, 0.0),
                place: Vec3::new(pad.x + 10.0, pad.y - 3.0, 0.0),
                weight_tons: 10.0,
                rigged: false,
                placed: false,
            });
            world.phases = vec![
                phase(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour rapid-set pier footing",
                    0,
                ),
                phase(
                    WorkPhaseKind::CraneErect,
                    MachineKind::Crane,
                    "Set steel shoring bents",
                    0,
                ),
            ];
        }
        EmergencyKind::MudslideClearing => {
            for r in 3..=4 {
                for c in 2..=5 {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.soil = SoilType::Mud;
                    cell.debris_tons = 1.2;
                    cell.elevation_m = 0.65;
                    cell.target_elevation_m = 0.0;
                }
            }
            world.utilities.push(BuriedUtility {
                id: 1,
                pos: world.cell_center(3, 2),
                radius_m: 1.5,
                depth_m: 1.0,
                kind: UtilityKind::Electric,
                struck: false,
            });
            world.phases = vec![
                phase(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate mudslide mass",
                    0,
                ),
                phase(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul slide spoil off highway",
                    2,
                ),
                phase(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Scrape remaining slide debris",
                    0,
                ),
            ];
        }
        EmergencyKind::BurstMainRescue => {
            for r in 3..=4 {
                for c in 3..=5 {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.soil = SoilType::Mud;
                    cell.elevation_m = 0.0;
                    cell.target_elevation_m = -0.8;
                    cell.compaction_pct = 64.0;
                }
            }
            world.utilities.push(BuriedUtility {
                id: 1,
                pos: world.cell_center(3, 2),
                radius_m: 1.5,
                depth_m: 1.0,
                kind: UtilityKind::Gas,
                struck: false,
            });
            world.utilities.push(BuriedUtility {
                id: 2,
                pos: world.cell_center(4, 5),
                radius_m: 1.5,
                depth_m: 1.0,
                kind: UtilityKind::Electric,
                struck: false,
            });
            world.phases = vec![
                phase(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate burst main trench",
                    0,
                ),
                phase(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact repaired trench backfill",
                    0,
                ),
            ];
        }
    }

    world
        .structures
        .push((Vec3::new(width * 0.12, height * 0.85, 0.0), 1.8));
    world
        .structures
        .push((Vec3::new(width * 0.85, height * 0.85, 0.0), 1.8));
    world.recompute_phase_progress();

    let spawns = spawn_positions_for_site(&world, sc.required_machines);
    let machines: Vec<MachineState> = sc
        .required_machines
        .iter()
        .zip(spawns)
        .enumerate()
        .map(|(i, (&m_kind, pos))| {
            let mut ms = MachineState::for_kind(
                i + 1,
                format!("ERU-{} {}", m_kind.short_code(), i + 1),
                m_kind,
                pos,
            );
            if m_kind == MachineKind::DumpTruck {
                ms.heading_deg = 90.0;
            }
            ms
        })
        .collect();

    SiteSession {
        mode: GameModeKind::Emergency,
        title: sc.title.to_string(),
        briefing: sc.briefing.to_string(),
        style_kind: StyleKind::EmergencyRush,
        music_key: soundtrack::KEY_EMERGENCY,
        site: world,
        machines,
        active_machine_idx: 0,
        base_payout: sc.base_payout,
        bonus: sc.base_payout / 4,
        penalty: sc.base_payout / 5,
        career_contract_id: None,
        cert_machine: None,
        cert_lesson_steps: Vec::new(),
        emergency_id: Some(sc.id.to_string()),
        unlimited_resources: false,
        time_limit_s: Some(sc.time_limit_s),
    }
}

/// Starts an Emergency Dispatch [`SiteSession`] by string identifier (`SiteSession::emergency_id`).
pub fn start_emergency_by_id(id: &str) -> Option<SiteSession> {
    EmergencyKind::from_id(id).map(start_emergency)
}

/// Evaluates an Emergency Dispatch shift [`InspectionReport`] and elapsed time into a medal rating.
pub fn evaluate_emergency(
    kind: EmergencyKind,
    report: &InspectionReport,
    elapsed_s: f64,
) -> EmergencyResult {
    let sc = scenario_for(kind);
    let in_time = elapsed_s <= sc.time_limit_s;
    let passed = report.grade != InspectionGrade::Failed && in_time && report.safety_score >= 60.0;

    let medal = if !passed {
        EmergencyMedal::Failed
    } else if elapsed_s <= sc.gold_time_s
        && report.overall_score >= 90.0
        && report.safety_score >= 99.0
    {
        EmergencyMedal::Gold
    } else if elapsed_s <= sc.silver_time_s
        && report.overall_score >= 78.0
        && report.safety_score >= 75.0
    {
        EmergencyMedal::Silver
    } else {
        EmergencyMedal::Bronze
    };

    let payout = match medal {
        EmergencyMedal::Gold => (report.final_payout + sc.base_payout / 5).max(0),
        EmergencyMedal::Silver => report.final_payout.max(0),
        EmergencyMedal::Bronze => ((report.final_payout * 85) / 100).max(0),
        EmergencyMedal::Failed => -report.fines,
    };

    let summary = format!(
        "{}: {} medal ({:.0}% quality, {:.0}% safety, {:.1}s / {:.0}s limit). Payout ${}.",
        sc.title,
        medal.label(),
        report.overall_score,
        report.safety_score,
        elapsed_s,
        sc.time_limit_s,
        payout
    );

    EmergencyResult {
        kind,
        medal,
        overall_score: report.overall_score,
        safety_score: report.safety_score,
        elapsed_s,
        time_limit_s: sc.time_limit_s,
        payout,
        summary,
    }
}

/// Evaluates an Emergency Dispatch shift by string identifier.
pub fn evaluate_emergency_by_id(
    id: &str,
    report: &InspectionReport,
    elapsed_s: f64,
) -> Option<EmergencyResult> {
    EmergencyKind::from_id(id).map(|k| evaluate_emergency(k, report, elapsed_s))
}
