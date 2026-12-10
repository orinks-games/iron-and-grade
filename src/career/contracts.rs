//! Curated 5-tier contracts, bid parameters, seeded offer generation, and site layout builders.

use hearken::Vec3;
use serde::{Deserialize, Serialize};

use crate::audio::band::StyleKind;
use crate::audio::soundtrack;
use crate::career::model::CareerState;
use crate::modes::{GameModeKind, SiteSession};
use crate::sim::{
    BuriedUtility, CraneTarget, MachineKind, MachineState, SiteWorld, SoilType, UtilityKind,
    WeatherKind, WorkPhase, WorkPhaseKind,
};

/// Bidding price-versus-probability posture when submitting a contract proposal.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BidStrategy {
    Conservative,
    Standard,
    Aggressive,
}

impl BidStrategy {
    pub const ALL: [BidStrategy; 3] = [
        BidStrategy::Conservative,
        BidStrategy::Standard,
        BidStrategy::Aggressive,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BidStrategy::Conservative => "Conservative (90% price, high odds)",
            BidStrategy::Standard => "Standard (100% price, balanced)",
            BidStrategy::Aggressive => "Aggressive (118% price, competitive risk)",
        }
    }

    pub fn payout_multiplier(self) -> f32 {
        match self {
            BidStrategy::Conservative => 0.90,
            BidStrategy::Standard => 1.00,
            BidStrategy::Aggressive => 1.18,
        }
    }

    pub fn win_bonus(self) -> f32 {
        match self {
            BidStrategy::Conservative => 0.35,
            BidStrategy::Standard => 0.12,
            BidStrategy::Aggressive => -0.18,
        }
    }
}

/// Equipment mobilization method for moving machinery to an awarded job site.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HaulOption {
    SelfHaul,
    PaidDelivery,
}

impl HaulOption {
    pub const ALL: [HaulOption; 2] = [HaulOption::SelfHaul, HaulOption::PaidDelivery];

    pub fn label(self) -> &'static str {
        match self {
            HaulOption::SelfHaul => "Self-haul mobilization",
            HaulOption::PaidDelivery => "Paid lowboy delivery",
        }
    }
}

/// Outcome returned when submitting a bid on a contract offer.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BidOutcome {
    Won,
    Outbid,
}

/// Blueprint for a single sequential work phase inside a contract specification.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PhaseSpec {
    pub kind: WorkPhaseKind,
    pub machine: MachineKind,
    pub label: String,
    pub target_trips: u32,
}

impl PhaseSpec {
    pub fn new(
        kind: WorkPhaseKind,
        machine: MachineKind,
        label: impl Into<String>,
        target_trips: u32,
    ) -> Self {
        Self {
            kind,
            machine,
            label: label.into(),
            target_trips,
        }
    }
}

/// Static specification describing a curated or generated construction contract.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ContractSpec {
    pub id: String,
    pub title: String,
    pub tier: u8,
    pub client: String,
    pub summary: String,
    pub soil: SoilType,
    pub cols: usize,
    pub rows: usize,
    pub cell_size_m: f32,
    pub phases: Vec<PhaseSpec>,
    pub required_machines: Vec<MachineKind>,
    pub utility_count: usize,
    pub crane_targets_count: usize,
    pub structure_count: usize,
    pub base_payout: i64,
    pub deadline_bonus: i64,
    pub late_penalty: i64,
    pub duration_days: u32,
    pub shift_time_limit_s: f64,
}

/// Live bid-board listing derived from a [`ContractSpec`] for the current day.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ContractOffer {
    pub id: u64,
    pub spec: ContractSpec,
    pub listed_day: u32,
    pub competition: f32,
    pub delivery_fee: i64,
    pub weather_hint: WeatherKind,
}

