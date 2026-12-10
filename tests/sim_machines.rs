use std::collections::HashSet;

use hearken::Vec3;
use iron_and_grade::sim::inspection::{inspect_site, InspectionGrade};
use iron_and_grade::sim::machines::{spec, AttachmentKind, MachineKind, MachineState};
use iron_and_grade::sim::physics::{step_machine, ControlInput, GaugeReadings, SimEvent};
use iron_and_grade::sim::site::{
    BuriedUtility, CraneTarget, SiteCell, SiteWorld, SoilType, UtilityKind, WeatherKind, WorkPhase,
    WorkPhaseKind,
};
use iron_and_grade::sim::units::{
    fmt_angle, fmt_clock_bearing, fmt_depth, fmt_distance, fmt_fuel, fmt_money, fmt_speed,
    fmt_volume, fmt_weight, fmt_wind,
};
use iron_and_grade::UnitSystem;

fn make_phase(kind: WorkPhaseKind, machine: MachineKind, target_trips: u32) -> WorkPhase {
    WorkPhase {
        kind,
        label: kind.label().to_string(),
        required_machine: machine,
        progress: 0.0,
        completed: false,
        assigned_crew_id: None,
        target_trips,
        done_trips: 0,
    }
}

#[test]
fn units_formatting_and_clock_bearings() {
    assert_eq!(fmt_distance(10.0, UnitSystem::Imperial), "32.8 ft");
    assert_eq!(fmt_distance(10.0, UnitSystem::Metric), "10.0 m");
    assert_eq!(fmt_depth(0.03, UnitSystem::Metric), "3.0 cm");
    assert!(fmt_depth(0.03, UnitSystem::Imperial).ends_with("in"));
    assert!(fmt_volume(10.0, UnitSystem::Imperial).contains("cu yd"));
    assert_eq!(fmt_volume(10.0, UnitSystem::Metric), "10.0 m3");
    assert!(fmt_weight(10.0, UnitSystem::Imperial).contains("short tons"));
    assert_eq!(fmt_weight(10.0, UnitSystem::Metric), "10.0 metric tonnes");
    assert!(fmt_speed(10.0, UnitSystem::Imperial).contains("mph"));
    assert_eq!(fmt_speed(10.0, UnitSystem::Metric), "36.0 km/h");
    assert_eq!(fmt_fuel(10.0, UnitSystem::Imperial), "10.0 gal");
    assert!(fmt_fuel(10.0, UnitSystem::Metric).ends_with("L"));
    assert!(fmt_wind(5.0, UnitSystem::Imperial).contains("mph"));
    assert_eq!(fmt_wind(5.0, UnitSystem::Metric), "18.0 km/h");
    assert_eq!(fmt_money(12_500, UnitSystem::Imperial), "$12,500");
    assert_eq!(fmt_money(-450, UnitSystem::Metric), "-$450");
    assert_eq!(fmt_angle(90.0, UnitSystem::Imperial), "90 deg");

    assert_eq!(fmt_clock_bearing(0.0), "12 o'clock");
    assert_eq!(fmt_clock_bearing(355.0), "12 o'clock");
    assert_eq!(fmt_clock_bearing(30.0), "1 o'clock");
    assert_eq!(fmt_clock_bearing(90.0), "3 o'clock");
    assert_eq!(fmt_clock_bearing(180.0), "6 o'clock");
    assert_eq!(fmt_clock_bearing(270.0), "9 o'clock");
    assert_eq!(fmt_clock_bearing(330.0), "11 o'clock");
}

