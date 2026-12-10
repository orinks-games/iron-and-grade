//! Career economy state: fleet ownership, rentals, crew, loans, yard upgrades, and vault saves.

use std::collections::BTreeSet;

use hearken::{Opened, Vault};
use serde::{Deserialize, Serialize};

use crate::career::contracts::{
    build_site_for_contract, generate_offers, spawn_positions_for_site, BidOutcome, BidStrategy,
    ContractOffer, HaulOption, ALL_WEATHER,
};
use crate::sim::{
    spec, AttachmentKind, InspectionGrade, InspectionReport, MachineKind, MachineState, SiteWorld,
    SoilType, WeatherKind, WorkPhaseKind,
};

/// File name inside the Hearken vault for career progression saves.
pub const SAVE_FILE: &str = "career.json";

/// Starting bank balance for a newly founded contracting company.
const STARTING_CASH: i64 = 45_000;

/// Diesel fuel baseline price per gallon before fuel depot discounts.
const FUEL_PRICE_PER_GAL: f32 = 4.25;

/// Owned heavy equipment unit in the player's fleet.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct OwnedMachine {
    pub id: u64,
    pub kind: MachineKind,
    pub name: String,
    pub condition_pct: f32,
    pub fuel_pct: f32,
    pub hours: f32,
    pub is_used: bool,
    pub attachments: Vec<AttachmentKind>,
    pub assigned_crew_id: Option<u32>,
}

/// Used equipment lot entry available for discounted purchase.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct UsedListing {
    pub kind: MachineKind,
    pub price: i64,
    pub condition_pct: f32,
    pub hours: f32,
    pub attachments: Vec<AttachmentKind>,
}

/// Active daily equipment rental.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ActiveRental {
    pub id: u64,
    pub kind: MachineKind,
    pub daily_rate: i64,
    pub days_rented: u32,
    pub fuel_pct: f32,
}

/// Operator on payroll or candidate pool.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CrewMember {
    pub id: u32,
    pub name: String,
    pub specialty: MachineKind,
    pub skill: u8,
    pub daily_wage: i64,
    pub fatigue_pct: f32,
    pub assigned_phase_idx: Option<usize>,
    #[serde(default)]
    pub xp: u32,
}

/// Outstanding business loan tracked by daily interest and amortization.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Loan {
    pub id: u64,
    pub principal: i64,
    pub balance: i64,
    pub daily_interest_bps: u32,
    pub daily_payment: i64,
}

/// Individual yard facility upgradable up to level 3.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum YardFacility {
    FuelDepot,
    MaintenanceBay,
    DispatchOffice,
    MaterialStockpile,
}

impl YardFacility {
    pub const ALL: [YardFacility; 4] = [
        YardFacility::FuelDepot,
        YardFacility::MaintenanceBay,
        YardFacility::DispatchOffice,
        YardFacility::MaterialStockpile,
    ];

    pub fn label(self) -> &'static str {
        match self {
            YardFacility::FuelDepot => "Fuel Depot",
            YardFacility::MaintenanceBay => "Maintenance Bay",
            YardFacility::DispatchOffice => "Dispatch Office",
            YardFacility::MaterialStockpile => "Material Stockpile",
        }
    }

    pub fn effect_summary(self) -> &'static str {
        match self {
            YardFacility::FuelDepot => "Reduces refueling costs by 15% per upgrade level.",
            YardFacility::MaintenanceBay => "Reduces fleet repair costs by 15% per upgrade level.",
            YardFacility::DispatchOffice => {
                "Expands daily bid board slots (+2 per level) and improves bid competitiveness."
            }
            YardFacility::MaterialStockpile => {
                "Reduces paid delivery fees and earns material margin rebates on completed contracts."
            }
        }
    }
}

/// Yard infrastructure upgrade levels (`0..=3` each).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct YardUpgrades {
    pub fuel_depot: u8,
    pub maintenance_bay: u8,
    pub dispatch_office: u8,
    pub material_stockpile: u8,
}

impl YardUpgrades {
    /// Current upgrade level (`0..=3`) for `kind`.
    pub fn level(&self, kind: YardFacility) -> u8 {
        match kind {
            YardFacility::FuelDepot => self.fuel_depot,
            YardFacility::MaintenanceBay => self.maintenance_bay,
            YardFacility::DispatchOffice => self.dispatch_office,
            YardFacility::MaterialStockpile => self.material_stockpile,
        }
    }

    /// Upgrade cost for the next level of `kind`, or `None` when already at level 3.
    pub fn upgrade_cost(&self, kind: YardFacility) -> Option<i64> {
        let lvl = self.level(kind);
        if lvl >= 3 {
            return None;
        }
        let base = match kind {
            YardFacility::FuelDepot => 9_000,
            YardFacility::MaintenanceBay => 11_000,
            YardFacility::DispatchOffice => 10_000,
            YardFacility::MaterialStockpile => 8_500,
        };
        let mult = match lvl {
            0 => 1,
            1 => 2,
            _ => 4,
        };
        Some(base * mult)
    }

    /// Fuel cost multiplier (`1.0` at level 0 down to `0.55` at level 3).
    pub fn fuel_discount_mult(&self) -> f32 {
        (1.0 - self.fuel_depot.min(3) as f32 * 0.15).clamp(0.4, 1.0)
    }

    /// Repair cost multiplier (`1.0` at level 0 down to `0.55` at level 3).
    pub fn repair_discount_mult(&self) -> f32 {
        (1.0 - self.maintenance_bay.min(3) as f32 * 0.15).clamp(0.4, 1.0)
    }

    /// Maximum bid board offers generated each day.
    pub fn bid_board_slots(&self) -> usize {
        4 + self.dispatch_office.min(3) as usize * 2
    }

    /// Competitive bid win bonus provided by the dispatch office.
    pub fn bid_edge_bonus(&self) -> f32 {
        self.dispatch_office.min(3) as f32 * 0.05
    }

    /// Material and delivery cost multiplier (`1.0` at level 0 down to `0.70` at level 3).
    pub fn material_cost_discount_mult(&self) -> f32 {
        (1.0 - self.material_stockpile.min(3) as f32 * 0.10).clamp(0.5, 1.0)
    }
}