fn dedup_machines(phases: &[PhaseSpec]) -> Vec<MachineKind> {
    let mut out = Vec::new();
    for p in phases {
        if !out.contains(&p.machine) {
            out.push(p.machine);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn make_contract(
    id: &str,
    title: &str,
    tier: u8,
    client: &str,
    summary: &str,
    soil: SoilType,
    cols: usize,
    rows: usize,
    cell_size_m: f32,
    phases: Vec<PhaseSpec>,
    utility_count: usize,
    crane_targets_count: usize,
    structure_count: usize,
    base_payout: i64,
    duration_days: u32,
    shift_time_limit_s: f64,
) -> ContractSpec {
    let required_machines = dedup_machines(&phases);
    let deadline_bonus = (base_payout / 8).max(500);
    let late_penalty = (base_payout / 10).max(400);
    ContractSpec {
        id: id.to_string(),
        title: title.to_string(),
        tier,
        client: client.to_string(),
        summary: summary.to_string(),
        soil,
        cols,
        rows,
        cell_size_m,
        phases,
        required_machines,
        utility_count,
        crane_targets_count,
        structure_count,
        base_payout,
        deadline_bonus,
        late_penalty,
        duration_days,
        shift_time_limit_s,
    }
}

/// Returns the 20 curated construction contracts across Career Tiers 1 through 5 (4 per tier).
pub fn curated_contracts() -> Vec<ContractSpec> {
    vec![
        // Tier 1: Residential
        make_contract(
            "t1_driveway_regrade",
            "Driveway Regrade",
            1,
            "Oakridge Homeowners",
            "Clear loose brush and level a 12-meter gravel driveway apron to drainage grade.",
            SoilType::Gravel,
            8,
            8,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Clear driveway brush and rubble",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Grade,
                    MachineKind::SkidSteer,
                    "Level gravel driveway apron",
                    0,
                ),
            ],
            0,
            0,
            1,
            5_200,
            2,
            240.0,
        ),
        make_contract(
            "t1_utility_trench",
            "Residential Utility Trench",
            1,
            "Cedar Valley Water Co.",
            "Excavate a service trench beside marked 811 gas and electric corridors.",
            SoilType::Topsoil,
            9,
            8,
            4.0,
            vec![PhaseSpec::new(
                WorkPhaseKind::Excavate,
                MachineKind::Excavator,
                "Dig 0.7m service line trench",
                0,
            )],
            2,
            0,
            1,
            7_400,
            2,
            260.0,
        ),
        make_contract(
            "t1_septic_pad",
            "Septic Pad & Backfill",
            1,
            "Maple Creek Builders",
            "Excavate the septic tank bed, dump spoil, and clean up the residential pad.",
            SoilType::Clay,
            9,
            9,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate septic tank pocket",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Clear stone and root spoil from pad",
                    0,
                ),
            ],
            1,
            0,
            1,
            8_800,
            3,
            300.0,
        ),
        make_contract(
            "t1_storm_cleanup",
            "Backyard Storm Cleanup",
            1,
            "Willow Estates HOA",
            "Remove fallen timber and storm debris across a residential yard.",
            SoilType::Topsoil,
            8,
            8,
            4.0,
            vec![PhaseSpec::new(
                WorkPhaseKind::ClearDebris,
                MachineKind::SkidSteer,
                "Scoop and dump yard storm debris",
                0,
            )],
            1,
            0,
            1,
            4_600,
            2,
            210.0,
        ),
        // Tier 2: Municipal
        make_contract(
            "t2_strip_mall_compaction",
            "Strip-Mall Parking Compaction",
            2,
            "Redwood Retail Group",
            "Fine-grade the aggregate subbase and compact parking stalls to 95% Proctor density.",
            SoilType::Gravel,
            10,
            10,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Cut and fill parking subbase",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact parking lanes to 95% Proctor",
                    0,
                ),
            ],
            1,
            0,
            2,
            14_500,
            3,
            330.0,
        ),
        make_contract(
            "t2_culvert_drainage",
            "Culvert & Drainage Replacement",
            2,
            "County Public Works",
            "Excavate the washed culvert channel, haul riprap fill, and compact the shoulder.",
            SoilType::Clay,
            11,
            10,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Cut drainage culvert channel",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul crushed stone backfill",
                    2,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact culvert shoulder backfill",
                    0,
                ),
            ],
            2,
            0,
            1,
            18_200,
            3,
            380.0,
        ),
        make_contract(
            "t2_house_foundation",
            "House Foundation & Pour",
            2,
            "Northside Homes",
            "Dig the perimeter foundation pocket and place vibrated concrete footings.",
            SoilType::Clay,
            10,
            10,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate foundation stem pocket",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour and vibrate foundation concrete",
                    0,
                ),
            ],
            2,
            0,
            2,
            21_000,
            4,
            390.0,
        ),
        make_contract(
            "t2_arterial_patching",
            "Arterial Road Patching",
            2,
            "City Streets Department",
            "Clear broken asphalt slabs, haul base gravel, and compact lane patches.",
            SoilType::Asphalt,
            12,
            9,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Clear broken pavement rubble",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul hot-patch aggregate base",
                    2,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact arterial patch lifts",
                    0,
                ),
            ],
            2,
            0,
            2,
            16_800,
            3,
            360.0,
        ),
        // Tier 3: Commercial
        make_contract(
            "t3_harbor_warehouse",
            "Harbor Warehouse Slab & Steel",
            3,
            "Pacific Logistics Terminal",
            "Grade and compact the bay pad, pour the warehouse slab, and erect roof trusses.",
            SoilType::Gravel,
            12,
            12,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Grade warehouse bay subbase",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact floor pad to spec",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour and vibrate slab bays",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::CraneErect,
                    MachineKind::Crane,
                    "Set warehouse roof steel beams",
                    0,
                ),
            ],
            2,
            2,
            3,
            44_000,
            5,
            540.0,
        ),
        make_contract(
            "t3_grocery_plaza",
            "Grocery Plaza Earthwork",
            3,
            "FreshMart Development",
            "Clear lot debris, cut utility trenches, haul excess spoil, and grade/compact pad.",
            SoilType::Topsoil,
            13,
            12,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Strip brush and demolition spoil",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Cut plaza detention basin",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul excavated spoil off site",
                    3,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Laser-grade commercial building pad",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact commercial pad",
                    0,
                ),
            ],
            3,
            0,
            2,
            39_500,
            5,
            560.0,
        ),
        make_contract(
            "t3_fire_station",
            "Fire Station Apparatus Pour",
            3,
            "Metro Fire Authority",
            "Excavate deep utility pits, compact gravel subbase, and pour thick apparatus slabs.",
            SoilType::Clay,
            12,
            11,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate apparatus service pit",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact bay subbase",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour high-strength apparatus floor",
                    0,
                ),
            ],
            3,
            0,
            3,
            36_000,
            4,
            480.0,
        ),
        make_contract(
            "t3_loading_dock",
            "Industrial Loading Dock",
            3,
            "Ironworks Freight Corp.",
            "Clear yard scrap, dig recessed dock wells, haul gravel fill, and pour dock aprons.",
            SoilType::Gravel,
            12,
            12,
            4.0,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Clear dock staging scrap",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate recessed truck wells",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul structural base fill",
                    3,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour and consolidate dock aprons",
                    0,
                ),
            ],
            2,
            0,
            3,
            41_500,
            5,
            520.0,
        ),
        // Tier 4: Heavy Civil
        make_contract(
            "t4_river_bridge",
            "River Bridge Abutment & Girder Hoist",
            4,
            "State DOT Bridge Division",
            "Excavate bridge abutments, pour concrete caps, and hoist steel girders into span bearings.",
            SoilType::Bedrock,
            14,
            14,
            4.2,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate bedrock abutment key",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour reinforced abutment caps",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::CraneErect,
                    MachineKind::Crane,
                    "Hoist bridge girders onto bearings",
                    0,
                ),
            ],
            3,
            3,
            4,
            82_000,
            6,
            660.0,
        ),
        make_contract(
            "t4_overpass_embankment",
            "Highway Overpass Embankment",
            4,
            "Regional Turnpike Authority",
            "Haul engineered fill, build approach embankment grades, and compact heavy structural lifts.",
            SoilType::Clay,
            15,
            13,
            4.2,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul structural embankment fill",
                    4,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Shape overpass approach ramp",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact embankment lifts to 95%",
                    0,
                ),
            ],
            3,
            0,
            3,
            74_000,
            6,
            620.0,
        ),
        make_contract(
            "t4_retaining_wall",
            "Hillside Retaining Wall",
            4,
            "Cascade Civil Works",
            "Cut the hillside toe bench, haul drainage stone, pour footing, and set precast panels.",
            SoilType::Bedrock,
            14,
            14,
            4.2,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Bench hillside toe trench",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul drain rock backfill",
                    3,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour retaining wall footing",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::CraneErect,
                    MachineKind::Crane,
                    "Set precast retaining panels",
                    0,
                ),
            ],
            3,
            3,
            4,
            88_500,
            6,
            690.0,
        ),
        make_contract(
            "t4_interstate_corridor",
            "Interstate Resurfacing Corridor",
            4,
            "Federal Highway District",
            "Clear milled pavement spoil, haul aggregate base, fine-grade crown, and compact lanes.",
            SoilType::Asphalt,
            16,
            12,
            4.2,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Clear milled asphalt windrows",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul crushed aggregate base",
                    4,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Finish-grade highway subbase crown",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact highway corridor base",
                    0,
                ),
            ],
            3,
            0,
            3,
            79_000,
            6,
            640.0,
        ),
        // Tier 5: Megaprojects
        make_contract(
            "t5_highrise_tower",
            "High-Rise Tower Core & Erection",
            5,
            "Apex Skyline Partners",
            "Excavate deep mat pocket, pour core concrete, and hoist structural steel columns.",
            SoilType::Bedrock,
            16,
            16,
            4.5,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate tower core mat pocket",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour high-density mat core",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::CraneErect,
                    MachineKind::Crane,
                    "Erect tower core steel frames",
                    0,
                ),
            ],
            4,
            4,
            5,
            165_000,
            8,
            840.0,
        ),
        make_contract(
            "t5_suspension_bridge",
            "Suspension Bridge Deck & Steel",
            5,
            "Harbor Crossing Commission",
            "Haul structural ballast, pour bridge deck panels, and hoist suspension deck trusses.",
            SoilType::Concrete,
            17,
            15,
            4.5,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul deck approach aggregate",
                    5,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour bridge deck approach slab",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::CraneErect,
                    MachineKind::Crane,
                    "Hoist suspension deck sections",
                    0,
                ),
            ],
            3,
            4,
            5,
            180_000,
            8,
            880.0,
        ),
        make_contract(
            "t5_airport_runway",
            "Airport Runway Rebuild",
            5,
            "International Aviation Authority",
            "Clear demolished slab chunks, laser-grade runway crown, compact subbase, and pour concrete.",
            SoilType::Gravel,
            18,
            14,
            4.5,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Clear demolished runway concrete",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Precision-grade runway subbase",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact heavy-aircraft subbase",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::PourConcrete,
                    MachineKind::ConcreteMixer,
                    "Pour and vibrate runway slab",
                    0,
                ),
            ],
            4,
            0,
            4,
            195_000,
            9,
            920.0,
        ),
        make_contract(
            "t5_stadium_bowl",
            "Municipal Stadium Bowl Excavation",
            5,
            "Metro Civic Authority",
            "Clear site spoil, excavate stadium bowl, haul fill, grade, compact, and set seating bents.",
            SoilType::Clay,
            18,
            16,
            4.5,
            vec![
                PhaseSpec::new(
                    WorkPhaseKind::ClearDebris,
                    MachineKind::SkidSteer,
                    "Clear stadium demolition debris",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Excavate,
                    MachineKind::Excavator,
                    "Excavate lower stadium bowl",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::HaulMaterial,
                    MachineKind::DumpTruck,
                    "Haul stadium cut spoil",
                    6,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Grade,
                    MachineKind::Dozer,
                    "Grade playing field subbase",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::Compact,
                    MachineKind::Compactor,
                    "Compact field base lifts",
                    0,
                ),
                PhaseSpec::new(
                    WorkPhaseKind::CraneErect,
                    MachineKind::Crane,
                    "Set precast seating bents",
                    0,
                ),
            ],
            4,
            4,
            5,
            235_000,
            10,
            1080.0,
        ),
    ]
}

