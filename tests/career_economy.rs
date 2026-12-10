use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use hearken::seal::Key;
use hearken::Vault;
use iron_and_grade::career::{
    build_career_session, build_site_for_contract, contract_by_id, curated_contracts,
    generate_offers, load_career, save_career, sync_career_session, BidOutcome, BidStrategy,
    CareerState, HaulOption, LoadCareerOutcome, YardFacility, SAVE_FILE,
};
use iron_and_grade::modes::certification::{
    all_exams, all_lessons, evaluate_exam, start_exam, start_lesson,
};
use iron_and_grade::modes::emergency::{
    all_emergencies, evaluate_emergency, start_emergency, start_emergency_by_id, EmergencyKind,
    EmergencyMedal,
};
use iron_and_grade::modes::quick_job::{all_quick_jobs, start_quick_job, QuickJobCategory};
use iron_and_grade::modes::sandbox::{start_sandbox, SandboxConfig, SandboxSize};
use iron_and_grade::modes::GameModeKind;
use iron_and_grade::sim::{
    inspect_site, spec, AttachmentKind, ControlInput, InspectionGrade, InspectionReport,
    MachineKind, WeatherKind, WorkPhaseKind,
};

fn make_temp_vault_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "iron_and_grade_test_{}_{}",
        label,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp vault dir");
    dir
}

fn passing_report(base_payout: i64, bonus: i64) -> InspectionReport {
    InspectionReport {
        grade: InspectionGrade::Gold,
        elevation_score: 98.0,
        compaction_score: 97.0,
        concrete_score: 98.0,
        crane_score: 100.0,
        safety_score: 100.0,
        overall_score: 98.0,
        schedule_delta: bonus,
        fines: 0,
        base_payout,
        final_payout: base_payout + bonus,
        reputation_delta: 15,
        summary_lines: vec!["Inspection result: Gold.".to_string()],
    }
}

#[test]
fn all_five_tiers_contracts_have_20_unique_playable_sites() {
    let all = curated_contracts();
    assert_eq!(all.len(), 20);

    let mut by_tier: BTreeMap<u8, usize> = BTreeMap::new();
    let mut ids = HashSet::new();
    for c in &all {
        assert!((1..=5).contains(&c.tier));
        assert!(ids.insert(c.id.clone()), "duplicate contract id {}", c.id);
        assert!(!c.phases.is_empty(), "{} must have phases", c.id);
        assert!(
            !c.required_machines.is_empty(),
            "{} must require at least one machine",
            c.id
        );
        assert!(c.base_payout > 0);
        *by_tier.entry(c.tier).or_insert(0) += 1;

        let world = build_site_for_contract(c, WeatherKind::Overcast, HaulOption::PaidDelivery);
        assert_eq!(world.phases.len(), c.phases.len());
        assert_eq!(world.utilities.len(), c.utility_count);
        assert_eq!(world.crane_targets.len(), c.crane_targets_count);
        assert_eq!(world.structures.len(), c.structure_count);
        assert!(world.cells.iter().any(|cell| cell.work_zone));
        if c.phases.iter().any(|p| p.kind == WorkPhaseKind::CraneErect) {
            assert!(!world.crane_targets.is_empty());
        }
    }
    for tier in 1..=5 {
        assert_eq!(
            by_tier.get(&tier).copied().unwrap_or(0),
            4,
            "tier {tier} must have 4 curated contracts"
        );
        let offers = generate_offers(tier, 2, 1, 99);
        assert_eq!(offers.len(), 8);
        assert!(offers.iter().all(|o| o.spec.tier <= tier));
        assert!(offers.iter().any(|o| o.spec.tier == tier));
    }

    assert!(contract_by_id("t5_stadium_bowl").is_some());
}