#[test]
fn machine_catalog_and_attachments_are_complete() {
    assert_eq!(MachineKind::all().len(), 7);
    assert_eq!(AttachmentKind::all().len(), 21);

    let mut seen_attachments = HashSet::new();
    let mut seen_codes = HashSet::new();
    for &kind in MachineKind::all() {
        let s = spec(kind);
        assert_eq!(s.kind, kind);
        assert!((1..=5).contains(&s.tier));
        assert!(seen_codes.insert(kind.short_code()));
        assert!(s.new_price > s.used_price);
        assert!(s.fuel_capacity_gal > 0.0);
        assert!(s.max_speed_mps > 0.0);

        let atts = AttachmentKind::for_machine(kind);
        assert_eq!(atts.len(), 3);
        for &att in atts {
            assert_eq!(att.machine(), kind);
            assert!(att.price() > 0);
            assert!(!att.description().is_empty());
            assert!(seen_attachments.insert(att));
        }
    }
    assert_eq!(seen_attachments.len(), 21);
}

#[test]
fn skid_steer_zero_turn_and_clears_debris_phase() {
    let mut world = SiteWorld::new(6, 6, 4.0);
    world.dump_pos = Vec3::new(20.0, 20.0, 0.0);
    for row in 1..=2 {
        let cell = &mut world.cells[row * world.cols + 1];
        cell.work_zone = true;
        cell.debris_tons = 1.0;
    }
    world.phases.push(make_phase(
        WorkPhaseKind::ClearDebris,
        MachineKind::SkidSteer,
        0,
    ));

    let mut skid = MachineState::for_kind(
        1,
        "Skid-1",
        MachineKind::SkidSteer,
        Vec3::new(6.0, 6.0, 0.0),
    );
    assert!(world.nearest_work_target(skid.pos).is_some());

    // Zero-turn steering while completely stationary.
    let steer_only = ControlInput {
        steer: 1.0,
        ..ControlInput::default()
    };
    let (_, _) = step_machine(&mut world, &mut skid, &steer_only, 0.5);
    assert!(skid.heading_deg > 30.0);
    assert!(skid.speed_mps.abs() < 0.01);

    // Face north (0 deg) and drive over work-zone cells to scoop debris.
    skid.heading_deg = 0.0;
    let drive = ControlInput {
        throttle: 0.8,
        work_primary: -0.3,
        ..ControlInput::default()
    };
    let mut completed = false;
    for _ in 0..30 {
        let (_, events) = step_machine(&mut world, &mut skid, &drive, 0.1);
        if events
            .iter()
            .any(|e| matches!(e, SimEvent::PhaseComplete { .. }))
        {
            completed = true;
            break;
        }
    }
    assert!(skid.payload > 0.0);
    assert!(completed);
    assert!(world.active_phase().unwrap().completed);

    // Move near dump_pos and dump payload.
    skid.pos = world.dump_pos;
    let dump = ControlInput {
        work_tertiary_pulse: true,
        ..ControlInput::default()
    };
    step_machine(&mut world, &mut skid, &dump, 0.1);
    assert!(skid.payload.abs() < 1e-4);
}

#[test]
fn excavator_trench_digging_and_811_utility_warning_and_strike() {
    let mut world = SiteWorld::new(8, 8, 4.0);
    // Trench cell at (3, 3) => center (14.0, 14.0)
    let target_cell = &mut world.cells[3 * world.cols + 3];
    target_cell.work_zone = true;
    target_cell.target_elevation_m = -1.5;

    world.utilities.push(BuriedUtility {
        id: 1,
        pos: Vec3::new(14.0, 14.0, 0.0),
        radius_m: 1.5,
        depth_m: 1.0,
        kind: UtilityKind::Gas,
        struck: false,
    });
    world.phases.push(make_phase(
        WorkPhaseKind::Excavate,
        MachineKind::Excavator,
        0,
    ));

    // Place excavator 5.25m south of (14.0, 14.0), facing north (0 deg), default reach 5.25m.
    let mut exc = MachineState::for_kind(
        2,
        "Exc-1",
        MachineKind::Excavator,
        Vec3::new(14.0, 8.75, 0.0),
    );
    exc.attachments.push(AttachmentKind::TrenchBucket);

    // Slew slightly left and back to verify 360 cab slew, while bucket triggers 811 warning.
    let probe_in = ControlInput {
        slew: 0.0,
        work_primary: -0.4,
        ..ControlInput::default()
    };
    let (gauges, events) = step_machine(&mut world, &mut exc, &probe_in, 0.1);
    assert!(gauges.utility_proximity > 0.5);
    assert_eq!(gauges.utility_kind, Some(UtilityKind::Gas));
    assert!(events.iter().any(|e| matches!(
        e,
        SimEvent::UtilityWarning {
            kind: UtilityKind::Gas,
            ..
        }
    )));
    assert_eq!(world.utility_strikes, 0);

    // Dig deeper past 1.0m utility depth -> triggers UtilityStrike.
    let dig_deep = ControlInput {
        work_primary: -1.0,
        work_tertiary_pulse: true,
        ..ControlInput::default()
    };
    let mut struck = false;
    for _ in 0..20 {
        let (_, ev) = step_machine(&mut world, &mut exc, &dig_deep, 0.1);
        if ev.iter().any(|e| {
            matches!(
                e,
                SimEvent::UtilityStrike {
                    kind: UtilityKind::Gas
                }
            )
        }) {
            struck = true;
            break;
        }
    }
    assert!(struck);
    assert_eq!(world.utility_strikes, 1);
    assert!(world.utilities[0].struck);
    assert!(exc.condition_pct < 90.0);
}