/// Finds a curated contract specification by its `id`.
pub fn contract_by_id(id: &str) -> Option<ContractSpec> {
    curated_contracts().into_iter().find(|c| c.id == id)
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub(crate) const ALL_WEATHER: [WeatherKind; 6] = [
    WeatherKind::Clear,
    WeatherKind::Overcast,
    WeatherKind::LightRain,
    WeatherKind::HeavyRain,
    WeatherKind::HighWind,
    WeatherKind::Fog,
];

/// Deterministically generates bid-board contract offers up to `tier` scaled by `dispatch_level`.
pub fn generate_offers(tier: u8, dispatch_level: u8, day: u32, seed: u64) -> Vec<ContractOffer> {
    let max_tier = tier.clamp(1, 5);
    let slots = 4 + (dispatch_level.min(3) as usize) * 2;
    let all = curated_contracts();
    let eligible: Vec<ContractSpec> = all.into_iter().filter(|c| c.tier <= max_tier).collect();
    let mut current_tier_specs: Vec<ContractSpec> = eligible
        .iter()
        .filter(|c| c.tier == max_tier)
        .cloned()
        .collect();
    if current_tier_specs.is_empty() {
        current_tier_specs = eligible.clone();
    }

    let mut rng = seed
        ^ (day as u64).wrapping_mul(0x517C_C1B7_2722_0A95)
        ^ ((max_tier as u64) << 32)
        ^ ((dispatch_level as u64) << 40);

    // Deterministic Fisher-Yates shuffle on current-tier and lower-tier pools so
    // Tier 1 Day 1 always surfaces all 4 Tier 1 jobs without duplicates.
    for i in (1..current_tier_specs.len()).rev() {
        let j = (splitmix64(&mut rng) as usize) % (i + 1);
        current_tier_specs.swap(i, j);
    }
    let mut lower_specs: Vec<ContractSpec> = eligible
        .iter()
        .filter(|c| c.tier < max_tier)
        .cloned()
        .collect();
    for i in (1..lower_specs.len()).rev() {
        let j = (splitmix64(&mut rng) as usize) % (i + 1);
        lower_specs.swap(i, j);
    }

    let mut offers = Vec::with_capacity(slots);
    for idx in 0..slots {
        let mut spec =
            if lower_specs.is_empty() || idx.is_multiple_of(2) || idx / 2 >= lower_specs.len() {
                current_tier_specs
                    [(idx / if lower_specs.is_empty() { 1 } else { 2 }) % current_tier_specs.len()]
                .clone()
            } else {
                lower_specs[(idx / 2) % lower_specs.len()].clone()
            };

        let payout_var = (splitmix64(&mut rng) % 17) as i64; // 92..=108%
        let pct = 92 + payout_var;
        spec.base_payout = ((spec.base_payout * pct) / 100 / 100) * 100;
        spec.deadline_bonus = (spec.base_payout / 8).max(500);
        spec.late_penalty = (spec.base_payout / 10).max(400);

        let comp_raw = (splitmix64(&mut rng) % 65) as f32 / 100.0; // 0.20..=0.84
        let competition = (0.20 + comp_raw).clamp(0.20, 0.85);
        let delivery_fee = 400 * spec.tier as i64;
        let weather_hint = ALL_WEATHER[(splitmix64(&mut rng) as usize) % ALL_WEATHER.len()];

        offers.push(ContractOffer {
            id: (day as u64) * 100 + idx as u64 + 1,
            spec,
            listed_day: day,
            competition,
            delivery_fee,
            weather_hint,
        });
    }

    offers
}

/// Builds a playable [`SiteWorld`] with terrain targets, buried 811 utilities, crane lifts, and structures.
pub fn build_site_for_contract(
    spec: &ContractSpec,
    weather: WeatherKind,
    _haul: HaulOption,
) -> SiteWorld {
    let cols = spec.cols.max(8);
    let rows = spec.rows.max(8);
    let cell_size = spec.cell_size_m.max(3.5);
    let mut world = SiteWorld::new(cols, rows, cell_size);
    world.weather = weather;
    world.wind_mps = weather.base_wind_mps();
    world.wind_gust_mps = weather.base_wind_mps() * 1.25;
    world.deadline_s = Some(spec.shift_time_limit_s);

    let width = cols as f32 * cell_size;
    let height = rows as f32 * cell_size;
    world.refuel_pos = Vec3::new(3.0, 3.0, 0.0);
    world.stockpile_pos = Vec3::new((width * 0.20).max(6.0), (height * 0.22).max(6.0), 0.0);
    world.dump_pos = Vec3::new(
        (width * 0.82).min(width - 4.0),
        (height * 0.22).max(6.0),
        0.0,
    );
    world.haul_gate_pos = Vec3::new((width * 0.86).min(width - 3.5), height * 0.52, 0.0);

    let has_clear = spec
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::ClearDebris);
    let has_excavate = spec
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::Excavate);
    let has_grade = spec.phases.iter().any(|p| p.kind == WorkPhaseKind::Grade);
    let has_compact = spec.phases.iter().any(|p| p.kind == WorkPhaseKind::Compact);
    let has_concrete = spec
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::PourConcrete);
    let skid_only_grade = spec
        .phases
        .iter()
        .any(|p| p.kind == WorkPhaseKind::Grade && p.machine == MachineKind::SkidSteer);

    let zone_c0 = 2usize.min(cols.saturating_sub(3));
    let zone_c1 = (cols.saturating_sub(3)).min(zone_c0 + 4);
    let zone_r0 = 2usize.min(rows.saturating_sub(3));
    let zone_r1 = (rows.saturating_sub(3)).min(zone_r0 + 3);

    for r in 0..rows {
        for c in 0..cols {
            let idx = r * cols + c;
            let cell = &mut world.cells[idx];
            cell.soil = if c == 0 || r == 0 || r == rows - 1 {
                SoilType::Gravel
            } else {
                spec.soil
            };
            let in_zone = (zone_c0..=zone_c1).contains(&c) && (zone_r0..=zone_r1).contains(&r);
            if in_zone {
                cell.work_zone = true;
                if has_clear {
                    cell.debris_tons = 1.1 + ((c + r) % 3) as f32 * 0.3;
                }
                if has_excavate {
                    cell.elevation_m = 0.55 + ((c + r) % 2) as f32 * 0.15;
                    cell.target_elevation_m = 0.0;
                } else if has_grade && skid_only_grade {
                    cell.soil = SoilType::Gravel;
                    cell.elevation_m = 0.16;
                    cell.target_elevation_m = 0.0;
                } else if has_grade {
                    cell.elevation_m = if (c + r).is_multiple_of(2) {
                        0.36
                    } else {
                        0.24
                    };
                    cell.target_elevation_m = 0.0;
                }
                if has_compact {
                    cell.compaction_pct = 66.0 + ((c + r) % 3) as f32 * 2.5;
                }
                if has_concrete {
                    cell.concrete_poured_pct = 0.0;
                    cell.concrete_vibrated_pct = 0.0;
                }
            }
        }
    }

    // Place buried 811 utilities along corridors adjacent to the work zone.
    let util_kinds = [UtilityKind::Gas, UtilityKind::Electric, UtilityKind::Water];
    for u_idx in 0..spec.utility_count {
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

    // Place crane targets around a central crane pad so every target is safely within rated radius.
    if spec.crane_targets_count > 0 {
        let pad = Vec3::new(width * 0.50, height * 0.55, 0.0);
        let labels = [
            "Steel Girder",
            "Precast Roof Bent",
            "Mechanical Skid",
            "Tower Core Column",
        ];
        for i in 0..spec.crane_targets_count {
            let pickup_angle = (i as f32 * 55.0 + 25.0).to_radians();
            let place_angle = (i as f32 * 55.0 + 135.0).to_radians();
            let radius = 10.5 + (i % 2) as f32 * 2.5;
            let pickup = Vec3::new(
                (pad.x + pickup_angle.sin() * radius).clamp(3.0, width - 3.0),
                (pad.y + pickup_angle.cos() * radius).clamp(3.0, height - 3.0),
                0.0,
            );
            let place = Vec3::new(
                (pad.x + place_angle.sin() * radius).clamp(3.0, width - 3.0),
                (pad.y + place_angle.cos() * radius).clamp(3.0, height - 3.0),
                0.0,
            );
            let weight_tons = (6.0 + i as f32 * 1.5).min(11.0);
            world.crane_targets.push(CraneTarget {
                id: i + 1,
                label: labels[i % labels.len()].to_string(),
                pickup,
                place,
                weight_tons,
                rigged: false,
                placed: false,
            });
        }
    }

    // Add perimeter buildings/pillars for acoustic occlusion without blocking lanes.
    for s_idx in 0..spec.structure_count {
        let sx = match s_idx % 3 {
            0 => width * 0.14,
            1 => width * 0.86,
            _ => width * 0.50,
        };
        let sy = if s_idx < 2 {
            height * 0.84
        } else {
            height * 0.14
        };
        world.structures.push((Vec3::new(sx, sy, 0.0), 1.8));
    }

    world.phases = spec
        .phases
        .iter()
        .map(|p| WorkPhase {
            kind: p.kind,
            label: p.label.clone(),
            required_machine: p.machine,
            progress: 0.0,
            completed: false,
            assigned_crew_id: None,
            target_trips: p.target_trips,
            done_trips: 0,
        })
        .collect();

    world.recompute_phase_progress();
    world
}