#[test]
fn fleet_buying_used_market_rentals_selling_refuel_repair_and_attachments() {
    let mut career = CareerState::new("Summit Earthworks");
    assert_eq!(career.day, 1);
    assert_eq!(career.cash, 45_000);
    assert_eq!(career.bonding_tier, 1);
    assert_eq!(career.fleet.len(), 1);
    assert_eq!(career.fleet[0].kind, MachineKind::SkidSteer);
    assert!(career.certifications.contains(&MachineKind::SkidSteer));
    assert!(!career.used_market.is_empty());
    assert_eq!(career.weather_forecast.len(), 3);

    // Buy a used machine if affordable, or fund via loan and buy new/used.
    let loan_id = career
        .take_loan(45_000)
        .expect("take loan within Tier 1 cap");
    assert!(loan_id > 0);
    assert_eq!(career.cash, 90_000);

    // Exceeding Tier 1 max debt ($50,000) is rejected.
    assert!(career.take_loan(10_000).is_err());

    // Buy from used market (pick an affordable listing).
    let (listing_idx, listing_kind, listing_price) = career
        .used_market
        .iter()
        .enumerate()
        .min_by_key(|(_, l)| l.price)
        .map(|(idx, l)| (idx, l.kind, l.price))
        .expect("used market listing available");
    let cash_before = career.cash;
    let used_id = career
        .buy_machine(listing_kind, Some(listing_idx))
        .expect("buy used listing");
    assert_eq!(career.cash, cash_before - listing_price);
    let owned_used = career.fleet.iter().find(|m| m.id == used_id).unwrap();
    assert!(owned_used.is_used);
    assert!(owned_used.condition_pct < 100.0);

    // Refuel & repair with FuelDepot / MaintenanceBay upgrade discounts.
    let raw_refuel = career.refuel_machine(used_id).expect("refuel used");
    assert!(raw_refuel > 0);
    assert!(
        (career
            .fleet
            .iter()
            .find(|m| m.id == used_id)
            .unwrap()
            .fuel_pct
            - 100.0)
            .abs()
            < 0.01
    );

    let repair_cost = career.repair_machine(used_id).expect("repair used");
    assert!(repair_cost > 0);
    assert!(
        (career
            .fleet
            .iter()
            .find(|m| m.id == used_id)
            .unwrap()
            .condition_pct
            - 100.0)
            .abs()
            < 0.01
    );

    // Buy compatible attachment; incompatible attachment is rejected.
    let compat_att = AttachmentKind::for_machine(MachineKind::SkidSteer)[0];
    let starter_id = career.fleet[0].id;
    let att_cost = career
        .buy_attachment(starter_id, compat_att)
        .expect("install compatible attachment");
    assert_eq!(att_cost, compat_att.price());
    assert!(career.fleet[0].attachments.contains(&compat_att));
    assert!(career
        .buy_attachment(starter_id, AttachmentKind::TrenchBucket)
        .is_err());

    // Buy a brand-new SkidSteer and compare yard fuel/repair discount after upgrades.
    let new_id = career
        .buy_machine(MachineKind::SkidSteer, None)
        .expect("buy new skid steer");
    career
        .fleet
        .iter_mut()
        .find(|m| m.id == new_id)
        .unwrap()
        .fuel_pct = 50.0;
    career
        .fleet
        .iter_mut()
        .find(|m| m.id == new_id)
        .unwrap()
        .condition_pct = 70.0;
    let _ = career.take_loan(4_000);
    career.cash += 50_000;
    let cost_depot = career
        .upgrade_yard(YardFacility::FuelDepot)
        .expect("upgrade fuel depot");
    assert!(cost_depot > 0);
    let cost_bay = career
        .upgrade_yard(YardFacility::MaintenanceBay)
        .expect("upgrade maintenance bay");
    assert!(cost_bay > 0);

    let full_tank_cost_discounted = career.refuel_machine(new_id).expect("discounted refuel");
    let undiscounted_expected =
        ((0.5 * spec(MachineKind::SkidSteer).fuel_capacity_gal) * 4.25).ceil() as i64;
    assert!(full_tank_cost_discounted < undiscounted_expected);

    let repair_discounted = career.repair_machine(new_id).expect("discounted repair");
    let undiscounted_repair =
        (0.30 * spec(MachineKind::SkidSteer).new_price as f32 * 0.18).ceil() as i64;
    assert!(repair_discounted < undiscounted_repair);

    // Rent and return a machine.
    let rent_id = career
        .rent_machine(MachineKind::Excavator)
        .expect("rent excavator");
    assert_eq!(career.rentals.len(), 1);
    career.return_rental(rent_id).expect("return rental");
    assert!(career.rentals.is_empty());

    // Sell machine adds resale value and removes from fleet.
    let cash_pre_sell = career.cash;
    let sold_val = career.sell_machine(new_id).expect("sell machine");
    assert!(sold_val > 0);
    assert_eq!(career.cash, cash_pre_sell + sold_val);
    assert!(!career.fleet.iter().any(|m| m.id == new_id));

    // Repay loan completely.
    let debt = career.loans[0].balance;
    let repaid = career.repay_loan(0, debt + 1_000).expect("repay full loan");
    assert_eq!(repaid, debt);
}

