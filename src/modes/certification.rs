//! Guided machine certification lessons and timed operator license exams.

use hearken::Vec3;
use serde::{Deserialize, Serialize};

use crate::audio::band::StyleKind;
use crate::audio::soundtrack;
use crate::modes::{GameModeKind, SiteSession};
use crate::sim::{
    spec, BuriedUtility, CraneTarget, InspectionGrade, InspectionReport, MachineKind, MachineState,
    SiteWorld, SoilType, UtilityKind, WeatherKind, WorkPhase, WorkPhaseKind,
};

/// Metadata and instruction sequence for a guided machine lesson.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificationLesson {
    pub machine: MachineKind,
    pub title: &'static str,
    pub summary: &'static str,
    pub steps: Vec<String>,
}

/// Metadata and passing criteria for a timed equipment licensing exam.
#[derive(Clone, Debug, PartialEq)]
pub struct CertificationExam {
    pub machine: MachineKind,
    pub title: &'static str,
    pub summary: &'static str,
    pub time_limit_s: f64,
    pub pass_score: f32,
    pub fee: i64,
}

/// Evaluation outcome produced when a certification exam ends.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CertExamResult {
    pub machine: MachineKind,
    pub passed: bool,
    pub score: f32,
    pub safety_score: f32,
    pub elapsed_s: f64,
    pub time_limit_s: f64,
    pub grade: InspectionGrade,
    pub summary: String,
}

/// Returns all 7 guided certification lessons, one per machine class.
pub fn all_lessons() -> Vec<CertificationLesson> {
    MachineKind::all().iter().copied().map(lesson_for).collect()
}

/// Returns all 7 timed license exams, one per machine class.
pub fn all_exams() -> Vec<CertificationExam> {
    MachineKind::all().iter().copied().map(exam_for).collect()
}

/// Returns the guided certification lesson descriptor for `kind`.
pub fn lesson_for(kind: MachineKind) -> CertificationLesson {
    match kind {
        MachineKind::SkidSteer => CertificationLesson {
            machine: kind,
            title: "Skid Steer Fundamentals",
            summary: "Zero-turn maneuvering, bucket height control, debris clearing, and dumping.",
            steps: vec![
                "Use Left and Right to zero-turn steer in place without moving forward.".to_string(),
                "Hold S to lower the lift arms into scoop height below mid-travel.".to_string(),
                "Drive forward with Up across the debris pile to fill your bucket.".to_string(),
                "Press B to scan for the dump zone bearing, then drive within 6 meters.".to_string(),
                "Press Space or hold Q to tilt and dump the load cleanly at the dump pad.".to_string(),
            ],
        },
        MachineKind::Excavator => CertificationLesson {
            machine: kind,
            title: "Excavator Trenching & 811 Safety",
            summary: "Cab slewing, stick reach, trench cutting, and avoiding buried 811 lines.",
            steps: vec![
                "Use A and D to slew the upper cab toward the marked trench corridor.".to_string(),
                "Press B to scan nearby 811 utility markers and watch the locator pulse rate.".to_string(),
                "Use E and Q to set stick reach over the trench work zone.".to_string(),
                "Hold S to lower the boom and cut soil; pulse Space to take deeper trench bites.".to_string(),
                "Raise the boom with W and press Space to spoil-dump clear of the trench.".to_string(),
            ],
        },
        MachineKind::DumpTruck => CertificationLesson {
            machine: kind,
            title: "Dump Truck Hauling & Mud Traction",
            summary: "Stockpile loading, differential lock engagement in mud, multi-gear haul, and tipping.",
            steps: vec![
                "Position within 7 meters of the stockpile with the bed lowered and press Space to load.".to_string(),
                "Hold Up to accelerate through Gears 1 through 4 along the haul lane.".to_string(),
                "Press F to toggle differential lock when crossing soft mud to prevent wheel slip.".to_string(),
                "Drive to the haul gate or dump pad and press Space or hold W to tip the bed.".to_string(),
            ],
        },
        MachineKind::Dozer => CertificationLesson {
            machine: kind,
            title: "Bulldozer Cut-to-Fill Grading",
            summary: "Blade height trimming, carrying blade spoil into low spots, and grade lock.",
            steps: vec![
                "Adjust blade elevation with W and S while monitoring the grade pitch tone.".to_string(),
                "Drive across high cut cells at target elevation to load dirt onto the blade.".to_string(),
                "Push accumulated dirt across low fill cells until the tone holds steady grade lock.".to_string(),
                "Press R anytime for spoken elevation error and remaining work-zone progress.".to_string(),
            ],
        },
        MachineKind::Compactor => CertificationLesson {
            machine: kind,
            title: "Vibratory Compactor Density Control",
            summary: "Amplitude selection, speed pacing under 6 mph, and reaching 95% Proctor density.",
            steps: vec![
                "Press F to cycle vibratory drum amplitude from Off to Low and High mode.".to_string(),
                "Drive at steady compaction pace under 2.8 m/s (6.3 mph) across the marked lane.".to_string(),
                "Avoid full throttle overspeed above 3.2 m/s, which lowers pass density.".to_string(),
                "Listen for the compaction milestone callout confirming 95% Proctor density.".to_string(),
            ],
        },
        MachineKind::ConcreteMixer => CertificationLesson {
            machine: kind,
            title: "Concrete Mixer Pour & Consolidation",
            summary: "Drum agitation, slump timer management, chute aiming, pour valve, and vibrator.",
            steps: vec![
                "Keep drum speed above idle with E and Q so the 45-second slump timer does not spoil.".to_string(),
                "Aim the chute with A/D slew and W/S reach over the unmarked concrete pad cells.".to_string(),
                "Press Space to open the discharge valve and pour concrete onto the target cells.".to_string(),
                "Press F to run the internal vibrator until consolidation reaches at least 80%.".to_string(),
            ],
        },
        MachineKind::Crane => CertificationLesson {
            machine: kind,
            title: "Mobile Crane Rigging, Sway & LMI",
            summary: "Deploying outriggers, jib slewing, trolley radius, wind sway damping, and LMI limits.",
            steps: vec![
                "Come to a full stop and press F to deploy outriggers before lifting any load.".to_string(),
                "Slew with A/D and adjust trolley radius with E/Q over the steel pickup target.".to_string(),
                "Lower hook height below 45% with S and press Space to rig the load.".to_string(),
                "Watch the LMI gauge pitch; retract trolley with Q if load moment nears warning.".to_string(),
                "Wait for pendulum sway below 15 degrees, lower over the placement target, and press Space.".to_string(),
            ],
        },
    }
}