#[test]
fn dozer_grade_lock_and_gps_laser_mast() {
    let mut world = SiteWorld::new(8, 8, 4.0);
    for row in 2..=4 {
        let cell = &mut world.cells[row * world.cols + 2];
        cell.work_zone = true;
        cell.elevation_m = 0.45;
        cell.target_elevation_m = 0.0;
    }
    world
        .phases
        .push(make_phase(WorkPhaseKind::Grade, MachineKind::Dozer, 0));

    let mut dozer =
        MachineState::for_kind(3, "Dozer-1", MachineKind::Dozer, Vec3::new(10.0, 8.5, 0.0));
    let drive = ControlInput {
        throttle: 0.9,
        ..ControlInput::default()
    };

    let mut saw_grade_lock = false;
    let mut last_gauges = GaugeReadings::default();
    for _ in 0..45 {
        let (g, events) = step_machine(&mut world, &mut dozer, &drive, 0.1);
        last_gauges = g;
        if events
            .iter()
            .any(|e| matches!(e, SimEvent::GradeLocked { .. }))
        {
            saw_grade_lock = true;
        }
    }
    assert!(saw_grade_lock);
    assert!(last_gauges.grade_locked);
    assert!(last_gauges.grade_error_m.abs() <= 0.03);
    assert!(world.active_phase().unwrap().completed);

    // GPS Laser Mast widens lock window to +/-0.06m.
    let mut gps_world = SiteWorld::new(4, 4, 4.0);
    gps_world.cells[5] = SiteCell::new(0.05, 0.0, SoilType::Gravel);
    assert!((gps_world.elevation_error_at(Vec3::new(6.0, 6.0, 0.0)) - 0.05).abs() < 1e-4);
    let mut gps_dozer =
        MachineState::for_kind(4, "Dozer-GPS", MachineKind::Dozer, Vec3::new(6.0, 6.0, 0.0));
    let (g_plain, _) = step_machine(
        &mut gps_world,
        &mut gps_dozer,
        &ControlInput::default(),
        0.05,
    );
    assert!(!g_plain.grade_locked);
    gps_dozer.attachments.push(AttachmentKind::GpsLaserMast);
    let (g_gps, _) = step_machine(
        &mut gps_world,
        &mut gps_dozer,
        &ControlInput::default(),
        0.05,
    );
    assert!(g_gps.grade_locked);
}