#[test]
fn bidding_crew_ai_advancement_weather_and_bonding_progression() {
    let mut career = CareerState::new("Cascade Civil");

    // Verify Outbid on high-competition Aggressive bid, and Won on Conservative bid.
    let high_comp_idx = career
        .bid_board
        .iter()
        .position(|o| o.spec.required_machines == vec![MachineKind::SkidSteer])
        .expect("starter skid steer offer exists on Day 1");

    // Clone the offer to inspect competition and test deterministic Aggressive outbid if competition > 0.57.
    career.bid_board[high_comp_idx].competition = 0.80;
    let outbid = career
        .place_bid(high_comp_idx, BidStrategy::Aggressive, HaulOption::SelfHaul)
        .expect("aggressive bid executes");
    assert_eq!(outbid, BidOutcome::Outbid);
    assert!(career.active_contract.is_none());

    // Refresh via advance_day and ensure 3-day rolling weather forecast shifts.
    let initial_forecast = career.weather_forecast.clone();
    let summary = career.advance_day();
    assert!(!summary.is_empty());
    assert_eq!(career.day, 2);
    assert_eq!(career.weather_forecast.len(), 3);
    assert_eq!(career.weather_forecast[0], initial_forecast[1]);
    assert_eq!(career.weather_forecast[1], initial_forecast[2]);

    // Find a multi-phase contract (Driveway Regrade) and certify if needed.
    let driveway_idx = career
        .bid_board
        .iter()
        .position(|o| o.spec.id == "t1_driveway_regrade")
        .expect("driveway regrade on bid board");
    let outcome = career
        .place_bid(
            driveway_idx,
            BidStrategy::Conservative,
            HaulOption::PaidDelivery,
        )
        .expect("win conservative driveway bid");
    assert_eq!(outcome, BidOutcome::Won);
    assert!(career.active_contract.is_some());

    // Hire crew, assign to secondary phase (index 1: Grade), and verify AI advancement per day.
    let crew_id = career.hire_crew(0).expect("hire applicant");
    career
        .assign_crew_to_phase(crew_id, 1)
        .expect("assign crew to secondary phase");
    let crew_skill = career.crew[0].skill;
    let cash_before_day = career.cash;
    let wage = career.crew[0].daily_wage;

    let day_log = career.advance_day();
    assert!(day_log.iter().any(|l| l.contains("crew wages")));
    assert_eq!(career.cash, cash_before_day - wage);

    let contract = career.active_contract.as_ref().unwrap();
    let expected_prog = (crew_skill as f32 * 0.20).clamp(0.0, 1.0);
    assert!(
        (contract.site.phases[1].progress - expected_prog).abs() < 1e-4,
        "expected {}, got {}",
        expected_prog,
        contract.site.phases[1].progress
    );
    assert!(career.crew[0].fatigue_pct > 0.0);
    assert!(career.crew[0].xp > 0);
    // Primary phase 0 was not touched and remains incomplete.
    assert!(!contract.site.phases[0].completed);

    // Sync Career SiteSession, complete active contract, and check rewards + crew freed.
    let mut session = build_career_session(&career).expect("build career session");
    assert_eq!(session.mode, GameModeKind::Career);
    session.site.elapsed_s = 120.0;
    session.machines[0].fuel_pct = 82.5;
    sync_career_session(&mut career, &session).expect("sync session back");
    assert!((career.fleet[0].fuel_pct - 82.5).abs() < 0.01);

    let report = passing_report(session.base_payout, session.bonus);
    let payout = career
        .complete_active_contract(&report)
        .expect("complete contract");
    assert_eq!(payout, report.final_payout);
    assert!(career.active_contract.is_none());
    assert_eq!(career.completed_jobs, 1);
    assert!(career.reputation >= 15);
    assert!(career.crew[0].assigned_phase_idx.is_none());

    // Upgrade yard DispatchOffice increases bid board slots.
    let _ = career.upgrade_yard(YardFacility::DispatchOffice).unwrap();
    assert_eq!(career.yard.bid_board_slots(), 6);
    assert_eq!(career.bid_board.len(), 6);

    // Upgrade bonding tiers 1 -> 2 -> 3 -> 4 -> 5.
    career.cash += 500_000;
    career.reputation = 120;
    career.completed_jobs = 12;
    career.safety_rating = 98.0;

    for expected_tier in 2..=5 {
        let fee = career.upgrade_bond().expect("upgrade bonding tier");
        assert!(fee > 0);
        assert_eq!(career.bonding_tier, expected_tier);
        assert!(career
            .bid_board
            .iter()
            .any(|o| o.spec.tier == expected_tier));
    }
    assert!(career.upgrade_bond().is_err());
}