/// Returns the timed licensing exam descriptor for `kind`.
pub fn exam_for(kind: MachineKind) -> CertificationExam {
    let s = spec(kind);
    match kind {
        MachineKind::SkidSteer => CertificationExam {
            machine: kind,
            title: "Skid Steer Operator License Exam",
            summary: "Clear all debris across the pad and dump clean within 120 seconds.",
            time_limit_s: 120.0,
            pass_score: 75.0,
            fee: s.certification_fee,
        },
        MachineKind::Excavator => CertificationExam {
            machine: kind,
            title: "Excavator Operator License Exam",
            summary: "Excavate the marked trench corridor within 150 seconds with zero 811 strikes.",
            time_limit_s: 150.0,
            pass_score: 78.0,
            fee: s.certification_fee,
        },
        MachineKind::DumpTruck => CertificationExam {
            machine: kind,
            title: "Dump Truck Operator License Exam",
            summary: "Complete 2 muddy haul cycles from stockpile to haul gate within 150 seconds.",
            time_limit_s: 150.0,
            pass_score: 75.0,
            fee: s.certification_fee,
        },
        MachineKind::Dozer => CertificationExam {
            machine: kind,
            title: "Bulldozer Operator License Exam",
            summary: "Cut and fill the test lane to +/- 5 cm target grade within 150 seconds.",
            time_limit_s: 150.0,
            pass_score: 80.0,
            fee: s.certification_fee,
        },
        MachineKind::Compactor => CertificationExam {
            machine: kind,
            title: "Vibratory Compactor License Exam",
            summary: "Compact the test strip to 95% Proctor density within 120 seconds.",
            time_limit_s: 120.0,
            pass_score: 80.0,
            fee: s.certification_fee,
        },
        MachineKind::ConcreteMixer => CertificationExam {
            machine: kind,
            title: "Concrete Mixer Operator License Exam",
            summary: "Pour and vibrate the slab pad without slump spoilage within 140 seconds.",
            time_limit_s: 140.0,
            pass_score: 78.0,
            fee: s.certification_fee,
        },
        MachineKind::Crane => CertificationExam {
            machine: kind,
            title: "Mobile Crane Operator License Exam",
            summary: "Deploy outriggers and place 2 steel targets within 180 seconds with zero LMI trips.",
            time_limit_s: 180.0,
            pass_score: 80.0,
            fee: s.certification_fee,
        },
    }
}

