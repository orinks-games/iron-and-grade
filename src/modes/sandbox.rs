//! Free-work Sandbox mode with configurable site size, soil, weather, wind, utilities, and all 7 machines.

use hearken::Vec3;
use serde::{Deserialize, Serialize};

use crate::audio::band::StyleKind;
use crate::audio::soundtrack;
use crate::modes::{GameModeKind, SiteSession};
use crate::sim::{
    BuriedUtility, CraneTarget, MachineKind, MachineState, SiteWorld, SoilType, UtilityKind,
    WeatherKind, WorkPhase, WorkPhaseKind,
};

/// Terrain grid dimensions for a Sandbox site.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SandboxSize {
    Small,
    Medium,
    Large,
}

impl SandboxSize {
    pub const ALL: [SandboxSize; 3] = [SandboxSize::Small, SandboxSize::Medium, SandboxSize::Large];

    pub fn label(self) -> &'static str {
        match self {
            SandboxSize::Small => "Small (40m x 40m)",
            SandboxSize::Medium => "Medium (56m x 56m)",
            SandboxSize::Large => "Large (81m x 81m)",
        }
    }

    pub fn dimensions(self) -> (usize, usize, f32) {
        match self {
            SandboxSize::Small => (10, 10, 4.0),
            SandboxSize::Medium => (14, 14, 4.0),
            SandboxSize::Large => (18, 18, 4.5),
        }
    }
}

/// Player-configurable parameters for generating a Sandbox work site.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SandboxConfig {
    pub size: SandboxSize,
    pub soil: SoilType,
    pub weather: WeatherKind,
    pub wind_level: f32,
    pub utility_count: usize,
    pub machine: MachineKind,
    pub phase_kind: WorkPhaseKind,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            size: SandboxSize::Medium,
            soil: SoilType::Gravel,
            weather: WeatherKind::Clear,
            wind_level: 1.0,
            utility_count: 2,
            machine: MachineKind::Dozer,
            phase_kind: WorkPhaseKind::Grade,
        }
    }
}

fn phase_machine_for(kind: WorkPhaseKind) -> MachineKind {
    match kind {
        WorkPhaseKind::ClearDebris => MachineKind::SkidSteer,
        WorkPhaseKind::Excavate => MachineKind::Excavator,
        WorkPhaseKind::HaulMaterial => MachineKind::DumpTruck,
        WorkPhaseKind::Grade => MachineKind::Dozer,
        WorkPhaseKind::Compact => MachineKind::Compactor,
        WorkPhaseKind::PourConcrete => MachineKind::ConcreteMixer,
        WorkPhaseKind::CraneErect => MachineKind::Crane,
    }
}