#[test]
fn vault_career_save_load_round_trip_and_tamper_detection() {
    let dir = make_temp_vault_dir("vault_roundtrip");

    // Plain developer vault round-trip.
    {
        let mut vault = Vault::with_key(&dir, None);
        assert_eq!(load_career(&mut vault), LoadCareerOutcome::Missing);

        let mut state = CareerState::new("Vault Builders");
        state.cash = 77_777;
        state.grant_certification(MachineKind::Excavator);
        save_career(&mut vault, &state).expect("save career JSON");

        match load_career(&mut vault) {
            LoadCareerOutcome::Loaded(loaded) => assert_eq!(loaded, state),
            other => panic!("expected Loaded, got {other:?}"),
        }
    }

    // Sealed vault round-trip & tamper detection.
    let sealed_dir = make_temp_vault_dir("vault_sealed");
    {
        let key = Key::from_bytes([42u8; 32]);
        let mut vault = Vault::with_key(&sealed_dir, Some(key.clone()));
        let state = CareerState::new("Sealed Builders");
        save_career(&mut vault, &state).expect("save sealed career");

        // Developer vault without key sees Locked.
        let mut dev_vault = Vault::with_key(&sealed_dir, None);
        assert_eq!(load_career(&mut dev_vault), LoadCareerOutcome::Locked);

        // Sealed vault reads cleanly.
        assert!(matches!(
            load_career(&mut vault),
            LoadCareerOutcome::Loaded(_)
        ));

        // Corrupt a byte in the sealed save file -> Tampered.
        let path = sealed_dir.join(SAVE_FILE);
        let mut raw = std::fs::read(&path).unwrap();
        let last = raw.len() - 1;
        raw[last] ^= 0xFF;
        std::fs::write(&path, raw).unwrap();
        assert!(matches!(
            load_career(&mut vault),
            LoadCareerOutcome::Tampered(_)
        ));
    }

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&sealed_dir);
}

#[test]
fn certification_lessons_and_timed_exams_cover_all_7_machines() {
    let lessons = all_lessons();
    let exams = all_exams();
    assert_eq!(lessons.len(), 7);
    assert_eq!(exams.len(), 7);

    for &kind in MachineKind::all() {
        let lesson = start_lesson(kind);
        assert!(lesson.is_lesson());
        assert_eq!(lesson.cert_machine, Some(kind));
        assert!(!lesson.cert_lesson_steps.is_empty());
        assert!(lesson.unlimited_resources);
        assert_eq!(lesson.active_machine().kind, kind);

        let mut exam = start_exam(kind);
        assert_eq!(exam.mode, GameModeKind::CertificationExam);
        assert!(exam.time_limit_s.is_some());
        assert!(!exam.is_lesson());

        // Step once to verify machine physics execute cleanly on exam session.
        let _ = exam.step_active(&ControlInput::default(), 0.05);

        let pass_rep = passing_report(0, 0);
        let passed = evaluate_exam(kind, &pass_rep, 60.0);
        assert!(passed.passed, "expected pass for {:?}", kind);

        let overtime = evaluate_exam(kind, &pass_rep, exam.time_limit_s.unwrap() + 15.0);
        assert!(!overtime.passed, "overtime should fail for {:?}", kind);

        let unsafe_rep = InspectionReport {
            safety_score: 75.0,
            ..pass_rep
        };
        let unsafe_res = evaluate_exam(kind, &unsafe_rep, 60.0);
        assert!(!unsafe_res.passed, "utility/LMI strike should fail exam");
    }
}

