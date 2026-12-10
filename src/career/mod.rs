//! Contractor career progression, fleet economy, crew roster, contracts, and save vault.

pub mod contracts;
pub mod model;

pub use contracts::{
    build_career_session, build_site_for_contract, contract_by_id, curated_contracts,
    generate_offers, spawn_positions_for_site, sync_career_session, BidOutcome, BidStrategy,
    ContractOffer, ContractSpec, HaulOption, PhaseSpec,
};
pub use model::{
    load_career, save_career, ActiveContract, ActiveRental, BondRequirement, CareerState,
    CrewMember, LoadCareerOutcome, Loan, OwnedMachine, UsedListing, YardFacility, YardUpgrades,
    SAVE_FILE,
};