/// Computes non-overlapping spawn positions inside `world` bounds for each machine kind.
pub fn spawn_positions_for_site(world: &SiteWorld, kinds: &[MachineKind]) -> Vec<Vec3> {
    let width = world.cols as f32 * world.cell_size_m;
    let height = world.rows as f32 * world.cell_size_m;
    let max_x = (width - 2.5).max(3.0);
    let max_y = (height - 2.5).max(3.0);

    let mut positions = Vec::with_capacity(kinds.len());
    for (idx, &kind) in kinds.iter().enumerate() {
        let pos = match kind {
            MachineKind::Crane if !world.crane_targets.is_empty() => Vec3::new(
                (width * 0.50).clamp(3.0, max_x),
                (height * 0.55).clamp(3.0, max_y),
                0.0,
            ),
            MachineKind::DumpTruck => Vec3::new(
                (world.stockpile_pos.x + 2.5).clamp(2.5, max_x),
                world.stockpile_pos.y.clamp(2.5, max_y),
                0.0,
            ),
            _ => {
                let x = (4.0 + idx as f32 * 4.2).clamp(2.5, max_x);
                let y = 4.0_f32.clamp(2.5, max_y);
                Vec3::new(x, y, 0.0)
            }
        };
        positions.push(pos);
    }
    positions
}