/// Launches a guided, untimed certification lesson [`SiteSession`] for `kind`.
pub fn start_lesson(kind: MachineKind) -> SiteSession {
    let lesson = lesson_for(kind);
    let (site, machine) = build_training_site(kind, false, None);
    SiteSession {
        mode: GameModeKind::CertificationLesson,
        title: lesson.title.to_string(),
        briefing: lesson.summary.to_string(),
        style_kind: StyleKind::SteadyGrade,
        music_key: soundtrack::key_for_tier(kind.tier()),
        site,
        machines: vec![machine],
        active_machine_idx: 0,
        base_payout: 0,
        bonus: 0,
        penalty: 0,
        career_contract_id: None,
        cert_machine: Some(kind),
        cert_lesson_steps: lesson.steps,
        emergency_id: None,
        unlimited_resources: true,
        time_limit_s: None,
    }
}

/// Launches a timed certification exam [`SiteSession`] for `kind`.
pub fn start_exam(kind: MachineKind) -> SiteSession {
    let exam = exam_for(kind);
    let (site, machine) = build_training_site(kind, true, Some(exam.time_limit_s));
    SiteSession {
        mode: GameModeKind::CertificationExam,
        title: exam.title.to_string(),
        briefing: exam.summary.to_string(),
        style_kind: StyleKind::HeavyIron,
        music_key: soundtrack::key_for_tier(kind.tier()),
        site,
        machines: vec![machine],
        active_machine_idx: 0,
        base_payout: 0,
        bonus: 0,
        penalty: 0,
        career_contract_id: None,
        cert_machine: Some(kind),
        cert_lesson_steps: Vec::new(),
        emergency_id: None,
        unlimited_resources: false,
        time_limit_s: Some(exam.time_limit_s),
    }
}

