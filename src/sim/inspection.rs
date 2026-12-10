//! Final site inspection scoring, payouts, fines, and factual inspector reports.

use serde::{Deserialize, Serialize};

use crate::sim::site::{SiteWorld, WorkPhaseKind};
use crate::sim::units::fmt_money;
use crate::UnitSystem;

/// Overall quality rating issued by the building inspector.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectionGrade {
    Gold,
    Standard,
    Conditional,
    Failed,
}

impl InspectionGrade {
    /// Display name for the inspection grade.
    pub fn label(self) -> &'static str {
        match self {
            InspectionGrade::Gold => "Gold",
            InspectionGrade::Standard => "Standard",
            InspectionGrade::Conditional => "Conditional",
            InspectionGrade::Failed => "Failed",
        }
    }
}

/// Complete numerical and financial breakdown from a site inspection.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct InspectionReport {
    pub grade: InspectionGrade,
    pub elevation_score: f32,
    pub compaction_score: f32,
    pub concrete_score: f32,
    pub crane_score: f32,
    pub safety_score: f32,
    pub overall_score: f32,
    pub schedule_delta: i64,
    pub fines: i64,
    pub base_payout: i64,
    pub final_payout: i64,
    pub reputation_delta: i32,
    pub summary_lines: Vec<String>,
}