#[test]
fn dump_truck_mud_diff_lock_inertia_and_haul_trip() {
    let mut world = SiteWorld::new(12, 6, 5.0);
    for c in &mut world.cells {
        c.soil = SoilType::Mud;
    }
    world.stockpile_pos = Vec3::new(5.0, 15.0, 0.0);
    world.haul_gate_pos = Vec3::new(50.0, 15.0, 0.0);
    world.phases.push(make_phase(
        WorkPhaseKind::HaulMaterial,
        MachineKind::DumpTruck,
        1,
    ));

    let mut truck = MachineState::for_kind(
        5,
        "Haul-1",
        MachineKind::DumpTruck,
        Vec3::new(5.0, 15.0, 0.0),
    );
    truck.heading_deg = 90.0; // Facing east (+X) toward haul gate.

    // Load at stockpile.
    let load_in = ControlInput {
        work_tertiary_pulse: true,
        ..ControlInput::default()
    };
    step_machine(&mut world, &mut truck, &load_in, 0.2);
    assert!(truck.payload > 10.0);

    // Drive in mud without diff lock -> mud slip and capped speed.
    let drive = ControlInput {
        throttle: 1.0,
        ..ControlInput::default()
    };
    let (g_no_lock, _) = step_machine(&mut world, &mut truck, &drive, 1.0);
    assert!(g_no_lock.mud_slip);
    let speed_without_lock = truck.speed_mps;

    // Enable diff lock + MudTires -> clears slip and reaches higher gear/speed.
    truck.attachments.push(AttachmentKind::MudTires);
    let engage_lock = ControlInput {
        throttle: 1.0,
        aux_pulse: true,
        ..ControlInput::default()
    };
    step_machine(&mut world, &mut truck, &engage_lock, 0.1);
    assert!(truck.diff_lock);

    let mut g_locked = g_no_lock;
    for _ in 0..30 {
        let (g, _) = step_machine(&mut world, &mut truck, &drive, 0.1);
        g_locked = g;
    }
    assert!(!g_locked.mud_slip);
    assert!(truck.speed_mps > speed_without_lock * 1.4);
    assert!(truck.gear >= 2);

    // Arrive at haul gate and complete haul trip.
    truck.pos = world.haul_gate_pos;
    let gate_in = ControlInput {
        haul_gate_pulse: true,
        ..ControlInput::default()
    };
    let (_, events) = step_machine(&mut world, &mut truck, &gate_in, 0.1);
    assert!(events
        .iter()
        .any(|e| matches!(e, SimEvent::HaulTripComplete { done: 1, total: 1 })));
    assert_eq!(truck.haul_trips_done, 1);
    assert!(world.active_phase().unwrap().completed);
}

#[test]
fn concrete_mixer_pour_vibration_and_slump_spoil() {
    let mut world = SiteWorld::new(6, 6, 4.0);
    world.cells[2 * world.cols + 2].work_zone = true;
    world.phases.push(make_phase(
        WorkPhaseKind::PourConcrete,
        MachineKind::ConcreteMixer,
        0,
    ));

    let mut mixer = MachineState::for_kind(
        6,
        "Mixer-1",
        MachineKind::ConcreteMixer,
        Vec3::new(10.0, 10.0, 0.0),
    );
    mixer.attachments.push(AttachmentKind::HighFreqVibrator);

    // Open pour valve and enable vibrator.
    let start_pour = ControlInput {
        work_tertiary_pulse: true,
        aux_pulse: true,
        ..ControlInput::default()
    };
    step_machine(&mut world, &mut mixer, &start_pour, 0.1);
    assert!(mixer.axis_tertiary > 0.5);
    assert!(mixer.vibrator_on);

    // Spin drum while pouring and vibrating until PourConcrete completes.
    let mut completed = false;
    for _ in 0..45 {
        let (_, events) = step_machine(&mut world, &mut mixer, &ControlInput::default(), 0.1);
        if events
            .iter()
            .any(|e| matches!(e, SimEvent::PhaseComplete { .. }))
        {
            completed = true;
            break;
        }
    }
    assert!(completed);
    let cell = world.cell_at(10.0, 10.0).unwrap();
    assert!(cell.concrete_poured_pct >= 95.0);
    assert!(cell.concrete_vibrated_pct >= 80.0);

    // Test slump spoiling when drum is stalled.
    let mut stale_mixer = MachineState::for_kind(
        7,
        "Mixer-2",
        MachineKind::ConcreteMixer,
        Vec3::new(6.0, 6.0, 0.0),
    );
    stale_mixer.axis_secondary = 0.0; // Drum stalled
    let mut saw_hardening = false;
    let mut saw_spoiled = false;
    for _ in 0..50 {
        let (_, events) = step_machine(&mut world, &mut stale_mixer, &ControlInput::default(), 1.0);
        if events
            .iter()
            .any(|e| matches!(e, SimEvent::ConcreteHardening { .. }))
        {
            saw_hardening = true;
        }
        if events
            .iter()
            .any(|e| matches!(e, SimEvent::ConcreteSpoiled))
        {
            saw_spoiled = true;
        }
    }
    assert!(saw_hardening);
    assert!(saw_spoiled);
    assert!(stale_mixer.slump_spoiled);
    assert!(stale_mixer.payload.abs() < 1e-4);
}