/// Evaluates an exam [`InspectionReport`] and elapsed time against `kind`'s licensing standards.
pub fn evaluate_exam(
    kind: MachineKind,
    report: &InspectionReport,
    elapsed_s: f64,
) -> CertExamResult {
    let exam = exam_for(kind);
    let in_time = elapsed_s <= exam.time_limit_s;
    let safe = report.safety_score >= 90.0;
    let passed = report.grade != InspectionGrade::Failed
        && report.overall_score >= exam.pass_score
        && in_time
        && safe;

    let summary = if passed {
        format!(
            "Passed {} ({:.0}% score, {:.1}s / {:.0}s limit). License issued.",
            exam.title, report.overall_score, elapsed_s, exam.time_limit_s
        )
    } else if !in_time {
        format!(
            "Failed {}: time limit exceeded ({:.1}s / {:.0}s limit).",
            exam.title, elapsed_s, exam.time_limit_s
        )
    } else if !safe {
        format!(
            "Failed {}: safety violations recorded (safety score {:.0}%).",
            exam.title, report.safety_score
        )
    } else {
        format!(
            "Failed {}: overall score {:.0}% below required {:.0}%.",
            exam.title, report.overall_score, exam.pass_score
        )
    };

    CertExamResult {
        machine: kind,
        passed,
        score: report.overall_score,
        safety_score: report.safety_score,
        elapsed_s,
        time_limit_s: exam.time_limit_s,
        grade: report.grade,
        summary,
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

pub(crate) fn build_training_site(
    kind: MachineKind,
    is_exam: bool,
    deadline_s: Option<f64>,
) -> (SiteWorld, MachineState) {
    let (cols, rows, cell_size) = match kind {
        MachineKind::DumpTruck => (14, 7, 4.5),
        MachineKind::Crane => (12, 12, 4.5),
        _ => (9, 9, 4.0),
    };
    let mut world = SiteWorld::new(cols, rows, cell_size);
    world.deadline_s = deadline_s;
    world.weather = WeatherKind::Clear;
    world.wind_mps = WeatherKind::Clear.base_wind_mps();
    world.wind_gust_mps = WeatherKind::Clear.base_wind_mps() * 1.25;

    let spawn = match kind {
        MachineKind::SkidSteer => {
            world.dump_pos = Vec3::new(26.0, 26.0, 0.0);
            let cols_end = if is_exam { 4 } else { 2 };
            for r in 2..=3 {
                for c in 2..=cols_end {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.debris_tons = if is_exam { 1.4 } else { 0.9 };
                    cell.soil = SoilType::Gravel;
                }
            }
            world.phases.push(phase(
                WorkPhaseKind::ClearDebris,
                MachineKind::SkidSteer,
                "Clear marked debris pad",
                0,
            ));
            Vec3::new(10.0, 6.0, 0.0)
        }
        MachineKind::Excavator => {
            let max_c = if is_exam { 4 } else { 3 };
            for c in 2..=max_c {
                let cell = &mut world.cells[3 * world.cols + c];
                cell.work_zone = true;
                cell.elevation_m = 0.0;
                cell.target_elevation_m = -0.8;
                cell.soil = SoilType::Topsoil;
            }
            world.utilities.push(BuriedUtility {
                id: 1,
                pos: world.cell_center(3, 2),
                radius_m: 1.5,
                depth_m: 1.1,
                kind: UtilityKind::Gas,
                struck: false,
            });
            world.phases.push(phase(
                WorkPhaseKind::Excavate,
                MachineKind::Excavator,
                "Excavate trench along line",
                0,
            ));
            Vec3::new(10.0, 8.75, 0.0)
        }
        MachineKind::DumpTruck => {
            let mid_y = (rows as f32 * cell_size) * 0.5;
            world.stockpile_pos = Vec3::new(7.0, mid_y, 0.0);
            world.haul_gate_pos = Vec3::new(54.0, mid_y, 0.0);
            world.dump_pos = Vec3::new(50.0, mid_y - 4.0, 0.0);
            for c in 5..=8 {
                for r in 2..=4 {
                    world.cells[r * world.cols + c].soil = SoilType::Mud;
                }
            }
            world.phases.push(phase(
                WorkPhaseKind::HaulMaterial,
                MachineKind::DumpTruck,
                "Haul aggregate across muddy haul road",
                if is_exam { 2 } else { 1 },
            ));
            Vec3::new(7.0, mid_y, 0.0)
        }
        MachineKind::Dozer => {
            let max_r = if is_exam { 5 } else { 3 };
            for r in 2..=max_r {
                for c in 2..=3 {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.elevation_m = if r == max_r { -0.10 } else { 0.35 };
                    cell.target_elevation_m = 0.0;
                    cell.soil = SoilType::Clay;
                }
            }
            world.phases.push(phase(
                WorkPhaseKind::Grade,
                MachineKind::Dozer,
                "Cut and fill grading lane",
                0,
            ));
            Vec3::new(10.0, 6.0, 0.0)
        }
        MachineKind::Compactor => {
            let max_c = if is_exam { 5 } else { 3 };
            for r in 2..=3 {
                for c in 2..=max_c {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.compaction_pct = 65.0;
                    cell.soil = SoilType::Gravel;
                }
            }
            world.phases.push(phase(
                WorkPhaseKind::Compact,
                MachineKind::Compactor,
                "Compact subbase strip to 95% Proctor",
                0,
            ));
            Vec3::new(10.0, 10.0, 0.0)
        }
        MachineKind::ConcreteMixer => {
            let max_c = if is_exam { 3 } else { 2 };
            for r in 2..=3 {
                for c in 2..=max_c {
                    let cell = &mut world.cells[r * world.cols + c];
                    cell.work_zone = true;
                    cell.concrete_poured_pct = 0.0;
                    cell.concrete_vibrated_pct = 0.0;
                }
            }
            world.phases.push(phase(
                WorkPhaseKind::PourConcrete,
                MachineKind::ConcreteMixer,
                "Pour and vibrate slab pad",
                0,
            ));
            Vec3::new(10.0, 6.0, 0.0)
        }
        MachineKind::Crane => {
            let pad = Vec3::new(27.0, 27.0, 0.0);
            world.weather = if is_exam {
                WeatherKind::HighWind
            } else {
                WeatherKind::Overcast
            };
            world.wind_mps = world.weather.base_wind_mps();
            world.wind_gust_mps = world.weather.base_wind_mps() * 1.25;
            world.crane_targets.push(CraneTarget {
                id: 1,
                label: "Steel Beam Alpha".to_string(),
                pickup: Vec3::new(27.0, 38.0, 0.0),
                place: Vec3::new(38.0, 27.0, 0.0),
                weight_tons: 9.0,
                rigged: false,
                placed: false,
            });
            if is_exam {
                world.crane_targets.push(CraneTarget {
                    id: 2,
                    label: "Steel Beam Bravo".to_string(),
                    pickup: Vec3::new(16.0, 27.0, 0.0),
                    place: Vec3::new(27.0, 16.0, 0.0),
                    weight_tons: 10.5,
                    rigged: false,
                    placed: false,
                });
            }
            world.phases.push(phase(
                WorkPhaseKind::CraneErect,
                MachineKind::Crane,
                "Rig and set steel targets",
                0,
            ));
            pad
        }
    };

    world.recompute_phase_progress();
    let mut machine =
        MachineState::for_kind(1, format!("{}-Train", kind.short_code()), kind, spawn);
    if kind == MachineKind::DumpTruck {
        machine.heading_deg = 90.0;
    }
    (world, machine)
}