/// Builds an open Sandbox [`SiteSession`] spawning all 7 equipment classes along the yard edge
/// with unlimited resources and `active_machine_idx` focused on `config.machine`.
pub fn start_sandbox(config: &SandboxConfig) -> SiteSession {
    let (cols, rows, cell_size) = config.size.dimensions();
    let mut world = SiteWorld::new(cols, rows, cell_size);
    world.weather = config.weather;
    let wind_scale = if config.wind_level.is_finite() {
        config.wind_level.clamp(0.0, 3.0)
    } else {
        1.0
    };
    world.wind_mps = config.weather.base_wind_mps() * wind_scale;
    world.wind_gust_mps = world.wind_mps * 1.30;

    let width = cols as f32 * cell_size;
    let height = rows as f32 * cell_size;
    world.refuel_pos = Vec3::new(3.0, 3.0, 0.0);
    world.stockpile_pos = Vec3::new(width * 0.22, height * 0.35, 0.0);
    world.dump_pos = Vec3::new(width * 0.80, height * 0.35, 0.0);
    world.haul_gate_pos = Vec3::new(width * 0.85, height * 0.75, 0.0);

    let zone_c0 = 2usize;
    let zone_c1 = (cols - 3).min(zone_c0 + 4);
    let zone_r0 = 3usize;
    let zone_r1 = (rows - 3).min(zone_r0 + 3);

    for r in 0..rows {
        for c in 0..cols {
            let cell = &mut world.cells[r * cols + c];
            cell.soil = config.soil;
            if (zone_c0..=zone_c1).contains(&c) && (zone_r0..=zone_r1).contains(&r) {
                cell.work_zone = true;
                match config.phase_kind {
                    WorkPhaseKind::ClearDebris => cell.debris_tons = 1.2,
                    WorkPhaseKind::Excavate => {
                        cell.elevation_m = 0.0;
                        cell.target_elevation_m = -0.8;
                    }
                    WorkPhaseKind::Grade => {
                        cell.elevation_m = if (c + r).is_multiple_of(2) {
                            0.40
                        } else {
                            -0.15
                        };
                        cell.target_elevation_m = 0.0;
                    }
                    WorkPhaseKind::Compact => cell.compaction_pct = 65.0,
                    WorkPhaseKind::PourConcrete => {
                        cell.concrete_poured_pct = 0.0;
                        cell.concrete_vibrated_pct = 0.0;
                    }
                    WorkPhaseKind::HaulMaterial | WorkPhaseKind::CraneErect => {}
                }
            }
        }
    }

    let util_kinds = [UtilityKind::Gas, UtilityKind::Electric, UtilityKind::Water];
    for u_idx in 0..config.utility_count {
        let c = (zone_c0 + u_idx).min(cols - 2);
        let r = if u_idx.is_multiple_of(2) {
            zone_r0.saturating_sub(1).max(1)
        } else {
            (zone_r1 + 1).min(rows - 2)
        };
        let pos = world.cell_center(c, r);
        world.utilities.push(BuriedUtility {
            id: u_idx + 1,
            pos: Vec3::new(pos.x, pos.y, 0.0),
            radius_m: 1.5,
            depth_m: 1.1,
            kind: util_kinds[u_idx % util_kinds.len()],
            struck: false,
        });
    }

    let crane_pad = Vec3::new(width * 0.55, height * 0.62, 0.0);
    world.crane_targets.push(CraneTarget {
        id: 1,
        label: "Steel Girder".to_string(),
        pickup: Vec3::new(
            (crane_pad.x - 10.0).max(3.0),
            (crane_pad.y + 4.0).min(height - 3.0),
            0.0,
        ),
        place: Vec3::new(
            (crane_pad.x + 10.0).min(width - 3.0),
            (crane_pad.y + 4.0).min(height - 3.0),
            0.0,
        ),
        weight_tons: 8.5,
        rigged: false,
        placed: false,
    });
    world.crane_targets.push(CraneTarget {
        id: 2,
        label: "Precast Deck Panel".to_string(),
        pickup: Vec3::new(crane_pad.x, (crane_pad.y + 11.0).min(height - 3.0), 0.0),
        place: Vec3::new((crane_pad.x + 11.0).min(width - 3.0), crane_pad.y, 0.0),
        weight_tons: 9.5,
        rigged: false,
        placed: false,
    });

    world
        .structures
        .push((Vec3::new(width * 0.14, height * 0.86, 0.0), 1.8));
    world
        .structures
        .push((Vec3::new(width * 0.86, height * 0.86, 0.0), 1.8));

    world.phases.push(WorkPhase {
        kind: config.phase_kind,
        label: format!("Sandbox {}", config.phase_kind.label()),
        required_machine: phase_machine_for(config.phase_kind),
        progress: 0.0,
        completed: false,
        assigned_crew_id: None,
        target_trips: if config.phase_kind == WorkPhaseKind::HaulMaterial {
            3
        } else {
            0
        },
        done_trips: 0,
    });
    world.recompute_phase_progress();

    // Spawn all 7 machines along the yard staging edge (y = 4.0m).
    let all_kinds = MachineKind::all();
    let max_x = (width - 2.5).max(3.0);
    let machines: Vec<MachineState> = all_kinds
        .iter()
        .enumerate()
        .map(|(idx, &kind)| {
            let x = (4.0 + idx as f32 * 4.5).min(max_x);
            let pos = Vec3::new(x, 4.0, 0.0);
            MachineState::for_kind(idx + 1, format!("Yard {}", kind.label()), kind, pos)
        })
        .collect();

    let active_machine_idx = machines
        .iter()
        .position(|m| m.kind == config.machine)
        .unwrap_or(0);

    SiteSession {
        mode: GameModeKind::Sandbox,
        title: format!("Sandbox — {}", config.size.label()),
        briefing: format!(
            "Free operation in {} soil under {} weather. Press Tab to switch among all 7 parked machines.",
            config.soil.label(),
            config.weather.label()
        ),
        style_kind: StyleKind::SteadyGrade,
        music_key: soundtrack::key_for_tier(config.machine.tier()),
        site: world,
        machines,
        active_machine_idx,
        base_payout: 0,
        bonus: 0,
        penalty: 0,
        career_contract_id: None,
        cert_machine: None,
        cert_lesson_steps: Vec::new(),
        emergency_id: None,
        unlimited_resources: true,
        time_limit_s: None,
    }
}