#[test]
fn quick_job_sandbox_and_emergency_dispatch_modes() {
    // Quick Job: 20 contracts + 7 single-machine drills.
    let jobs = all_quick_jobs();
    assert_eq!(jobs.len(), 27);
    assert_eq!(
        jobs.iter()
            .filter(|j| j.category == QuickJobCategory::Contract)
            .count(),
        20
    );
    assert_eq!(
        jobs.iter()
            .filter(|j| j.category == QuickJobCategory::MachineDrill)
            .count(),
        7
    );

    let multi = jobs
        .iter()
        .find(|j| j.required_machines.len() >= 4)
        .expect("multi-machine contract in quick jobs");
    let session = start_quick_job(multi, WeatherKind::LightRain);
    assert_eq!(session.mode, GameModeKind::QuickJob);
    assert_eq!(session.machines.len(), multi.required_machines.len());
    assert_eq!(session.site.weather, WeatherKind::LightRain);

    // Sandbox: all 7 machines spawned, active focused on selected machine, unlimited resources.
    for size in SandboxSize::ALL {
        let cfg = SandboxConfig {
            size,
            soil: iron_and_grade::sim::SoilType::Mud,
            weather: WeatherKind::HighWind,
            wind_level: 1.5,
            utility_count: 3,
            machine: MachineKind::Crane,
            phase_kind: WorkPhaseKind::CraneErect,
        };
        let mut sb = start_sandbox(&cfg);
        assert_eq!(sb.mode, GameModeKind::Sandbox);
        assert!(sb.unlimited_resources);
        assert_eq!(sb.machines.len(), 7);
        assert_eq!(sb.active_machine().kind, MachineKind::Crane);
        assert_eq!(sb.site.utilities.len(), 3);
        assert!(sb.site.wind_mps > WeatherKind::HighWind.base_wind_mps());
        let next_idx = sb.switch_machine();
        assert_eq!(sb.active_machine_idx, next_idx);
        assert!(sb.machines.iter().all(|m| sb.site.in_bounds(m.pos)));
    }

    // Emergency Dispatch: 5 scenarios and Gold/Silver/Bronze/Failed medal grading.
    let emergencies = all_emergencies();
    assert_eq!(emergencies.len(), 5);
    for sc in &emergencies {
        let sess = start_emergency(sc.kind);
        assert_eq!(sess.mode, GameModeKind::Emergency);
        assert_eq!(sess.emergency_id.as_deref(), Some(sc.id));
        assert!(start_emergency_by_id(sc.id).is_some());
        assert!(!sess.machines.is_empty());
        assert_eq!(sess.site.weather, sc.weather);
    }

    let storm = EmergencyKind::StormDebris;
    let gold_rep = passing_report(12_000, 3_000);
    let gold = evaluate_emergency(storm, &gold_rep, 70.0);
    assert_eq!(gold.medal, EmergencyMedal::Gold);
    assert!(gold.payout > gold_rep.final_payout);

    let silver_rep = InspectionReport {
        grade: InspectionGrade::Standard,
        overall_score: 82.0,
        safety_score: 85.0,
        final_payout: 12_000,
        ..gold_rep.clone()
    };
    let silver = evaluate_emergency(storm, &silver_rep, 100.0);
    assert_eq!(silver.medal, EmergencyMedal::Silver);

    let bronze_rep = InspectionReport {
        grade: InspectionGrade::Conditional,
        overall_score: 70.0,
        safety_score: 70.0,
        final_payout: 10_000,
        ..gold_rep.clone()
    };
    let bronze = evaluate_emergency(storm, &bronze_rep, 140.0);
    assert_eq!(bronze.medal, EmergencyMedal::Bronze);

    let failed_time = evaluate_emergency(storm, &gold_rep, 200.0);
    assert_eq!(failed_time.medal, EmergencyMedal::Failed);

    let mut failed_world = start_emergency(storm).site;
    failed_world.utility_strikes = 2;
    let fail_rep = inspect_site(&failed_world, 12_000, 3_000, 2_400);
    let failed_safety = evaluate_emergency(storm, &fail_rep, 50.0);
    assert_eq!(failed_safety.medal, EmergencyMedal::Failed);
}