/// Builds a playable Career [`SiteSession`] from `state.active_contract`.
pub fn build_career_session(state: &CareerState) -> Result<SiteSession, String> {
    let contract = state
        .active_contract
        .as_ref()
        .ok_or_else(|| "No active career contract is currently awarded.".to_string())?;
    let tier = contract.offer.spec.tier;
    let style_kind = if tier >= 3 {
        StyleKind::HeavyIron
    } else {
        StyleKind::SteadyGrade
    };

    let machines = if contract.machines_dispatched.is_empty() {
        let kinds = &contract.offer.spec.required_machines;
        let spawns = spawn_positions_for_site(&contract.site, kinds);
        kinds
            .iter()
            .zip(spawns)
            .enumerate()
            .map(|(i, (&kind, pos))| {
                MachineState::for_kind(i + 1, format!("{} {}", kind.short_code(), i + 1), kind, pos)
            })
            .collect()
    } else {
        contract.machines_dispatched.clone()
    };

    let active_machine_idx = contract
        .site
        .active_phase()
        .and_then(|p| machines.iter().position(|m| m.kind == p.required_machine))
        .unwrap_or(0);

    Ok(SiteSession {
        mode: GameModeKind::Career,
        title: contract.offer.spec.title.clone(),
        briefing: format!(
            "{} — {}. Deadline day {} ({} days remaining).",
            contract.offer.spec.client,
            contract.offer.spec.summary,
            contract.deadline_day,
            contract.deadline_day.saturating_sub(state.day)
        ),
        style_kind,
        music_key: soundtrack::key_for_tier(tier),
        site: contract.site.clone(),
        machines,
        active_machine_idx,
        base_payout: contract.awarded_payout,
        bonus: contract.offer.spec.deadline_bonus,
        penalty: contract.offer.spec.late_penalty,
        career_contract_id: Some(contract.offer.id),
        cert_machine: None,
        cert_lesson_steps: Vec::new(),
        emergency_id: None,
        unlimited_resources: false,
        time_limit_s: contract.site.deadline_s,
    })
}

/// Syncs site progress and machine fuel/condition from a Career [`SiteSession`] back into [`CareerState`].
pub fn sync_career_session(state: &mut CareerState, session: &SiteSession) -> Result<(), String> {
    if session.mode != GameModeKind::Career {
        return Err("Session is not a Career shift.".to_string());
    }
    let contract = state
        .active_contract
        .as_mut()
        .ok_or_else(|| "No active career contract to sync.".to_string())?;
    contract.site = session.site.clone();
    contract.machines_dispatched = session.machines.clone();

    for m in &session.machines {
        if let Some(owned) = state.fleet.iter_mut().find(|o| o.id as usize == m.id) {
            owned.fuel_pct = m.fuel_pct;
            owned.condition_pct = m.condition_pct;
        } else if let Some(rental) = state.rentals.iter_mut().find(|r| r.id as usize == m.id) {
            rental.fuel_pct = m.fuel_pct;
        }
    }
    Ok(())
}