#[test]
fn compactor_proctor_pass_and_overspeed_warning() {
    let mut world = SiteWorld::new(8, 4, 4.0);
    world.cell_at_mut(6.0, 6.0).unwrap().work_zone = true;
    world.cell_at_mut(10.0, 6.0).unwrap().work_zone = true;
    world.phases.push(make_phase(
        WorkPhaseKind::Compact,
        MachineKind::Compactor,
        0,
    ));

    let mut comp = MachineState::for_kind(
        8,
        "Comp-1",
        MachineKind::Compactor,
        Vec3::new(6.0, 6.0, 0.0),
    );
    comp.heading_deg = 90.0;

    // Cycle aux_pulse through 0.0 -> 0.5 -> 1.0.
    let pulse = ControlInput {
        aux_pulse: true,
        ..ControlInput::default()
    };
    step_machine(&mut world, &mut comp, &pulse, 0.05);
    assert!((comp.axis_secondary - 0.5).abs() < 1e-4);
    step_machine(&mut world, &mut comp, &pulse, 0.05);
    assert!((comp.axis_secondary - 1.0).abs() < 1e-4);

    // Drive overspeed (> 3.2 m/s) -> emits OverspeedCompactor and under-compacts.
    comp.speed_mps = 4.0;
    let fast = ControlInput {
        throttle: 1.0,
        ..ControlInput::default()
    };
    let mut saw_overspeed = false;
    for _ in 0..10 {
        let (_, events) = step_machine(&mut world, &mut comp, &fast, 0.1);
        if events
            .iter()
            .any(|e| matches!(e, SimEvent::OverspeedCompactor))
        {
            saw_overspeed = true;
        }
    }
    assert!(saw_overspeed);
    assert!(world.cell_at(6.0, 6.0).unwrap().compaction_pct < 80.0);

    // Slow pass (<= 2.8 m/s) over work-zone cells achieves >= 95% Proctor.
    comp.pos = Vec3::new(6.0, 6.0, 0.0);
    comp.speed_mps = 2.0;
    let steady = ControlInput {
        throttle: 0.42,
        ..ControlInput::default()
    };
    let mut reached = false;
    for _ in 0..35 {
        let (_, events) = step_machine(&mut world, &mut comp, &steady, 0.1);
        if events
            .iter()
            .any(|e| matches!(e, SimEvent::CompactionReached { .. }))
        {
            reached = true;
        }
    }
    assert!(reached);
    assert!(world.cell_at(6.0, 6.0).unwrap().compaction_pct >= 95.0);
    assert!(world.cell_at(10.0, 6.0).unwrap().compaction_pct >= 95.0);
    assert!(world.active_phase().unwrap().completed);
}