/// Prerequisites and fee required to advance to the next bonding tier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BondRequirement {
    pub next_tier: u8,
    pub cost: i64,
    pub min_reputation: i32,
    pub min_safety: f32,
    pub min_completed_jobs: u32,
}

/// Awarded contract currently underway with site state and dispatched machinery.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ActiveContract {
    pub offer: ContractOffer,
    pub haul_option: HaulOption,
    pub site: SiteWorld,
    pub accepted_day: u32,
    pub deadline_day: u32,
    pub awarded_payout: i64,
    pub machines_dispatched: Vec<MachineState>,
}

/// Result of attempting to load [`SAVE_FILE`] from a [`Vault`].
#[derive(Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum LoadCareerOutcome {
    Loaded(CareerState),
    Missing,
    Tampered(String),
    Locked,
}

/// Persistent contractor company state for Career Mode.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CareerState {
    pub company_name: String,
    pub day: u32,
    pub cash: i64,
    pub reputation: i32,
    pub safety_rating: f32,
    pub bonding_tier: u8,
    pub certifications: BTreeSet<MachineKind>,
    pub fleet: Vec<OwnedMachine>,
    pub used_market: Vec<UsedListing>,
    pub rentals: Vec<ActiveRental>,
    pub crew: Vec<CrewMember>,
    pub applicants: Vec<CrewMember>,
    pub loans: Vec<Loan>,
    pub yard: YardUpgrades,
    pub weather_forecast: Vec<WeatherKind>,
    pub bid_board: Vec<ContractOffer>,
    pub active_contract: Option<ActiveContract>,
    pub completed_jobs: u32,
    pub total_earned: i64,
    pub next_id: u64,
}