/// Evaluates `world` against tolerances, phase completion, deadlines, and safety incidents.
pub fn inspect_site(
    world: &SiteWorld,
    base_payout: i64,
    bonus: i64,
    penalty: i64,
) -> InspectionReport {
    let mut zone: Vec<usize> = world
        .cells
        .iter()
        .enumerate()
        .filter_map(|(i, c)| if c.work_zone { Some(i) } else { None })
        .collect();
    if zone.is_empty() {
        zone = (0..world.cells.len()).collect();
    }

    let has_compact = world
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::Compact);
    let has_concrete = world
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::PourConcrete);
    let has_crane = world
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::CraneErect)
        || !world.crane_targets.is_empty();
    let has_haul = world
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::HaulMaterial);
    let has_clear = world
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::ClearDebris);
    let has_earthwork = world
        .phases
        .iter()
        .any(|p| matches!(p.kind, WorkPhaseKind::Excavate | WorkPhaseKind::Grade));

    let elevation_score = if zone.is_empty() {
        100.0
    } else {
        let mut avg_err = 0.0f32;
        let mut avg_debris = 0.0f32;
        for &ci in &zone {
            let c = &world.cells[ci];
            avg_err += (c.elevation_m - c.target_elevation_m).abs();
            avg_debris += c.debris_tons.max(0.0);
        }
        avg_err /= zone.len() as f32;
        avg_debris /= zone.len() as f32;

        let grade_component = if avg_err <= 0.03 {
            100.0
        } else {
            (100.0 * (1.0 - ((avg_err - 0.03) / 0.50).min(1.0))).clamp(0.0, 100.0)
        };
        let debris_penalty = if has_clear {
            (avg_debris * 25.0).min(60.0)
        } else {
            (avg_debris * 10.0).min(30.0)
        };
        (grade_component - debris_penalty).clamp(0.0, 100.0)
    };

    let compaction_score = if has_compact && !zone.is_empty() {
        let sum: f32 = zone
            .iter()
            .map(|&ci| ((world.cells[ci].compaction_pct / 95.0) * 100.0).clamp(0.0, 100.0))
            .sum();
        (sum / zone.len() as f32).clamp(0.0, 100.0)
    } else {
        100.0
    };

    let concrete_score = if has_concrete && !zone.is_empty() {
        let sum: f32 = zone
            .iter()
            .map(|&ci| {
                let c = &world.cells[ci];
                (0.5 * c.concrete_poured_pct + 0.5 * c.concrete_vibrated_pct).clamp(0.0, 100.0)
            })
            .sum();
        let raw = sum / zone.len() as f32;
        (raw - world.rain_concrete_damage * 0.5).clamp(0.0, 100.0)
    } else {
        100.0
    };

    let crane_score = if has_crane {
        if world.crane_targets.is_empty() {
            100.0
        } else {
            let placed = world.crane_targets.iter().filter(|t| t.placed).count();
            (placed as f32 / world.crane_targets.len() as f32 * 100.0).clamp(0.0, 100.0)
        }
    } else {
        100.0
    };

    let haul_score = if has_haul {
        let mut target_sum = 0u32;
        let mut done_sum = 0u32;
        for p in &world.phases {
            if p.kind == WorkPhaseKind::HaulMaterial {
                target_sum += p.target_trips.max(1);
                done_sum += p.done_trips.min(p.target_trips.max(1));
            }
        }
        (done_sum as f32 / target_sum.max(1) as f32 * 100.0).clamp(0.0, 100.0)
    } else {
        100.0
    };

    let safety_score = (100.0
        - world.utility_strikes as f32 * 25.0
        - world.lmi_overloads as f32 * 15.0
        - world.collisions as f32 * 8.0)
        .clamp(0.0, 100.0);

    let mut weighted_sum = 0.0f32;
    let mut weight_total = 0.0f32;
    if has_earthwork || has_clear || world.phases.is_empty() {
        weighted_sum += elevation_score * 0.35;
        weight_total += 0.35;
    }
    if has_compact {
        weighted_sum += compaction_score * 0.25;
        weight_total += 0.25;
    }
    if has_concrete {
        weighted_sum += concrete_score * 0.25;
        weight_total += 0.25;
    }
    if has_crane {
        weighted_sum += crane_score * 0.25;
        weight_total += 0.25;
    }
    if has_haul {
        weighted_sum += haul_score * 0.25;
        weight_total += 0.25;
    }
    weighted_sum += safety_score * 0.20;
    weight_total += 0.20;

    let overall_score = if weight_total > 0.0 {
        (weighted_sum / weight_total).clamp(0.0, 100.0)
    } else {
        100.0
    };

    let all_phases_completed = world.phases.is_empty() || world.phases.iter().all(|p| p.completed);
    let avg_phase_progress = if world.phases.is_empty() {
        1.0
    } else {
        world.phases.iter().map(|p| p.progress).sum::<f32>() / world.phases.len() as f32
    };

    let grade = if world.utility_strikes >= 2
        || safety_score < 40.0
        || (!all_phases_completed && avg_phase_progress < 0.70)
    {
        InspectionGrade::Failed
    } else if all_phases_completed && overall_score >= 92.0 && safety_score >= 99.5 {
        InspectionGrade::Gold
    } else if all_phases_completed && overall_score >= 75.0 && safety_score >= 70.0 {
        InspectionGrade::Standard
    } else if overall_score >= 55.0 && safety_score >= 45.0 {
        InspectionGrade::Conditional
    } else {
        InspectionGrade::Failed
    };

    let schedule_delta = match world.deadline_s {
        Some(deadline) => {
            if world.elapsed_s <= deadline {
                bonus.max(0)
            } else {
                -(penalty.max(0))
            }
        }
        None => 0,
    };

    let fines = world.utility_strikes as i64 * 2_500
        + world.lmi_overloads as i64 * 1_000
        + world.collisions as i64 * 500;

    let (final_payout, reputation_delta) = match grade {
        InspectionGrade::Gold => ((base_payout + schedule_delta - fines).max(0), 15),
        InspectionGrade::Standard => ((base_payout + schedule_delta - fines).max(0), 8),
        InspectionGrade::Conditional => (
            ((base_payout * 70) / 100 + schedule_delta - fines).max(0),
            1,
        ),
        InspectionGrade::Failed => (-fines, -15),
    };

    let mut summary_lines = Vec::new();
    summary_lines.push(format!(
        "Inspection result: {}. Overall score {:.0}%.",
        grade.label(),
        overall_score.round()
    ));
    if has_earthwork || has_clear || world.phases.is_empty() {
        summary_lines.push(format!(
            "Elevation and grading accuracy: {:.0}%.",
            elevation_score.round()
        ));
    }
    if has_compact {
        summary_lines.push(format!(
            "Soil compaction density: {:.0}%.",
            compaction_score.round()
        ));
    }
    if has_concrete {
        summary_lines.push(format!(
            "Concrete pour and vibration: {:.0}%.",
            concrete_score.round()
        ));
    }
    if has_crane {
        summary_lines.push(format!(
            "Crane load placement: {:.0}%.",
            crane_score.round()
        ));
    }
    if world.utility_strikes == 0 && world.lmi_overloads == 0 && world.collisions == 0 {
        summary_lines.push("Safety record: zero incidents.".to_string());
    } else {
        summary_lines.push(format!(
            "Safety incidents: {} utility strikes, {} LMI overloads, {} collisions. Fines {}.",
            world.utility_strikes,
            world.lmi_overloads,
            world.collisions,
            fmt_money(fines, UnitSystem::Imperial)
        ));
    }
    if schedule_delta > 0 {
        summary_lines.push(format!(
            "Schedule bonus: +{}.",
            fmt_money(schedule_delta, UnitSystem::Imperial)
        ));
    } else if schedule_delta < 0 {
        summary_lines.push(format!(
            "Schedule penalty: {}.",
            fmt_money(schedule_delta, UnitSystem::Imperial)
        ));
    }
    summary_lines.push(format!(
        "Final payout: {}.",
        fmt_money(final_payout, UnitSystem::Imperial)
    ));

    InspectionReport {
        grade,
        elevation_score,
        compaction_score,
        concrete_score,
        crane_score,
        safety_score,
        overall_score,
        schedule_delta,
        fines,
        base_payout,
        final_payout,
        reputation_delta,
        summary_lines,
    }
}
