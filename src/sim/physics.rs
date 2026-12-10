//! Machine kinematics, earthwork, utilities, compaction, concrete, and crane physics.

use hearken::Vec3;

use crate::sim::machines::{self, AttachmentKind, MachineKind, MachineState};
use crate::sim::site::{SiteWorld, SoilType, UtilityKind, WorkPhaseKind};

/// Normalized operator control inputs for one simulation tick.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct ControlInput {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub work_primary: f32,
    pub work_secondary: f32,
    pub work_tertiary_pulse: bool,
    pub slew: f32,
    pub aux_pulse: bool,
    pub haul_gate_pulse: bool,
}

/// Live telemetry values surfaced to audio gauges and status readouts.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct GaugeReadings {
    pub grade_error_m: f32,
    pub grade_locked: bool,
    pub utility_proximity: f32,
    pub utility_kind: Option<UtilityKind>,
    pub compaction_pct: f32,
    pub lmi_ratio: f32,
    pub sway_deg: f32,
    pub slump_remaining_s: f32,
    pub fuel_pct: f32,
    pub mud_slip: bool,
}

/// Discrete simulation events emitted by [`step_machine`].
#[derive(Clone, Debug, PartialEq)]
pub enum SimEvent {
    PhaseMilestone { phase_idx: usize, pct: u8 },
    PhaseComplete { phase_idx: usize, label: String },
    UtilityWarning { kind: UtilityKind, distance_m: f32 },
    UtilityStrike { kind: UtilityKind },
    GradeLocked { error_m: f32 },
    CompactionReached { density_pct: f32 },
    OverspeedCompactor,
    LmiWarning { pct: u8 },
    LmiTrip,
    LoadRigged { label: String },
    LoadPlaced { label: String },
    ConcreteHardening { seconds_left: u32 },
    ConcreteSpoiled,
    HaulTripComplete { done: u32, total: u32 },
    LowFuel { fuel_pct: f32 },
    Breakdown,
    BoundaryHit,
}

/// Advances one machine and updates `world` across `dt` seconds.
pub fn step_machine(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
) -> (GaugeReadings, Vec<SimEvent>) {
    if !dt.is_finite() || dt <= 0.0 {
        let g = sample_gauges(world, machine, false);
        return (g, Vec::new());
    }

    let mut events = Vec::new();
    let max_step = 0.05_f32;
    let steps = (dt / max_step).ceil().max(1.0) as usize;
    let sub_dt = dt / steps as f32;
    let mut last_gauges = GaugeReadings::default();

    for step_idx in 0..steps {
        let mut sub_input = *input;
        if step_idx > 0 {
            sub_input.work_tertiary_pulse = false;
            sub_input.aux_pulse = false;
            sub_input.haul_gate_pulse = false;
        }
        let (g, mut sub_events) = step_machine_substep(world, machine, &sub_input, sub_dt);
        last_gauges = g;
        events.append(&mut sub_events);
    }

    (last_gauges, events)
}