impl CareerState {
    /// Initializes a Day 1 contracting firm with starting cash, a starter Skid Steer,
    /// Skid Steer certification, 3-day weather forecast, used market, applicants, and bids.
    pub fn new(company_name: impl Into<String>) -> Self {
        let raw_name = company_name.into();
        let name = if raw_name.trim().is_empty() {
            "Summit Earthworks".to_string()
        } else {
            raw_name.trim().to_string()
        };

        let mut certifications = BTreeSet::new();
        certifications.insert(MachineKind::SkidSteer);

        let starter_skid = OwnedMachine {
            id: 1,
            kind: MachineKind::SkidSteer,
            name: "SKD-01 Yard Mule".to_string(),
            condition_pct: 92.0,
            fuel_pct: 100.0,
            hours: 120.0,
            is_used: true,
            attachments: Vec::new(),
            assigned_crew_id: None,
        };

        let mut state = Self {
            company_name: name,
            day: 1,
            cash: STARTING_CASH,
            reputation: 0,
            safety_rating: 100.0,
            bonding_tier: 1,
            certifications,
            fleet: vec![starter_skid],
            used_market: Vec::new(),
            rentals: Vec::new(),
            crew: Vec::new(),
            applicants: Vec::new(),
            loans: Vec::new(),
            yard: YardUpgrades::default(),
            weather_forecast: vec![
                WeatherKind::Clear,
                WeatherKind::Overcast,
                WeatherKind::LightRain,
            ],
            bid_board: Vec::new(),
            active_contract: None,
            completed_jobs: 0,
            total_earned: 0,
            next_id: 2,
        };

        state.refresh_daily_markets();
        state
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn seed_for_day(&self) -> u64 {
        (self.day as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (self.bonding_tier as u64).wrapping_shl(16)
            ^ (self.completed_jobs as u64).wrapping_shl(24)
            ^ 0x243F_6A88_85A3_08D3
    }

    fn refresh_daily_markets(&mut self) {
        let seed = self.seed_for_day();
        self.bid_board =
            generate_offers(self.bonding_tier, self.yard.dispatch_office, self.day, seed);
        self.used_market = generate_used_market(self.bonding_tier, self.day, seed);
        self.applicants = generate_applicants(self.bonding_tier, self.day, seed, &mut self.next_id);
    }

    /// Purchases a new machine (`used_idx == None`) or a specific used lot entry (`used_idx == Some(idx)`).
    pub fn buy_machine(
        &mut self,
        kind: MachineKind,
        used_idx: Option<usize>,
    ) -> Result<u64, String> {
        if let Some(idx) = used_idx {
            if idx >= self.used_market.len() {
                return Err("Used equipment listing no longer exists.".to_string());
            }
            if self.used_market[idx].kind != kind {
                return Err(format!(
                    "Listing {} is a {}, not a {}.",
                    idx + 1,
                    self.used_market[idx].kind.label(),
                    kind.label()
                ));
            }
            let price = self.used_market[idx].price;
            if self.cash < price {
                return Err(format!(
                    "Insufficient cash: need ${price}, have ${}.",
                    self.cash
                ));
            }
            let listing = self.used_market.remove(idx);
            self.cash -= price;
            let id = self.alloc_id();
            self.fleet.push(OwnedMachine {
                id,
                kind: listing.kind,
                name: format!("{}-{:02}", listing.kind.short_code(), id),
                condition_pct: listing.condition_pct,
                fuel_pct: 65.0,
                hours: listing.hours,
                is_used: true,
                attachments: listing.attachments,
                assigned_crew_id: None,
            });
            Ok(id)
        } else {
            let price = spec(kind).new_price;
            if self.cash < price {
                return Err(format!(
                    "Insufficient cash: new {} costs ${price}, have ${}.",
                    kind.label(),
                    self.cash
                ));
            }
            self.cash -= price;
            let id = self.alloc_id();
            self.fleet.push(OwnedMachine {
                id,
                kind,
                name: format!("{}-{:02}", kind.short_code(), id),
                condition_pct: 100.0,
                fuel_pct: 100.0,
                hours: 0.0,
                is_used: false,
                attachments: Vec::new(),
                assigned_crew_id: None,
            });
            Ok(id)
        }
    }

    /// Rents a machine of `kind`, charging the initial daily rate up front.
    pub fn rent_machine(&mut self, kind: MachineKind) -> Result<u64, String> {
        let daily_rate = spec(kind).daily_rent;
        if self.cash < daily_rate {
            return Err(format!(
                "Insufficient cash for daily rental of {} (${daily_rate}/day).",
                kind.label()
            ));
        }
        self.cash -= daily_rate;
        let id = self.alloc_id();
        self.rentals.push(ActiveRental {
            id,
            kind,
            daily_rate,
            days_rented: 1,
            fuel_pct: 100.0,
        });
        Ok(id)
    }

    /// Returns an active rental early to stop accruing daily rental fees.
    pub fn return_rental(&mut self, rental_id: u64) -> Result<(), String> {
        let Some(pos) = self.rentals.iter().position(|r| r.id == rental_id) else {
            return Err(format!("Active rental #{rental_id} not found."));
        };
        if self.active_contract.as_ref().is_some_and(|c| {
            c.machines_dispatched
                .iter()
                .any(|m| m.id == rental_id as usize)
        }) {
            return Err(
                "Cannot return a rental machine while it is dispatched on an active contract."
                    .to_string(),
            );
        }
        self.rentals.remove(pos);
        Ok(())
    }

    /// Computes resale value and sells owned machine `id`.
    pub fn sell_machine(&mut self, id: u64) -> Result<i64, String> {
        if self
            .active_contract
            .as_ref()
            .is_some_and(|c| c.machines_dispatched.iter().any(|m| m.id == id as usize))
        {
            return Err(
                "Cannot sell a machine currently dispatched to an active contract.".to_string(),
            );
        }
        let Some(idx) = self.fleet.iter().position(|m| m.id == id) else {
            return Err(format!("Fleet machine #{id} not found."));
        };
        let machine = self.fleet.remove(idx);
        let value = resale_value(&machine);
        self.cash += value;
        Ok(value)
    }

    /// Refuels owned or rented machine `id` to 100%, discounted by `yard.fuel_depot`.
    pub fn refuel_machine(&mut self, id: u64) -> Result<i64, String> {
        let discount = self.yard.fuel_discount_mult();
        if let Some(machine) = self.fleet.iter_mut().find(|m| m.id == id) {
            if machine.fuel_pct >= 99.9 {
                machine.fuel_pct = 100.0;
                return Ok(0);
            }
            let cap = spec(machine.kind).fuel_capacity_gal;
            let gal_needed = ((100.0 - machine.fuel_pct).max(0.0) / 100.0) * cap;
            let cost = ((gal_needed * FUEL_PRICE_PER_GAL * discount).ceil() as i64).max(1);
            if self.cash < cost {
                return Err(format!("Insufficient cash to refuel: need ${cost}."));
            }
            self.cash -= cost;
            machine.fuel_pct = 100.0;
            return Ok(cost);
        }

        if let Some(rental) = self.rentals.iter_mut().find(|r| r.id == id) {
            if rental.fuel_pct >= 99.9 {
                rental.fuel_pct = 100.0;
                return Ok(0);
            }
            let cap = spec(rental.kind).fuel_capacity_gal;
            let gal_needed = ((100.0 - rental.fuel_pct).max(0.0) / 100.0) * cap;
            let cost = ((gal_needed * FUEL_PRICE_PER_GAL * discount).ceil() as i64).max(1);
            if self.cash < cost {
                return Err(format!("Insufficient cash to refuel: need ${cost}."));
            }
            self.cash -= cost;
            rental.fuel_pct = 100.0;
            return Ok(cost);
        }

        Err(format!("Machine #{id} not found in fleet or rentals."))
    }

    /// Repairs owned machine `id` to 100% condition, discounted by `yard.maintenance_bay`.
    pub fn repair_machine(&mut self, id: u64) -> Result<i64, String> {
        let discount = self.yard.repair_discount_mult();
        let Some(machine) = self.fleet.iter_mut().find(|m| m.id == id) else {
            return Err(format!("Fleet machine #{id} not found."));
        };
        if machine.condition_pct >= 99.9 {
            machine.condition_pct = 100.0;
            return Ok(0);
        }
        let missing_frac = ((100.0 - machine.condition_pct) / 100.0).clamp(0.0, 1.0);
        let new_price = spec(machine.kind).new_price as f32;
        let cost = ((missing_frac * new_price * 0.18 * discount).ceil() as i64).max(50);
        if self.cash < cost {
            return Err(format!("Insufficient cash for repairs: need ${cost}."));
        }
        self.cash -= cost;
        machine.condition_pct = 100.0;
        Ok(cost)
    }

    /// Purchases and mounts compatible attachment `att` onto owned machine `machine_id`.
    pub fn buy_attachment(&mut self, machine_id: u64, att: AttachmentKind) -> Result<i64, String> {
        let Some(machine) = self.fleet.iter_mut().find(|m| m.id == machine_id) else {
            return Err(format!("Fleet machine #{machine_id} not found."));
        };
        if att.machine() != machine.kind {
            return Err(format!(
                "{} is for {}, not {}.",
                att.label(),
                att.machine().label(),
                machine.kind.label()
            ));
        }
        if machine.attachments.contains(&att) {
            return Err(format!(
                "{} is already installed on {}.",
                att.label(),
                machine.name
            ));
        }
        let cost = att.price();
        if self.cash < cost {
            return Err(format!(
                "Insufficient cash for {}: need ${cost}.",
                att.label()
            ));
        }
        self.cash -= cost;
        machine.attachments.push(att);
        Ok(cost)
    }

    /// Hires an applicant by index from `applicants` onto the active payroll.
    pub fn hire_crew(&mut self, applicant_idx: usize) -> Result<u32, String> {
        if applicant_idx >= self.applicants.len() {
            return Err("Applicant listing not found.".to_string());
        }
        let max_crew = 6 + self.yard.dispatch_office.min(3) as usize * 2;
        if self.crew.len() >= max_crew {
            return Err(format!(
                "Crew roster is full ({max_crew} operators). Upgrade Dispatch Office or release an operator."
            ));
        }
        let mut member = self.applicants.remove(applicant_idx);
        member.assigned_phase_idx = None;
        member.fatigue_pct = 0.0;
        let id = member.id;
        self.crew.push(member);
        Ok(id)
    }

    /// Fires a hired operator from `crew` and clears any machine/phase assignment.
    pub fn fire_crew(&mut self, crew_id: u32) -> Result<(), String> {
        let Some(pos) = self.crew.iter().position(|c| c.id == crew_id) else {
            return Err(format!("Crew member #{crew_id} not found."));
        };
        let removed = self.crew.remove(pos);
        for machine in &mut self.fleet {
            if machine.assigned_crew_id == Some(crew_id) {
                machine.assigned_crew_id = None;
            }
        }
        if let Some(phase) = removed.assigned_phase_idx.and_then(|phase_idx| {
            self.active_contract
                .as_mut()
                .and_then(|c| c.site.phases.get_mut(phase_idx))
                .filter(|p| p.assigned_crew_id == Some(crew_id))
        }) {
            phase.assigned_crew_id = None;
        }
        Ok(())
    }

    /// Assigns hired operator `crew_id` to work phase `phase_idx` on the active contract.
    pub fn assign_crew_to_phase(&mut self, crew_id: u32, phase_idx: usize) -> Result<(), String> {
        let Some(crew_pos) = self.crew.iter().position(|c| c.id == crew_id) else {
            return Err(format!("Crew member #{crew_id} not found."));
        };
        let Some(contract) = self.active_contract.as_mut() else {
            return Err("No active contract to assign crew to.".to_string());
        };
        if phase_idx >= contract.site.phases.len() {
            return Err(format!("Work phase index {phase_idx} out of range."));
        }
        if contract.site.phases[phase_idx].completed {
            return Err("That work phase is already completed.".to_string());
        }

        // Clear any previous phase assignment on this crew member.
        if let Some(old_phase) = self.crew[crew_pos]
            .assigned_phase_idx
            .and_then(|old_idx| contract.site.phases.get_mut(old_idx))
            .filter(|p| p.assigned_crew_id == Some(crew_id))
        {
            old_phase.assigned_crew_id = None;
        }

        // Clear any other crew member previously assigned to `phase_idx`.
        for c in &mut self.crew {
            if c.id != crew_id && c.assigned_phase_idx == Some(phase_idx) {
                c.assigned_phase_idx = None;
            }
        }

        self.crew[crew_pos].assigned_phase_idx = Some(phase_idx);
        contract.site.phases[phase_idx].assigned_crew_id = Some(crew_id);
        Ok(())
    }

    /// Clears phase assignment for `crew_id`.
    pub fn unassign_crew(&mut self, crew_id: u32) -> Result<(), String> {
        let Some(member) = self.crew.iter_mut().find(|c| c.id == crew_id) else {
            return Err(format!("Crew member #{crew_id} not found."));
        };
        if let Some(phase) = member.assigned_phase_idx.take().and_then(|phase_idx| {
            self.active_contract
                .as_mut()
                .and_then(|c| c.site.phases.get_mut(phase_idx))
                .filter(|p| p.assigned_crew_id == Some(crew_id))
        }) {
            phase.assigned_crew_id = None;
        }
        Ok(())
    }

    /// Borrows `amount` as a new business loan within the current bonding credit limit.
    pub fn take_loan(&mut self, amount: i64) -> Result<u64, String> {
        if amount <= 0 {
            return Err("Loan amount must be positive.".to_string());
        }
        if self.loans.len() >= 3 {
            return Err("Maximum of 3 concurrent loans reached.".to_string());
        }
        let tier = self.bonding_tier.clamp(1, 5) as i64;
        let max_debt = 50_000 * tier * tier;
        let current_debt: i64 = self.loans.iter().map(|l| l.balance).sum();
        if current_debt + amount > max_debt {
            return Err(format!(
                "Loan exceeds Tier {tier} credit limit (${max_debt} max total debt, ${current_debt} current)."
            ));
        }

        let id = self.alloc_id();
        let daily_interest_bps = (40_u32)
            .saturating_sub(self.bonding_tier as u32 * 4)
            .max(15);
        let daily_payment = (amount / 10).max(250);
        self.cash += amount;
        self.loans.push(Loan {
            id,
            principal: amount,
            balance: amount,
            daily_interest_bps,
            daily_payment,
        });
        Ok(id)
    }

    /// Pays `amount` (clamped to remaining balance) toward loan at `loan_idx`.
    pub fn repay_loan(&mut self, loan_idx: usize, amount: i64) -> Result<i64, String> {
        if loan_idx >= self.loans.len() {
            return Err("Loan entry not found.".to_string());
        }
        if amount <= 0 {
            return Err("Repayment amount must be positive.".to_string());
        }
        let pay = amount.min(self.loans[loan_idx].balance);
        if self.cash < pay {
            return Err(format!("Insufficient cash to repay ${pay}."));
        }
        self.cash -= pay;
        self.loans[loan_idx].balance -= pay;
        if self.loans[loan_idx].balance == 0 {
            self.loans.remove(loan_idx);
        }
        Ok(pay)
    }

    /// Upgrades yard facility `kind` by one level (max level 3).
    pub fn upgrade_yard(&mut self, kind: YardFacility) -> Result<i64, String> {
        let Some(cost) = self.yard.upgrade_cost(kind) else {
            return Err(format!("{} is already at maximum level 3.", kind.label()));
        };
        if self.cash < cost {
            return Err(format!(
                "Insufficient cash to upgrade {}: need ${cost}.",
                kind.label()
            ));
        }
        self.cash -= cost;
        match kind {
            YardFacility::FuelDepot => self.yard.fuel_depot += 1,
            YardFacility::MaintenanceBay => self.yard.maintenance_bay += 1,
            YardFacility::DispatchOffice => {
                self.yard.dispatch_office += 1;
                let desired = self.yard.bid_board_slots();
                if self.bid_board.len() < desired {
                    let seed = self.seed_for_day() ^ 0xA5A5_5A5A;
                    let extra = generate_offers(
                        self.bonding_tier,
                        self.yard.dispatch_office,
                        self.day,
                        seed,
                    );
                    for offer in extra {
                        if self.bid_board.len() >= desired {
                            break;
                        }
                        if !self.bid_board.iter().any(|b| b.id == offer.id) {
                            self.bid_board.push(offer);
                        }
                    }
                }
            }
            YardFacility::MaterialStockpile => self.yard.material_stockpile += 1,
        }
        Ok(cost)
    }

    /// Returns requirements to upgrade to the next bonding tier, or `None` at Tier 5.
    pub fn next_bond_requirement(&self) -> Option<BondRequirement> {
        match self.bonding_tier {
            1 => Some(BondRequirement {
                next_tier: 2,
                cost: 12_000,
                min_reputation: 15,
                min_safety: 50.0,
                min_completed_jobs: 1,
            }),
            2 => Some(BondRequirement {
                next_tier: 3,
                cost: 35_000,
                min_reputation: 35,
                min_safety: 60.0,
                min_completed_jobs: 3,
            }),
            3 => Some(BondRequirement {
                next_tier: 4,
                cost: 85_000,
                min_reputation: 65,
                min_safety: 70.0,
                min_completed_jobs: 6,
            }),
            4 => Some(BondRequirement {
                next_tier: 5,
                cost: 180_000,
                min_reputation: 100,
                min_safety: 75.0,
                min_completed_jobs: 10,
            }),
            _ => None,
        }
    }

    /// Upgrades company bonding tier (`1..=5`), unlocking higher-tier contract bids.
    pub fn upgrade_bond(&mut self) -> Result<i64, String> {
        let Some(req) = self.next_bond_requirement() else {
            return Err("Already at maximum Bonding Tier 5.".to_string());
        };
        if self.completed_jobs < req.min_completed_jobs {
            return Err(format!(
                "Tier {} bonding requires {} completed jobs (currently {}).",
                req.next_tier, req.min_completed_jobs, self.completed_jobs
            ));
        }
        if self.reputation < req.min_reputation {
            return Err(format!(
                "Tier {} bonding requires reputation {} (currently {}).",
                req.next_tier, req.min_reputation, self.reputation
            ));
        }
        if self.safety_rating < req.min_safety {
            return Err(format!(
                "Tier {} bonding requires safety rating {:.0}% (currently {:.0}%).",
                req.next_tier, req.min_safety, self.safety_rating
            ));
        }
        if self.cash < req.cost {
            return Err(format!(
                "Insufficient cash for Tier {} bonding fee (${}).",
                req.next_tier, req.cost
            ));
        }

        self.cash -= req.cost;
        self.bonding_tier = req.next_tier;
        let seed = self.seed_for_day();
        self.bid_board =
            generate_offers(self.bonding_tier, self.yard.dispatch_office, self.day, seed);
        Ok(req.cost)
    }

    /// Records a machine certification license earned via Certification Exam.
    pub fn grant_certification(&mut self, kind: MachineKind) {
        self.certifications.insert(kind);
    }

    /// Pays the licensing fee to certify on `kind` directly from the career office.
    pub fn certify_machine(&mut self, kind: MachineKind) -> Result<i64, String> {
        if self.certifications.contains(&kind) {
            return Ok(0);
        }
        let fee = spec(kind).certification_fee;
        if self.cash < fee {
            return Err(format!(
                "Insufficient cash for {} certification (${fee}).",
                kind.label()
            ));
        }
        self.cash -= fee;
        self.certifications.insert(kind);
        Ok(fee)
    }

    /// Submits a bid for bid-board entry `offer_idx`. If won, sets `active_contract`,
    /// generates its `SiteWorld`, and dispatches matching owned/rented fleet machines.
    pub fn place_bid(
        &mut self,
        offer_idx: usize,
        strategy: BidStrategy,
        haul: HaulOption,
    ) -> Result<BidOutcome, String> {
        if self.active_contract.is_some() {
            return Err("Finish or settle your active contract before bidding again.".to_string());
        }
        if offer_idx >= self.bid_board.len() {
            return Err("Contract offer not found on bid board.".to_string());
        }
        let offer = &self.bid_board[offer_idx];
        if self.bonding_tier < offer.spec.tier {
            return Err(format!(
                "Contract requires Bonding Tier {} (currently Tier {}).",
                offer.spec.tier, self.bonding_tier
            ));
        }

        // Verify certifications and equipment availability (owned or rented).
        for &req_kind in &offer.spec.required_machines {
            if !self.certifications.contains(&req_kind) {
                return Err(format!(
                    "Missing {} certification. Pass its certification exam first.",
                    req_kind.label()
                ));
            }
            let has_owned = self
                .fleet
                .iter()
                .any(|m| m.kind == req_kind && m.condition_pct > 5.0);
            let has_rental = self.rentals.iter().any(|r| r.kind == req_kind);
            if !has_owned && !has_rental {
                return Err(format!(
                    "Missing required equipment: {}. Buy or rent one before bidding.",
                    req_kind.label()
                ));
            }
        }

        let delivery_cost = match haul {
            HaulOption::SelfHaul => 0,
            HaulOption::PaidDelivery => ((offer.delivery_fee as f32)
                * self.yard.material_cost_discount_mult())
            .round() as i64,
        };
        if self.cash < delivery_cost {
            return Err(format!(
                "Insufficient cash for paid delivery mobilization (${delivery_cost})."
            ));
        }

        // Evaluate competitive win probability deterministically.
        let rep_bonus = (self.reputation as f32 / 120.0).clamp(0.0, 0.30);
        let safety_bonus = ((self.safety_rating - 70.0) / 100.0).clamp(-0.20, 0.15);
        let dispatch_bonus = self.yard.bid_edge_bonus();
        let win_score = 0.60 + strategy.win_bonus() + rep_bonus + safety_bonus + dispatch_bonus;

        let offer = self.bid_board.remove(offer_idx);
        if win_score < offer.competition {
            return Ok(BidOutcome::Outbid);
        }

        self.cash -= delivery_cost;
        let weather = self
            .weather_forecast
            .first()
            .copied()
            .unwrap_or(offer.weather_hint);
        let site = build_site_for_contract(&offer.spec, weather, haul);
        let spawns = spawn_positions_for_site(&site, &offer.spec.required_machines);

        let mut machines_dispatched = Vec::with_capacity(offer.spec.required_machines.len());
        let mut used_owned_ids = BTreeSet::new();
        let mut used_rental_ids = BTreeSet::new();

        for (i, (&kind, pos)) in offer.spec.required_machines.iter().zip(spawns).enumerate() {
            if let Some(owned) = self
                .fleet
                .iter()
                .filter(|m| {
                    m.kind == kind && m.condition_pct > 5.0 && !used_owned_ids.contains(&m.id)
                })
                .max_by(|a, b| a.condition_pct.total_cmp(&b.condition_pct))
            {
                used_owned_ids.insert(owned.id);
                let mut ms = MachineState::for_kind(owned.id as usize, &owned.name, kind, pos);
                ms.fuel_pct = owned.fuel_pct;
                ms.condition_pct = owned.condition_pct;
                ms.attachments = owned.attachments.clone();
                if haul == HaulOption::SelfHaul {
                    ms.fuel_pct = (ms.fuel_pct - 4.0).max(10.0);
                }
                machines_dispatched.push(ms);
            } else if let Some(rental) = self
                .rentals
                .iter()
                .find(|r| r.kind == kind && !used_rental_ids.contains(&r.id))
            {
                used_rental_ids.insert(rental.id);
                let mut ms = MachineState::for_kind(
                    rental.id as usize,
                    format!("Rental {} {}", kind.short_code(), i + 1),
                    kind,
                    pos,
                );
                ms.fuel_pct = rental.fuel_pct;
                machines_dispatched.push(ms);
            } else if let Some(owned) = self
                .fleet
                .iter()
                .find(|m| m.kind == kind && m.condition_pct > 5.0)
            {
                let mut ms = MachineState::for_kind(owned.id as usize, &owned.name, kind, pos);
                ms.fuel_pct = owned.fuel_pct;
                ms.condition_pct = owned.condition_pct;
                ms.attachments = owned.attachments.clone();
                machines_dispatched.push(ms);
            }
        }

        let stockpile_bonus = 1.0 + self.yard.material_stockpile.min(3) as f32 * 0.03;
        let awarded_payout =
            ((offer.spec.base_payout as f32) * strategy.payout_multiplier() * stockpile_bonus)
                .round() as i64;
        let deadline_day = self.day + offer.spec.duration_days;

        self.active_contract = Some(ActiveContract {
            offer,
            haul_option: haul,
            site,
            accepted_day: self.day,
            deadline_day,
            awarded_payout,
            machines_dispatched,
        });

        Ok(BidOutcome::Won)
    }

    /// Finalizes the active contract with `report`, updating cash, reputation, safety rating,
    /// completed jobs, crew assignments, rentals, and clearing `active_contract`.
    pub fn complete_active_contract(&mut self, report: &InspectionReport) -> Result<i64, String> {
        self.settle_active_contract(report, false)
    }

    /// Applies fines and reputation penalties for a [`InspectionGrade::Failed`] inspection
    /// while retaining `active_contract` so the site can be reworked.
    pub fn rework_active_contract(&mut self, report: &InspectionReport) -> Result<i64, String> {
        if report.grade != InspectionGrade::Failed {
            return Err("Rework is only available when site inspection fails.".to_string());
        }
        self.settle_active_contract(report, true)
    }

    fn settle_active_contract(
        &mut self,
        report: &InspectionReport,
        keep_for_rework: bool,
    ) -> Result<i64, String> {
        let Some(contract) = self.active_contract.as_ref() else {
            return Err("No active contract to complete.".to_string());
        };

        let overdue_days = self.day.saturating_sub(contract.deadline_day) as i64;
        let overdue_penalty = if overdue_days > 0 && report.final_payout > 0 {
            (overdue_days * (report.base_payout / 10)).min(report.final_payout / 2)
        } else {
            0
        };
        let net_payout = report.final_payout - overdue_penalty;

        let shift_hours = (contract.site.elapsed_s as f32 / 3600.0).max(0.5);
        for ms in &contract.machines_dispatched {
            if let Some(owned) = self.fleet.iter_mut().find(|o| o.id as usize == ms.id) {
                owned.fuel_pct = ms.fuel_pct;
                owned.condition_pct = ms.condition_pct;
                owned.hours += shift_hours;
            } else if let Some(rental) = self.rentals.iter_mut().find(|r| r.id as usize == ms.id) {
                rental.fuel_pct = ms.fuel_pct;
            }
        }

        self.cash += net_payout;
        if net_payout > 0 {
            self.total_earned += net_payout;
        }
        self.reputation = (self.reputation + report.reputation_delta).max(0);
        if report.safety_score >= 99.0 {
            self.safety_rating = (self.safety_rating + 2.0).min(100.0);
        } else {
            self.safety_rating =
                (self.safety_rating * 0.70 + report.safety_score * 0.30).clamp(0.0, 100.0);
        }

        if !keep_for_rework {
            if report.grade != InspectionGrade::Failed {
                self.completed_jobs += 1;
            }
            for member in &mut self.crew {
                member.assigned_phase_idx = None;
            }
            self.rentals.clear();
            self.active_contract = None;
        }

        Ok(net_payout)
    }

    /// Advances the calendar by 1 day: pays wages, charges rentals and loans, advances AI crew
    /// on assigned work phases, shifts the 3-day weather forecast, and refreshes markets.
    pub fn advance_day(&mut self) -> Vec<String> {
        self.day += 1;
        let mut lines = vec![format!("Day {} morning dispatch:", self.day)];

        // 1. Advance AI crew progress on assigned phases & pay daily wages.
        let mut total_wages = 0_i64;
        for member in &mut self.crew {
            total_wages += member.daily_wage;
            let assigned = member.assigned_phase_idx;
            if let (Some(phase_idx), Some(contract)) = (assigned, self.active_contract.as_mut()) {
                let active_idx = contract.site.active_phase_idx;
                let phase_valid = phase_idx < contract.site.phases.len()
                    && !contract.site.phases[phase_idx].completed;
                if phase_valid {
                    let is_primary = phase_idx == active_idx;
                    let fatigue_mult = if member.fatigue_pct >= 75.0 { 0.5 } else { 1.0 };
                    let delta = (member.skill as f32) * 0.20 * fatigue_mult;
                    let phase_label = contract.site.phases[phase_idx].label.clone();
                    let new_prog =
                        advance_phase_progress(&mut contract.site, phase_idx, delta, is_primary);

                    member.fatigue_pct = (member.fatigue_pct + 25.0).min(100.0);
                    member.xp += 25;
                    let level_threshold = 100 * member.skill as u32;
                    if member.skill < 5 && member.xp >= level_threshold {
                        member.xp -= level_threshold;
                        member.skill += 1;
                        member.daily_wage += 60;
                        lines.push(format!(
                            "{} advanced to skill level {}.",
                            member.name, member.skill
                        ));
                    }

                    let completed_now = contract.site.phases[phase_idx].completed;
                    if completed_now {
                        member.assigned_phase_idx = None;
                        contract.site.phases[phase_idx].assigned_crew_id = None;
                        lines.push(format!("{} completed phase: {}.", member.name, phase_label));
                    } else {
                        lines.push(format!(
                            "{} progressed {} to {:.0}%.",
                            member.name,
                            phase_label,
                            (new_prog * 100.0).round()
                        ));
                    }
                } else {
                    member.assigned_phase_idx = None;
                    member.fatigue_pct = (member.fatigue_pct - 25.0).max(0.0);
                }
            } else {
                member.fatigue_pct = (member.fatigue_pct - 25.0).max(0.0);
            }
        }
        if total_wages > 0 {
            self.cash -= total_wages;
            lines.push(format!("Paid crew wages: ${total_wages}."));
        }

        // 2. Accrue daily rental charges.
        let mut total_rent = 0_i64;
        for rental in &mut self.rentals {
            rental.days_rented += 1;
            total_rent += rental.daily_rate;
        }
        if total_rent > 0 {
            self.cash -= total_rent;
            lines.push(format!("Accrued equipment rentals: ${total_rent}."));
        }

        // 3. Accrue loan interest and deduct daily amortization payments.
        let mut total_loan_paid = 0_i64;
        for loan in &mut self.loans {
            let interest = (loan.balance * loan.daily_interest_bps as i64) / 10_000;
            loan.balance += interest;
            let pay = loan.daily_payment.min(loan.balance);
            self.cash -= pay;
            loan.balance -= pay;
            total_loan_paid += pay;
        }
        self.loans.retain(|l| l.balance > 0);
        if total_loan_paid > 0 {
            lines.push(format!("Paid daily loan installments: ${total_loan_paid}."));
        }

        // 4. Advance 3-day rolling weather forecast.
        if !self.weather_forecast.is_empty() {
            self.weather_forecast.remove(0);
        }
        let seed = self.seed_for_day();
        while self.weather_forecast.len() < 3 {
            let idx = ((seed as usize) + self.weather_forecast.len() * 7 + self.day as usize)
                % ALL_WEATHER.len();
            self.weather_forecast.push(ALL_WEATHER[idx]);
        }
        let today_weather = self
            .weather_forecast
            .first()
            .copied()
            .unwrap_or(WeatherKind::Clear);
        if let Some(contract) = self.active_contract.as_mut() {
            contract.site.weather = today_weather;
            contract.site.wind_mps = today_weather.base_wind_mps();
            contract.site.wind_gust_mps = today_weather.base_wind_mps() * 1.25;
            if self.day > contract.deadline_day {
                lines.push(format!(
                    "Warning: {} is {} day(s) past deadline.",
                    contract.offer.spec.title,
                    self.day - contract.deadline_day
                ));
            }
        }
        lines.push(format!("Today's site weather: {}.", today_weather.label()));

        // 5. Refresh bid board, used equipment lot, and crew applicants.
        self.refresh_daily_markets();
        lines.push(format!(
            "Refreshed bid board ({} offers) and used equipment market ({} listings).",
            self.bid_board.len(),
            self.used_market.len()
        ));

        lines
    }
}

fn advance_phase_progress(
    site: &mut SiteWorld,
    phase_idx: usize,
    delta: f32,
    is_active_primary: bool,
) -> f32 {
    let max_cap = if is_active_primary { 0.80 } else { 1.0 };
    let prev = site.phases[phase_idx].progress;
    let target = (prev + delta).clamp(0.0, max_cap);
    if target <= prev {
        return prev;
    }

    let kind = site.phases[phase_idx].kind;
    let mut zone: Vec<usize> = site
        .cells
        .iter()
        .enumerate()
        .filter_map(|(i, c)| if c.work_zone { Some(i) } else { None })
        .collect();
    if zone.is_empty() {
        zone = (0..site.cells.len()).collect();
    }

    let total_cells = zone.len();
    let desired_cells = if target >= 0.999 {
        total_cells
    } else {
        ((target * total_cells as f32).round() as usize).min(total_cells)
    };

    match kind {
        WorkPhaseKind::ClearDebris => {
            for &ci in zone.iter().take(desired_cells) {
                site.cells[ci].debris_tons = 0.0;
            }
        }
        WorkPhaseKind::Excavate => {
            let has_later_grade = site
                .phases
                .iter()
                .skip(phase_idx + 1)
                .any(|p| p.kind == WorkPhaseKind::Grade);
            for &ci in zone.iter().take(desired_cells) {
                let c = &mut site.cells[ci];
                c.elevation_m = if has_later_grade {
                    c.target_elevation_m + 0.08
                } else {
                    c.target_elevation_m
                };
            }
        }
        WorkPhaseKind::HaulMaterial => {
            let trips_target = site.phases[phase_idx].target_trips.max(1);
            let done = ((target * trips_target as f32).round() as u32).min(trips_target);
            site.phases[phase_idx].done_trips = site.phases[phase_idx].done_trips.max(done);
        }
        WorkPhaseKind::Grade => {
            for &ci in zone.iter().take(desired_cells) {
                let c = &mut site.cells[ci];
                c.elevation_m = c.target_elevation_m;
            }
        }
        WorkPhaseKind::Compact => {
            for &ci in zone.iter().take(desired_cells) {
                site.cells[ci].compaction_pct = 96.5;
            }
        }
        WorkPhaseKind::PourConcrete => {
            for &ci in zone.iter().take(desired_cells) {
                let c = &mut site.cells[ci];
                c.concrete_poured_pct = 100.0;
                c.concrete_vibrated_pct = 95.0;
                c.soil = SoilType::Concrete;
            }
        }
        WorkPhaseKind::CraneErect => {
            let total_t = site.crane_targets.len();
            let desired_t = if target >= 0.999 {
                total_t
            } else {
                ((target * total_t as f32).round() as usize).min(total_t)
            };
            for t in site.crane_targets.iter_mut().take(desired_t) {
                t.rigged = false;
                t.placed = true;
            }
        }
    }

    let completed = !is_active_primary && target >= 0.999;
    site.phases[phase_idx].progress = target;
    site.phases[phase_idx].completed = completed;
    target
}

fn resale_value(m: &OwnedMachine) -> i64 {
    let s = spec(m.kind);
    let base = if m.is_used {
        s.used_price as f32
    } else {
        s.new_price as f32 * 0.72
    };
    let cond_factor = (m.condition_pct / 100.0).clamp(0.25, 1.0);
    let hours_factor = 1.0 / (1.0 + m.hours.max(0.0) / 5_000.0);
    let att_bonus: i64 = m.attachments.iter().map(|a| a.price() / 2).sum();
    let floor = (s.used_price * 15) / 100;
    ((base * cond_factor * hours_factor).round() as i64 + att_bonus).max(floor)
}

fn mix_u64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn generate_used_market(bonding_tier: u8, day: u32, seed: u64) -> Vec<UsedListing> {
    let all_kinds = MachineKind::all();
    let eligible: Vec<MachineKind> = all_kinds
        .iter()
        .copied()
        .filter(|k| k.tier() <= (bonding_tier + 1).min(5))
        .collect();
    let count = 4 + (day as usize % 2);
    let mut listings = Vec::with_capacity(count);
    for i in 0..count {
        let r1 = mix_u64(seed ^ (i as u64 * 17 + 3));
        let kind = if i == 0 {
            let tier_matched: Vec<MachineKind> = all_kinds
                .iter()
                .copied()
                .filter(|k| k.tier() <= bonding_tier.clamp(1, 5))
                .collect();
            tier_matched[(r1 as usize) % tier_matched.len()]
        } else {
            eligible[(r1 as usize) % eligible.len()]
        };
        let s = spec(kind);
        let cond = 58.0 + ((r1 >> 8) % 32) as f32;
        let hours = 450.0 + ((r1 >> 16) % 2400) as f32;
        let price_factor = 0.68 + (cond / 100.0) * 0.35;
        let mut attachments = Vec::new();
        if (r1 >> 24).is_multiple_of(3) {
            let atts = AttachmentKind::for_machine(kind);
            if !atts.is_empty() {
                attachments.push(atts[(r1 as usize) % atts.len()]);
            }
        }
        let att_val: i64 = attachments.iter().map(|a| a.price() / 2).sum();
        let price = (((s.used_price as f32 * price_factor) as i64 + att_val) / 100) * 100;
        listings.push(UsedListing {
            kind,
            price,
            condition_pct: cond,
            hours,
            attachments,
        });
    }
    listings
}

fn generate_applicants(
    bonding_tier: u8,
    day: u32,
    seed: u64,
    next_id: &mut u64,
) -> Vec<CrewMember> {
    const NAMES: &[&str] = &[
        "Marcus Vance",
        "Elena Ortiz",
        "Darnell Brooks",
        "Hannah Kowalski",
        "Trevor Lindqvist",
        "Priya Patel",
        "Carlos Mendez",
        "Nadia Okafor",
        "Samira Haddad",
        "Wyatt Mercer",
    ];
    let kinds = MachineKind::all();
    let mut out = Vec::with_capacity(4);
    for i in 0..4 {
        let r = mix_u64(seed ^ ((day as u64) << 12) ^ (i as u64 * 31 + 9));
        let name = NAMES[((r as usize) + i * 3) % NAMES.len()].to_string();
        let specialty = kinds[((r >> 6) as usize + i) % kinds.len()];
        let max_skill = (bonding_tier + 1).clamp(1, 5);
        let skill = 1 + ((r >> 12) as u8 % max_skill);
        let daily_wage = 220 + (skill as i64) * 75;
        let id = (*next_id) as u32;
        *next_id += 1;
        out.push(CrewMember {
            id,
            name,
            specialty,
            skill,
            daily_wage,
            fatigue_pct: 0.0,
            assigned_phase_idx: None,
            xp: 0,
        });
    }
    out
}

/// Loads [`SAVE_FILE`] from `vault` and parses the JSON [`CareerState`].
pub fn load_career(vault: &mut Vault) -> LoadCareerOutcome {
    match vault.read(SAVE_FILE) {
        Opened::Missing => LoadCareerOutcome::Missing,
        Opened::Locked => LoadCareerOutcome::Locked,
        Opened::Tampered(t) => LoadCareerOutcome::Tampered(t.to_string()),
        Opened::Failed(e) => LoadCareerOutcome::Tampered(e.to_string()),
        Opened::Sealed(bytes) | Opened::Plain(bytes) | Opened::Legacy(bytes) => {
            match serde_json::from_slice::<CareerState>(&bytes) {
                Ok(state) => LoadCareerOutcome::Loaded(state),
                Err(e) => LoadCareerOutcome::Tampered(format!("Invalid career JSON: {e}")),
            }
        }
    }
}

/// Serializes `state` as JSON and writes it atomically to [`SAVE_FILE`] in `vault`.
pub fn save_career(vault: &mut Vault, state: &CareerState) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(state).map_err(|e| format!("Serialize error: {e}"))?;
    vault
        .write(SAVE_FILE, &bytes)
        .map_err(|e| format!("Vault write error: {e}"))
}