#[test]
fn crane_rigging_wind_sway_and_lmi_overload() {
    let mut world = SiteWorld::new(10, 10, 5.0);
    world.weather = WeatherKind::HighWind;
    world.step_weather(1.0);
    world.crane_targets.push(CraneTarget {
        id: 1,
        label: "Steel Girder".to_string(),
        pickup: Vec3::new(25.0, 35.0, 0.0),
        place: Vec3::new(35.0, 25.0, 0.0),
        weight_tons: 14.0,
        rigged: false,
        placed: false,
    });
    world
        .phases
        .push(make_phase(WorkPhaseKind::CraneErect, MachineKind::Crane, 0));

    let mut crane =
        MachineState::for_kind(9, "Crane-1", MachineKind::Crane, Vec3::new(25.0, 25.0, 0.0));
    // Lower hook to pickup height (~10m radius at axis_secondary=0.3 => (25, 35)).
    crane.axis_primary = 0.2;
    crane.axis_secondary = 0.3;

    // Lifting 14 tons WITHOUT outriggers triggers LMI overload trip.
    let rig_no_out = ControlInput {
        work_tertiary_pulse: true,
        ..ControlInput::default()
    };
    let (g_trip, ev_trip) = step_machine(&mut world, &mut crane, &rig_no_out, 0.1);
    assert!(g_trip.lmi_ratio >= 1.0);
    assert!(ev_trip.iter().any(|e| matches!(e, SimEvent::LmiTrip)));
    assert_eq!(world.lmi_overloads, 1);

    // Unrig, deploy outriggers, verify travel locked, and re-rig cleanly.
    world.crane_targets[0].rigged = false;
    crane.rigged_target_id = None;
    crane.rigged_load_tons = 0.0;
    let deploy_out = ControlInput {
        aux_pulse: true,
        throttle: 1.0,
        ..ControlInput::default()
    };
    step_machine(&mut world, &mut crane, &deploy_out, 0.1);
    assert!(crane.outriggers_deployed);
    assert!(crane.speed_mps.abs() < 0.01);

    let (g_ok, ev_rig) = step_machine(&mut world, &mut crane, &rig_no_out, 0.1);
    assert!(g_ok.lmi_ratio < 0.85);
    assert!(ev_rig
        .iter()
        .any(|e| matches!(e, SimEvent::LoadRigged { .. })));

    // Extending trolley increases LMI ratio into warning band; HeavyCounterweight reduces it.
    let mut heavy_crane = crane.clone();
    let extend = ControlInput {
        work_secondary: 1.0,
        ..ControlInput::default()
    };
    let mut g_std_ext = GaugeReadings::default();
    let mut saw_lmi_warn = false;
    for _ in 0..3 {
        let (g, ev) = step_machine(&mut world, &mut heavy_crane, &extend, 0.1);
        g_std_ext = g;
        if ev.iter().any(|e| matches!(e, SimEvent::LmiWarning { .. })) {
            saw_lmi_warn = true;
        }
    }
    assert!((0.85..1.0).contains(&g_std_ext.lmi_ratio));
    assert!(saw_lmi_warn);
    heavy_crane
        .attachments
        .push(AttachmentKind::HeavyCounterweight);
    let (g_heavy_ext, _) =
        step_machine(&mut world, &mut heavy_crane, &ControlInput::default(), 0.05);
    assert!(g_heavy_ext.lmi_ratio < g_std_ext.lmi_ratio);

    // Compare wind sway with and without AntiSwayRigging.
    let mut unamped = crane.clone();
    for _ in 0..40 {
        step_machine(&mut world, &mut unamped, &ControlInput::default(), 0.1);
    }
    let undamped_sway = unamped.sway_rad.abs();

    crane.attachments.push(AttachmentKind::AntiSwayRigging);
    for _ in 0..40 {
        step_machine(&mut world, &mut crane, &ControlInput::default(), 0.1);
    }
    assert!(undamped_sway > crane.sway_rad.abs());
    assert!(undamped_sway > 0.02);

    // Slew 90 degrees east to place target at (35, 25).
    let slew_east = ControlInput {
        slew: 1.0,
        ..ControlInput::default()
    };
    for _ in 0..20 {
        step_machine(&mut world, &mut crane, &slew_east, 0.1);
    }
    assert!((crane.cab_slew_deg - 90.0).abs() < 2.0);
    let place = ControlInput {
        work_tertiary_pulse: true,
        ..ControlInput::default()
    };
    let (_, ev_place) = step_machine(&mut world, &mut crane, &place, 0.1);
    assert!(ev_place
        .iter()
        .any(|e| matches!(e, SimEvent::LoadPlaced { .. })));
    assert!(world.active_phase().unwrap().completed);
}