fn step_machine_substep(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
) -> (GaugeReadings, Vec<SimEvent>) {
    let mut events = Vec::new();
    world.elapsed_s += dt as f64;

    let spec = machines::spec(machine.kind);
    let prev_phase_idx = world.active_phase_idx;
    let (prev_phase_progress, prev_phase_completed) = world
        .phases
        .get(prev_phase_idx)
        .map_or((0.0, false), |p| (p.progress, p.completed));

    // Refueling when stopped near the site fuel tank.
    let dist_refuel =
        (world.refuel_pos.x - machine.pos.x).hypot(world.refuel_pos.y - machine.pos.y);
    if dist_refuel <= 5.0 && machine.speed_mps.abs() < 0.8 && machine.fuel_pct < 100.0 {
        machine.fuel_pct = (machine.fuel_pct + 15.0 * dt).min(100.0);
    }

    let prev_fuel = machine.fuel_pct;
    let prev_cond = machine.condition_pct;
    let broken = machine.condition_pct <= 5.0;
    let out_of_fuel = machine.fuel_pct <= 0.0;
    let has_power = !broken && !out_of_fuel;

    // Auxiliary toggle handling (diff lock, outriggers, vibrator, compactor mode).
    if input.aux_pulse && has_power {
        match machine.kind {
            MachineKind::DumpTruck | MachineKind::SkidSteer | MachineKind::Dozer => {
                machine.diff_lock = !machine.diff_lock;
            }
            MachineKind::ConcreteMixer => {
                machine.vibrator_on = !machine.vibrator_on;
            }
            MachineKind::Compactor => {
                machine.axis_secondary = if machine.axis_secondary < 0.25 {
                    0.5
                } else if machine.axis_secondary < 0.75 {
                    1.0
                } else {
                    0.0
                };
            }
            MachineKind::Crane => {
                if machine.speed_mps.abs() < 0.3 {
                    machine.outriggers_deployed = !machine.outriggers_deployed;
                }
            }
            MachineKind::Excavator => {
                machine.diff_lock = !machine.diff_lock;
            }
        }
    }

    // Engine RPM, fuel burn, and normal operational wear.
    let throttle_cmd = input.throttle.clamp(0.0, 1.0);
    let brake_cmd = input.brake.clamp(0.0, 1.0);
    let active_work = throttle_cmd
        .max(brake_cmd * 0.6)
        .max(input.work_primary.abs())
        .max(input.work_secondary.abs())
        .max(input.slew.abs() * 0.7)
        .max(if machine.vibrator_on { 0.4 } else { 0.0 });

    if has_power {
        machine.throttle = throttle_cmd;
        let target_rpm = 750.0 + 1450.0 * active_work.max(machine.hydraulic_load * 0.6);
        machine.rpm += (target_rpm - machine.rpm) * (dt * 6.0).min(1.0);

        let gal_burned = (spec.burn_rate_gph / 3600.0) * (0.25 + 0.75 * active_work) * dt;
        let pct_burned = (gal_burned / spec.fuel_capacity_gal.max(1.0)) * 100.0;
        machine.fuel_pct = (machine.fuel_pct - pct_burned).max(0.0);

        if prev_fuel > 15.0 && machine.fuel_pct <= 15.0 {
            events.push(SimEvent::LowFuel {
                fuel_pct: machine.fuel_pct,
            });
        }

        let wear = 0.002 * active_work * dt;
        machine.condition_pct = (machine.condition_pct - wear).max(0.0);
    } else {
        machine.throttle = 0.0;
        machine.rpm = (machine.rpm - 1200.0 * dt).max(0.0);
        if broken
            && ((prev_cond > 5.0 && machine.condition_pct <= 5.0)
                || (throttle_cmd > 0.1 && machine.speed_mps.abs() < 0.1))
        {
            events.push(SimEvent::Breakdown);
        }
    }

    // Ground traction and mud slip calculation.
    let current_soil = world
        .cell_at(machine.pos.x, machine.pos.y)
        .map_or(SoilType::Gravel, |c| c.soil);
    let is_tracked = matches!(machine.kind, MachineKind::Excavator | MachineKind::Dozer);
    let mut traction = current_soil.traction();
    if current_soil == SoilType::Mud {
        traction = if is_tracked { 0.75 } else { 0.34 };
        if machine.diff_lock {
            traction += 0.34;
        }
        if machine.has_attachment(AttachmentKind::MudTires) {
            traction += 0.28;
        }
        traction = traction.clamp(0.25, 0.96);
    }

    let mud_slip = current_soil == SoilType::Mud
        && traction < 0.65
        && (throttle_cmd > 0.05 || brake_cmd > 0.05 || machine.speed_mps.abs() > 0.15);

    // Drive and steering kinematics.
    let drive_locked = matches!(machine.kind, MachineKind::Crane) && machine.outriggers_deployed;
    let load_ratio = (machine.payload / machine.effective_max_payload().max(1.0)).clamp(0.0, 1.0);
    let inertia_scale = if matches!(machine.kind, MachineKind::DumpTruck) {
        1.0 / (1.0 + 0.60 * load_ratio)
    } else {
        1.0 / (1.0 + 0.25 * load_ratio)
    };

    if !has_power || drive_locked {
        let decel = if drive_locked { 12.0 } else { 5.0 };
        machine.speed_mps = move_toward(machine.speed_mps, 0.0, decel * dt);
    } else if throttle_cmd > 0.01 {
        let max_v = spec.max_speed_mps * traction;
        let target_v = throttle_cmd * max_v;
        let accel = (spec.max_speed_mps * 0.9 + 2.0) * traction * inertia_scale;
        machine.speed_mps = move_toward(machine.speed_mps, target_v, accel * dt);
        if machine.kind == MachineKind::DumpTruck {
            let ratio = (machine.speed_mps / spec.max_speed_mps.max(1.0)).clamp(0.0, 1.0);
            machine.gear = if ratio < 0.25 {
                1
            } else if ratio < 0.50 {
                2
            } else if ratio < 0.75 {
                3
            } else {
                4
            };
        } else {
            machine.gear = machine.gear.max(1);
        }
    } else if brake_cmd > 0.01 {
        if machine.speed_mps > 0.4 {
            let brake_decel = (spec.max_speed_mps * 1.4 + 3.0) * inertia_scale * brake_cmd;
            machine.speed_mps = (machine.speed_mps - brake_decel * dt).max(0.0);
        } else {
            let max_rev = -spec.max_speed_mps * 0.55 * traction * brake_cmd;
            let accel = (spec.max_speed_mps * 0.8 + 1.5) * traction * inertia_scale;
            machine.speed_mps = move_toward(machine.speed_mps, max_rev, accel * dt);
            machine.gear = -1;
        }
    } else {
        let drag = if current_soil == SoilType::Mud {
            4.0
        } else {
            2.2
        };
        machine.speed_mps = move_toward(machine.speed_mps, 0.0, drag * dt);
    }

    let steer_cmd = input.steer.clamp(-1.0, 1.0);
    if has_power && !drive_locked && steer_cmd.abs() > 0.01 {
        let turn_rate_deg = match machine.kind {
            MachineKind::SkidSteer => 115.0 * steer_cmd,
            MachineKind::Excavator | MachineKind::Dozer => 70.0 * steer_cmd,
            _ => {
                if machine.speed_mps.abs() > 0.05 {
                    48.0 * steer_cmd * (machine.speed_mps / 2.5).clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            }
        };
        machine.heading_deg = (machine.heading_deg + turn_rate_deg * dt).rem_euclid(360.0);
    }

    // Position integration and site boundary clamping.
    let head_rad = machine.heading_deg.to_radians();
    let fwd_x = head_rad.sin();
    let fwd_y = head_rad.cos();
    let dx = fwd_x * machine.speed_mps * dt;
    let dy = fwd_y * machine.speed_mps * dt;
    let moved = dx.hypot(dy);
    machine.odometer_m += moved;

    let width = world.cols as f32 * world.cell_size_m;
    let height = world.rows as f32 * world.cell_size_m;
    if width > 0.0 && height > 0.0 {
        let margin = 0.5_f32.min(width * 0.25).min(height * 0.25);
        let max_x = (width - margin).max(margin);
        let max_y = (height - margin).max(margin);
        let next_x = machine.pos.x + dx;
        let next_y = machine.pos.y + dy;
        let clamped_x = next_x.clamp(margin, max_x);
        let clamped_y = next_y.clamp(margin, max_y);
        if ((clamped_x - next_x).abs() > 1e-4 || (clamped_y - next_y).abs() > 1e-4) && moved > 1e-4
        {
            machine.speed_mps = 0.0;
            events.push(SimEvent::BoundaryHit);
        }
        machine.pos.x = clamped_x;
        machine.pos.y = clamped_y;
    } else {
        machine.pos.x += dx;
        machine.pos.y += dy;
    }

    if let Some(cell) = world.cell_at(machine.pos.x, machine.pos.y) {
        machine.pos.z = cell.elevation_m;
    }

    // Machine-specific implements and work logic.
    if has_power {
        match machine.kind {
            MachineKind::SkidSteer => step_skid_steer(world, machine, input, dt),
            MachineKind::Excavator => {
                step_excavator(world, machine, input, dt, &mut events);
            }
            MachineKind::Dozer => {
                step_dozer(world, machine, input, dt, &mut events);
            }
            MachineKind::DumpTruck => {
                step_dump_truck(world, machine, input, dt, &mut events);
            }
            MachineKind::ConcreteMixer => {
                step_concrete_mixer(world, machine, input, dt, &mut events);
            }
            MachineKind::Compactor => {
                step_compactor(world, machine, input, dt, &mut events);
            }
            MachineKind::Crane => {
                step_crane(world, machine, input, dt, &mut events);
            }
        }
    } else if machine.kind == MachineKind::Crane {
        // Pendulum still swings in wind even if engine stops.
        step_crane_pendulum(world, machine, 0.0, dt);
    }

    // Check phase progress milestones and completion.
    world.recompute_phase_progress();
    if let Some(phase) = world.phases.get(prev_phase_idx) {
        for pct in [25u8, 50, 75] {
            let threshold = pct as f32 / 100.0;
            if prev_phase_progress < threshold && phase.progress >= threshold && !phase.completed {
                events.push(SimEvent::PhaseMilestone {
                    phase_idx: prev_phase_idx,
                    pct,
                });
            }
        }
        if !prev_phase_completed && phase.completed {
            events.push(SimEvent::PhaseComplete {
                phase_idx: prev_phase_idx,
                label: phase.label.clone(),
            });
        }
    }

    if prev_cond > 5.0 && machine.condition_pct <= 5.0 {
        events.push(SimEvent::Breakdown);
    }

    let gauges = sample_gauges(world, machine, mud_slip);
    (gauges, events)
}

fn step_skid_steer(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
) {
    machine.axis_primary =
        (machine.axis_primary + input.work_primary.clamp(-1.0, 1.0) * 0.8 * dt).clamp(0.0, 1.0);
    machine.axis_secondary = (machine.axis_secondary
        + input.work_secondary.clamp(-1.0, 1.0) * 1.4 * dt)
        .clamp(-1.0, 1.0);

    let max_cap = machine.effective_max_payload();
    let rad = machine.heading_deg.to_radians();
    let ahead_pos = Vec3::new(
        machine.pos.x + rad.sin() * 1.5,
        machine.pos.y + rad.cos() * 1.5,
        machine.pos.z,
    );

    let near_dump =
        (world.dump_pos.x - machine.pos.x).hypot(world.dump_pos.y - machine.pos.y) <= 6.0;
    if (input.work_tertiary_pulse || machine.axis_secondary <= -0.5) && near_dump {
        machine.payload = 0.0;
    }

    let scooping = machine.axis_primary <= 0.55
        && (machine.speed_mps.abs() > 0.05
            || input.work_primary < -0.05
            || input.work_tertiary_pulse);
    if scooping {
        let rate = if machine.has_attachment(AttachmentKind::DebrisGrapple) {
            3.0
        } else if machine.has_attachment(AttachmentKind::GeneralBucket) {
            2.4
        } else {
            1.8
        };
        let pos_coords = world.cell_coords(machine.pos.x, machine.pos.y);
        let ahead_coords = world.cell_coords(ahead_pos.x, ahead_pos.y);
        let targets = [
            Some(machine.pos),
            if ahead_coords.is_some() && ahead_coords != pos_coords {
                Some(ahead_pos)
            } else {
                None
            },
        ];
        for p in targets.into_iter().flatten() {
            if let Some(cell) = world.cell_at_mut(p.x, p.y) {
                if cell.debris_tons > 0.0 {
                    let room = (max_cap - machine.payload).max(0.0);
                    let take = if room > 0.01 {
                        (rate * dt).min(cell.debris_tons).min(room)
                    } else {
                        // Bucket full: pushing clears residual debris slowly aside.
                        (0.8 * dt).min(cell.debris_tons)
                    };
                    cell.debris_tons = (cell.debris_tons - take).max(0.0);
                    machine.payload = (machine.payload + take).min(max_cap);
                    machine.hydraulic_load = 0.7;
                } else if cell.soil == SoilType::Gravel
                    && machine.axis_primary <= 0.25
                    && machine.speed_mps > 0.2
                {
                    let diff = cell.elevation_m - cell.target_elevation_m;
                    if diff.abs() > 0.01 {
                        let step = diff.signum() * (0.15 * dt).min(diff.abs());
                        cell.elevation_m -= step;
                    }
                }
            }
        }
    } else {
        machine.hydraulic_load = (machine.hydraulic_load - 1.5 * dt).max(0.0);
    }

    if machine.axis_secondary <= -0.7 && !near_dump && machine.payload > 0.0 {
        if let Some(cell) = world.cell_at_mut(ahead_pos.x, ahead_pos.y) {
            let dump_amt = (1.5 * dt).min(machine.payload);
            cell.elevation_m += dump_amt * 0.05;
            machine.payload = (machine.payload - dump_amt).max(0.0);
        }
    }
}

fn excavator_tip_pos(machine: &MachineState) -> Vec3 {
    let reach_m = 2.5 + machine.axis_secondary.clamp(0.0, 1.0) * 5.5;
    let total_rad = (machine.heading_deg + machine.cab_slew_deg).to_radians();
    Vec3::new(
        machine.pos.x + total_rad.sin() * reach_m,
        machine.pos.y + total_rad.cos() * reach_m,
        machine.pos.z,
    )
}

fn step_excavator(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
    events: &mut Vec<SimEvent>,
) {
    machine.cab_slew_deg =
        (machine.cab_slew_deg + input.slew.clamp(-1.0, 1.0) * 90.0 * dt).rem_euclid(360.0);
    machine.axis_primary =
        (machine.axis_primary + input.work_primary.clamp(-1.0, 1.0) * 0.9 * dt).clamp(-1.0, 1.0);
    machine.axis_secondary =
        (machine.axis_secondary + input.work_secondary.clamp(-1.0, 1.0) * 0.8 * dt).clamp(0.0, 1.0);

    let tip = excavator_tip_pos(machine);

    // 811 utility proximity check from both cab and bucket tip.
    let tip_util = world
        .nearest_utility(tip)
        .map(|(u, d)| (u.kind, u.struck, d));
    let cab_util = world
        .nearest_utility(machine.pos)
        .map(|(u, d)| (u.kind, u.struck, d));
    let nearest = match (tip_util, cab_util) {
        (Some(a), Some(b)) => {
            if a.2 <= b.2 {
                Some(a)
            } else {
                Some(b)
            }
        }
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    if let Some((kind, struck, dist)) = nearest {
        if dist <= 4.0 && !struck {
            events.push(SimEvent::UtilityWarning {
                kind,
                distance_m: dist,
            });
        }
    }

    let digging =
        machine.axis_primary < -0.05 && (input.work_primary < -0.05 || input.work_tertiary_pulse);
    if digging {
        let mut cell_elev_after = tip.z;
        if let Some(cell) = world.cell_at_mut(tip.x, tip.y) {
            let mut rate = if machine.has_attachment(AttachmentKind::RockBucket) {
                1.4
            } else if matches!(cell.soil, SoilType::Bedrock | SoilType::Concrete) {
                machine.condition_pct = (machine.condition_pct - 0.8 * dt).max(0.0);
                0.35
            } else {
                1.0 / cell.soil.dig_hardness().max(0.5)
            };
            if machine.has_attachment(AttachmentKind::TrenchBucket) {
                rate *= 1.25;
            }
            let pulse_bonus = if input.work_tertiary_pulse { 0.25 } else { 0.0 };
            let cut = 0.65 * rate * dt + pulse_bonus * rate;
            let floor_elev = cell.target_elevation_m - 1.5;
            let actual_cut = cut.min((cell.elevation_m - floor_elev).max(0.0));
            cell.elevation_m -= actual_cut;
            cell_elev_after = cell.elevation_m;
            machine.payload = (machine.payload + actual_cut * 2.0).min(machine.max_payload);
            machine.hydraulic_load = 0.85;
            machine.axis_tertiary = 1.0;
        }

        // Check buried utility strikes at bucket tip depth.
        let bucket_depth = (-machine.axis_primary).max(0.0) * 3.0;
        for util in &mut world.utilities {
            if util.struck {
                continue;
            }
            let dist_xy = (util.pos.x - tip.x).hypot(util.pos.y - tip.y);
            let cut_below_surface = (util.pos.z - cell_elev_after).max(0.0);
            if dist_xy <= util.radius_m && bucket_depth.max(cut_below_surface) >= util.depth_m {
                util.struck = true;
                world.utility_strikes += 1;
                machine.condition_pct = (machine.condition_pct - 15.0).max(0.0);
                events.push(SimEvent::UtilityStrike { kind: util.kind });
            }
        }
    } else {
        machine.hydraulic_load = (machine.hydraulic_load - 1.5 * dt).max(0.0);
        if input.work_tertiary_pulse && machine.axis_primary >= 0.0 {
            if let Some(cell) = world.cell_at_mut(tip.x, tip.y) {
                if cell.elevation_m < cell.target_elevation_m {
                    let fill =
                        (cell.target_elevation_m - cell.elevation_m).min(machine.payload * 0.2);
                    cell.elevation_m += fill;
                }
            }
            machine.payload = 0.0;
            machine.axis_tertiary = 0.0;
        }
    }
}

fn dozer_blade_pos(machine: &MachineState) -> Vec3 {
    let rad = machine.heading_deg.to_radians();
    Vec3::new(
        machine.pos.x + rad.sin() * 1.4,
        machine.pos.y + rad.cos() * 1.4,
        machine.pos.z,
    )
}

fn step_dozer(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
    events: &mut Vec<SimEvent>,
) {
    machine.axis_primary =
        (machine.axis_primary + input.work_primary.clamp(-1.0, 1.0) * 0.35 * dt).clamp(-0.5, 0.5);
    machine.axis_secondary = (machine.axis_secondary
        + input.work_secondary.clamp(-1.0, 1.0) * 1.0 * dt)
        .clamp(-1.0, 1.0);

    let has_gps = machine.has_attachment(AttachmentKind::GpsLaserMast);
    if has_gps && input.work_primary.abs() < 0.05 && machine.axis_primary.abs() <= 0.08 {
        machine.axis_primary *= (1.0 - 3.0 * dt).max(0.0);
    }

    let lock_tol = if has_gps { 0.06 } else { 0.03 };
    let blade_pos = dozer_blade_pos(machine);
    let active_pos = if world.in_bounds(blade_pos) {
        blade_pos
    } else {
        machine.pos
    };

    let grading = machine.speed_mps.abs() > 0.05 || input.work_primary.abs() > 0.05;
    if grading && machine.axis_primary <= 0.15 {
        let mut rate = if machine.has_attachment(AttachmentKind::SixWayBlade) {
            1.6
        } else {
            1.2
        };
        if machine.has_attachment(AttachmentKind::RipperShanks) {
            rate *= 1.25;
        }
        let max_cap = machine.effective_max_payload();

        let pos_coords = world.cell_coords(machine.pos.x, machine.pos.y);
        let active_coords = world.cell_coords(active_pos.x, active_pos.y);
        let targets = [
            Some(machine.pos),
            if active_coords.is_some() && active_coords != pos_coords {
                Some(active_pos)
            } else {
                None
            },
        ];

        for pos in targets.into_iter().flatten() {
            if let Some(cell) = world.cell_at_mut(pos.x, pos.y) {
                let prev_err = cell.elevation_m - cell.target_elevation_m;
                let blade_target_z = cell.target_elevation_m + machine.axis_primary;
                if cell.elevation_m > blade_target_z {
                    let cut = (cell.elevation_m - blade_target_z).min(rate * dt);
                    cell.elevation_m -= cut;
                    machine.payload = (machine.payload + cut * 2.0).min(max_cap);
                    machine.hydraulic_load = 0.75;
                } else if cell.elevation_m < blade_target_z && machine.payload > 0.0 {
                    let fill = (blade_target_z - cell.elevation_m)
                        .min(machine.payload * 0.5)
                        .min(rate * dt);
                    cell.elevation_m += fill;
                    machine.payload = (machine.payload - fill * 2.0).max(0.0);
                    machine.hydraulic_load = 0.65;
                }
                let new_err = cell.elevation_m - cell.target_elevation_m;
                if prev_err.abs() > lock_tol && new_err.abs() <= lock_tol {
                    events.push(SimEvent::GradeLocked { error_m: new_err });
                }
            }
        }
    } else {
        machine.hydraulic_load = (machine.hydraulic_load - 1.5 * dt).max(0.0);
    }
}

fn complete_haul_trip(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    events: &mut Vec<SimEvent>,
) {
    machine.haul_trips_done += 1;
    if let Some(phase) = world.phases.get_mut(world.active_phase_idx) {
        if phase.kind == WorkPhaseKind::HaulMaterial {
            phase.done_trips += 1;
            events.push(SimEvent::HaulTripComplete {
                done: phase.done_trips,
                total: phase.target_trips,
            });
            return;
        }
    }
    if let Some(phase) = world
        .phases
        .iter_mut()
        .find(|p| p.kind == WorkPhaseKind::HaulMaterial && !p.completed)
    {
        phase.done_trips += 1;
        events.push(SimEvent::HaulTripComplete {
            done: phase.done_trips,
            total: phase.target_trips,
        });
        return;
    }
    events.push(SimEvent::HaulTripComplete {
        done: machine.haul_trips_done,
        total: machine.haul_trips_done,
    });
}

fn step_dump_truck(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
    events: &mut Vec<SimEvent>,
) {
    machine.axis_primary =
        (machine.axis_primary + input.work_primary.clamp(-1.0, 1.0) * 0.9 * dt).clamp(0.0, 1.0);
    let max_cap = machine.effective_max_payload();

    let dist_stock =
        (world.stockpile_pos.x - machine.pos.x).hypot(world.stockpile_pos.y - machine.pos.y);
    let dist_dump = (world.dump_pos.x - machine.pos.x).hypot(world.dump_pos.y - machine.pos.y);
    let dist_gate =
        (world.haul_gate_pos.x - machine.pos.x).hypot(world.haul_gate_pos.y - machine.pos.y);

    if dist_stock <= 7.0 && machine.axis_primary < 0.3 && machine.speed_mps.abs() < 1.5 {
        let add = if input.work_tertiary_pulse {
            max_cap
        } else {
            8.0 * dt
        };
        machine.payload = (machine.payload + add).min(max_cap);
    }

    if dist_dump <= 7.0 && machine.payload > 0.0 {
        if input.work_tertiary_pulse {
            machine.axis_primary = 1.0;
            machine.payload = 0.0;
            complete_haul_trip(world, machine, events);
        } else if machine.axis_primary >= 0.65 {
            let prev = machine.payload;
            machine.payload = (machine.payload - 12.0 * dt).max(0.0);
            machine.hydraulic_load = 0.8;
            if prev > 0.0 && machine.payload <= 0.01 {
                machine.payload = 0.0;
                complete_haul_trip(world, machine, events);
            }
        }
    } else if dist_gate <= 8.0
        && machine.payload > 0.5
        && (input.haul_gate_pulse || input.work_tertiary_pulse || machine.speed_mps.abs() < 0.6)
    {
        machine.payload = 0.0;
        complete_haul_trip(world, machine, events);
    } else {
        machine.hydraulic_load = (machine.hydraulic_load - 1.5 * dt).max(0.0);
    }
}

fn mixer_chute_pos(machine: &MachineState) -> Vec3 {
    let reach = if machine.has_attachment(AttachmentKind::ExtendedBoomPump) {
        2.0 + machine.axis_primary.clamp(0.0, 1.0) * 8.0
    } else {
        2.0 + machine.axis_primary.clamp(0.0, 1.0) * 3.0
    };
    let rad = (machine.heading_deg + machine.cab_slew_deg).to_radians();
    Vec3::new(
        machine.pos.x + rad.sin() * reach,
        machine.pos.y + rad.cos() * reach,
        machine.pos.z,
    )
}

fn step_concrete_mixer(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
    events: &mut Vec<SimEvent>,
) {
    machine.cab_slew_deg =
        (machine.cab_slew_deg + input.slew.clamp(-1.0, 1.0) * 90.0 * dt).rem_euclid(360.0);
    machine.axis_primary =
        (machine.axis_primary + input.work_primary.clamp(-1.0, 1.0) * 0.8 * dt).clamp(0.0, 1.0);
    machine.axis_secondary =
        (machine.axis_secondary + input.work_secondary.clamp(-1.0, 1.0) * 0.8 * dt).clamp(0.0, 1.0);

    if input.work_tertiary_pulse {
        machine.axis_tertiary = if machine.axis_tertiary > 0.5 {
            0.0
        } else {
            1.0
        };
    }

    // Re-batch at haul gate if empty.
    let dist_gate =
        (world.haul_gate_pos.x - machine.pos.x).hypot(world.haul_gate_pos.y - machine.pos.y);
    if dist_gate <= 7.0 && machine.speed_mps.abs() < 0.8 && machine.payload <= 0.1 {
        machine.payload = machine.max_payload;
        machine.slump_spoiled = false;
        machine.slump_timer_s = 45.0;
    }

    // Slump timer tracking.
    if machine.payload > 0.0 && !machine.slump_spoiled {
        let has_sensor = machine.has_attachment(AttachmentKind::AutoSlumpSensor);
        let min_drum = if has_sensor { 0.12 } else { 0.20 };
        if machine.axis_secondary >= min_drum {
            machine.slump_timer_s = 45.0;
        } else {
            let prev = machine.slump_timer_s;
            let rate = if has_sensor { 0.7 } else { 1.0 };
            machine.slump_timer_s = (machine.slump_timer_s - dt * rate).max(0.0);
            for thr in [30.0_f32, 15.0, 5.0] {
                if prev > thr && machine.slump_timer_s <= thr && machine.slump_timer_s > 0.0 {
                    events.push(SimEvent::ConcreteHardening {
                        seconds_left: machine.slump_timer_s.ceil() as u32,
                    });
                }
            }
            if machine.slump_timer_s <= 0.0 {
                machine.slump_spoiled = true;
                machine.payload = 0.0;
                machine.axis_tertiary = 0.0;
                events.push(SimEvent::ConcreteSpoiled);
            }
        }
    }

    let chute = mixer_chute_pos(machine);
    let pour_target = select_concrete_cell_pos(world, chute, machine.pos, true);
    if machine.axis_tertiary > 0.5 && machine.payload > 0.0 && !machine.slump_spoiled {
        if let Some(pos) = pour_target {
            if let Some(cell) = world.cell_at_mut(pos.x, pos.y) {
                cell.concrete_poured_pct = (cell.concrete_poured_pct + 35.0 * dt).min(100.0);
                if cell.concrete_poured_pct >= 50.0 {
                    cell.soil = SoilType::Concrete;
                }
                machine.payload = (machine.payload - 0.35 * dt).max(0.0);
                machine.hydraulic_load = 0.6;
            }
        }
    }

    if machine.vibrator_on {
        let vib_target = select_concrete_cell_pos(world, chute, machine.pos, false);
        if let Some(pos) = vib_target {
            let vib_rate = if machine.has_attachment(AttachmentKind::HighFreqVibrator) {
                55.0
            } else {
                32.0
            };
            if let Some(cell) = world.cell_at_mut(pos.x, pos.y) {
                if cell.concrete_poured_pct > 0.0 {
                    cell.concrete_vibrated_pct =
                        (cell.concrete_vibrated_pct + vib_rate * dt).min(cell.concrete_poured_pct);
                }
            }
        }
    }
}

fn select_concrete_cell_pos(
    world: &SiteWorld,
    chute: Vec3,
    machine_pos: Vec3,
    for_pour: bool,
) -> Option<Vec3> {
    let needs_work = |pos: Vec3| -> bool {
        if let Some(c) = world.cell_at(pos.x, pos.y) {
            if for_pour {
                c.concrete_poured_pct < 100.0
            } else {
                c.concrete_poured_pct > 0.0 && c.concrete_vibrated_pct < c.concrete_poured_pct
            }
        } else {
            false
        }
    };

    let chute_is_zone = world.cell_at(chute.x, chute.y).is_some_and(|c| c.work_zone);
    let cab_is_zone = world
        .cell_at(machine_pos.x, machine_pos.y)
        .is_some_and(|c| c.work_zone);

    if chute_is_zone && needs_work(chute) {
        Some(chute)
    } else if cab_is_zone && needs_work(machine_pos) {
        Some(machine_pos)
    } else if needs_work(chute) {
        Some(chute)
    } else if needs_work(machine_pos) {
        Some(machine_pos)
    } else {
        None
    }
}

fn step_compactor(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
    events: &mut Vec<SimEvent>,
) {
    if input.work_secondary > 0.5 {
        machine.axis_secondary = 1.0;
    } else if input.work_secondary < -0.5 {
        machine.axis_secondary = 0.0;
    }

    let vib_active = machine.axis_secondary >= 0.4;
    let speed = machine.speed_mps.abs();
    if vib_active && speed > 0.15 {
        let vib_mult = if machine.axis_secondary >= 0.9 {
            1.4
        } else {
            1.0
        };
        let has_padfoot = machine.has_attachment(AttachmentKind::PadfootShell);
        let has_dual = machine.has_attachment(AttachmentKind::DualAmplitudeDrum);
        if let Some(cell) = world.cell_at_mut(machine.pos.x, machine.pos.y) {
            let mut att_mult = 1.0;
            if has_padfoot && matches!(cell.soil, SoilType::Clay | SoilType::Topsoil) {
                att_mult *= 1.3;
            }
            if has_dual {
                att_mult *= 1.25;
            }
            let prev = cell.compaction_pct;
            if speed <= 2.8 {
                cell.compaction_pct =
                    (cell.compaction_pct + 22.0 * vib_mult * att_mult * dt).min(100.0);
                machine.hydraulic_load = 0.7;
                if prev < 95.0 && cell.compaction_pct >= 95.0 {
                    events.push(SimEvent::CompactionReached {
                        density_pct: cell.compaction_pct,
                    });
                }
            } else if speed > 3.2 {
                events.push(SimEvent::OverspeedCompactor);
                if cell.compaction_pct < 78.0 {
                    cell.compaction_pct = (cell.compaction_pct + 4.0 * dt).min(78.0);
                }
            } else if cell.compaction_pct < 90.0 {
                cell.compaction_pct = (cell.compaction_pct + 8.0 * dt).min(90.0);
            }
        }
    } else {
        machine.hydraulic_load = (machine.hydraulic_load - 1.5 * dt).max(0.0);
    }
}

fn crane_lmi_ratio(machine: &MachineState) -> f32 {
    if machine.rigged_load_tons <= 0.0 {
        return 0.0;
    }
    let rated_moment_tm = if machine.has_attachment(AttachmentKind::HeavyCounterweight) {
        260.0
    } else {
        180.0
    };
    let stabilizer_mult = if machine.outriggers_deployed {
        1.0
    } else {
        0.25
    };
    let rated_tons = (rated_moment_tm / machine.crane_radius_m().max(4.0)) * stabilizer_mult;
    (machine.rigged_load_tons / rated_tons.max(0.1)).clamp(0.0, 2.5)
}

fn step_crane_pendulum(world: &SiteWorld, machine: &mut MachineState, slew_input: f32, dt: f32) {
    let cable_len = (26.0 - machine.crane_hook_height_m()).clamp(3.0, 25.0);
    let omega_sq = 9.81 / cable_len;
    let anti_sway = machine.has_attachment(AttachmentKind::AntiSwayRigging);
    let damping = if anti_sway { 2.2 } else { 0.30 };
    let gust = world.wind_gust_mps.max(world.weather.base_wind_mps());
    let wind_force = if machine.rigged_load_tons > 0.0 {
        let wave = 1.0 + 0.45 * (world.weather_clock_s * 1.4).sin();
        let active_trim = if anti_sway { 0.45 } else { 1.0 };
        ((gust * 0.007 * wave) / machine.rigged_load_tons.max(2.0).sqrt()) * active_trim
    } else {
        0.0
    };
    let slew_kick = if machine.rigged_load_tons > 0.0 {
        let active_trim = if anti_sway { 0.35 } else { 1.0 };
        -slew_input * 0.06 * active_trim
    } else {
        0.0
    };

    let sub_steps = (dt / 0.02).ceil().max(1.0) as usize;
    let sub_dt = dt / sub_steps as f32;
    for _ in 0..sub_steps {
        let accel =
            -omega_sq * machine.sway_rad - damping * machine.sway_vel + wind_force + slew_kick;
        machine.sway_vel += accel * sub_dt;
        machine.sway_rad = (machine.sway_rad + machine.sway_vel * sub_dt).clamp(-0.75, 0.75);
    }
}

fn step_crane(
    world: &mut SiteWorld,
    machine: &mut MachineState,
    input: &ControlInput,
    dt: f32,
    events: &mut Vec<SimEvent>,
) {
    let prev_lmi = crane_lmi_ratio(machine);

    machine.cab_slew_deg =
        (machine.cab_slew_deg + input.slew.clamp(-1.0, 1.0) * 45.0 * dt).rem_euclid(360.0);

    let overloaded = prev_lmi >= 1.0;
    let wp = if overloaded && input.work_primary > 0.0 {
        0.0
    } else {
        input.work_primary.clamp(-1.0, 1.0)
    };
    let ws = if overloaded && input.work_secondary > 0.0 {
        0.0
    } else {
        input.work_secondary.clamp(-1.0, 1.0)
    };

    machine.axis_primary = (machine.axis_primary + wp * 0.45 * dt).clamp(0.0, 1.0);
    machine.axis_secondary = (machine.axis_secondary + ws * 0.45 * dt).clamp(0.0, 1.0);

    let boom_rad = (machine.heading_deg + machine.cab_slew_deg).to_radians();
    let radius = machine.crane_radius_m();
    let hook_x = machine.pos.x + boom_rad.sin() * radius;
    let hook_y = machine.pos.y + boom_rad.cos() * radius;

    if input.work_tertiary_pulse {
        if let Some(tid) = machine.rigged_target_id {
            if let Some(target) = world.crane_targets.iter_mut().find(|t| t.id == tid) {
                let d_place = (target.place.x - hook_x).hypot(target.place.y - hook_y);
                let sway_deg = machine.sway_rad.abs().to_degrees();
                if d_place <= 3.5 && machine.axis_primary <= 0.45 && sway_deg <= 15.0 {
                    target.rigged = false;
                    target.placed = true;
                    machine.rigged_target_id = None;
                    machine.rigged_load_tons = 0.0;
                    events.push(SimEvent::LoadPlaced {
                        label: target.label.clone(),
                    });
                }
            }
        } else if machine.axis_primary <= 0.45 {
            if let Some(target) = world.crane_targets.iter_mut().find(|t| {
                !t.placed && !t.rigged && (t.pickup.x - hook_x).hypot(t.pickup.y - hook_y) <= 3.5
            }) {
                target.rigged = true;
                machine.rigged_target_id = Some(target.id);
                machine.rigged_load_tons = target.weight_tons;
                events.push(SimEvent::LoadRigged {
                    label: target.label.clone(),
                });
            }
        }
    }

    step_crane_pendulum(world, machine, input.slew.clamp(-1.0, 1.0), dt);

    let new_lmi = crane_lmi_ratio(machine);
    machine.hydraulic_load = (new_lmi * 0.9).clamp(0.0, 1.0);

    if prev_lmi < 1.0 && new_lmi >= 1.0 {
        world.lmi_overloads += 1;
        machine.condition_pct = (machine.condition_pct - 5.0).max(0.0);
        events.push(SimEvent::LmiTrip);
    } else if (0.85..1.0).contains(&new_lmi)
        && (prev_lmi < 0.85 || input.work_secondary > 0.05 || input.work_primary > 0.05)
    {
        events.push(SimEvent::LmiWarning {
            pct: (new_lmi * 100.0).round() as u8,
        });
    }
}

fn sample_gauges(world: &SiteWorld, machine: &MachineState, mud_slip: bool) -> GaugeReadings {
    let grade_pos = match machine.kind {
        MachineKind::Excavator => excavator_tip_pos(machine),
        MachineKind::Dozer => {
            let bp = dozer_blade_pos(machine);
            if world.in_bounds(bp) {
                bp
            } else {
                machine.pos
            }
        }
        _ => machine.pos,
    };

    let grade_error_m = world.elevation_error_at(grade_pos);
    let lock_tol = match machine.kind {
        MachineKind::Dozer if machine.has_attachment(AttachmentKind::GpsLaserMast) => 0.06,
        MachineKind::Dozer => 0.03,
        MachineKind::Excavator => 0.08,
        _ => 0.05,
    };
    let grade_locked = grade_error_m.abs() <= lock_tol;

    let probe = if machine.kind == MachineKind::Excavator {
        excavator_tip_pos(machine)
    } else {
        machine.pos
    };
    let (utility_proximity, utility_kind) = match world.nearest_utility(probe) {
        Some((u, d)) if d <= 8.0 => ((1.0 - d / 8.0).clamp(0.0, 1.0), Some(u.kind)),
        _ => (0.0, None),
    };

    let compaction_pct = world
        .cell_at(machine.pos.x, machine.pos.y)
        .map_or(0.0, |c| c.compaction_pct);

    let lmi_ratio = if machine.kind == MachineKind::Crane {
        crane_lmi_ratio(machine)
    } else {
        0.0
    };

    GaugeReadings {
        grade_error_m,
        grade_locked,
        utility_proximity,
        utility_kind,
        compaction_pct,
        lmi_ratio,
        sway_deg: machine.sway_rad.to_degrees(),
        slump_remaining_s: if machine.kind == MachineKind::ConcreteMixer {
            machine.slump_timer_s
        } else {
            0.0
        },
        fuel_pct: machine.fuel_pct,
        mud_slip,
    }
}

fn move_toward(current: f32, target: f32, max_delta: f32) -> f32 {
    if (target - current).abs() <= max_delta {
        target
    } else if target > current {
        current + max_delta
    } else {
        current - max_delta
    }
}