#[test]
fn weather_occlusion_fuel_and_breakdown() {
    let mut world = SiteWorld::new(6, 6, 4.0);
    world.structures.push((Vec3::new(10.0, 10.0, 0.0), 1.5));
    assert!(world.is_occluded(Vec3::new(2.0, 10.0, 1.5), Vec3::new(18.0, 10.0, 0.0)));
    assert!(!world.is_occluded(Vec3::new(2.0, 15.0, 1.5), Vec3::new(18.0, 15.0, 0.0)));

    world.cells[0].soil = SoilType::Topsoil;
    world.cells[0].concrete_poured_pct = 50.0;
    world.weather = WeatherKind::HeavyRain;
    for _ in 0..20 {
        world.step_weather(1.0);
    }
    assert_eq!(world.cells[0].soil, SoilType::Mud);
    assert!(world.rain_concrete_damage > 0.0);

    // Boundary hit + refuel + breakdown at condition <= 5%.
    let mut machine = MachineState::for_kind(
        10,
        "Skid-Test",
        MachineKind::SkidSteer,
        Vec3::new(23.2, 12.0, 0.0),
    );
    machine.heading_deg = 90.0;
    machine.fuel_pct = 10.0;
    let drive_east = ControlInput {
        throttle: 1.0,
        ..ControlInput::default()
    };
    let (_, ev_bound) = step_machine(&mut world, &mut machine, &drive_east, 0.5);
    assert!(ev_bound.iter().any(|e| matches!(e, SimEvent::BoundaryHit)));

    machine.pos = world.refuel_pos;
    machine.speed_mps = 0.0;
    step_machine(&mut world, &mut machine, &ControlInput::default(), 1.0);
    assert!(machine.fuel_pct > 20.0);

    machine.condition_pct = 5.0;
    let (_, ev_break) = step_machine(&mut world, &mut machine, &drive_east, 0.1);
    assert!(ev_break.iter().any(|e| matches!(e, SimEvent::Breakdown)));
    assert!(machine.speed_mps.abs() < 1e-4);
}

#[test]
fn inspection_grading_scores_bonuses_and_fines() {
    let mut world = SiteWorld::new(4, 4, 4.0);
    for c in &mut world.cells {
        c.work_zone = true;
        c.elevation_m = 0.0;
        c.target_elevation_m = 0.0;
        c.compaction_pct = 98.0;
    }
    let mut grade = make_phase(WorkPhaseKind::Grade, MachineKind::Dozer, 0);
    grade.progress = 1.0;
    grade.completed = true;
    let mut compact = make_phase(WorkPhaseKind::Compact, MachineKind::Compactor, 0);
    compact.progress = 1.0;
    compact.completed = true;
    world.phases.push(grade);
    world.phases.push(compact);
    world.deadline_s = Some(300.0);
    world.elapsed_s = 240.0;

    let gold = inspect_site(&world, 10_000, 1_500, 1_000);
    assert_eq!(gold.grade, InspectionGrade::Gold);
    assert_eq!(gold.final_payout, 11_500);
    assert!(gold.reputation_delta > 0);
    assert!(!gold.summary_lines.is_empty());

    // Missed deadline + 1 utility strike drops grade and levies fine + penalty.
    world.elapsed_s = 360.0;
    world.utility_strikes = 1;
    let penalized = inspect_site(&world, 10_000, 1_500, 1_000);
    assert_eq!(penalized.grade, InspectionGrade::Standard);
    assert_eq!(penalized.schedule_delta, -1_000);
    assert_eq!(penalized.fines, 2_500);
    assert_eq!(penalized.final_payout, 6_500);

    // Two utility strikes fails inspection.
    world.utility_strikes = 2;
    let failed = inspect_site(&world, 10_000, 1_500, 1_000);
    assert_eq!(failed.grade, InspectionGrade::Failed);
    assert!(failed.reputation_delta < 0);
}
