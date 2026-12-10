//! Heavy equipment catalog, attachments, and live machine state.

use hearken::Vec3;
use serde::{Deserialize, Serialize};

/// The seven heavy equipment classes modeled in the site simulation.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MachineKind {
    SkidSteer,
    Excavator,
    Dozer,
    DumpTruck,
    ConcreteMixer,
    Compactor,
    Crane,
}

impl MachineKind {
    const ALL: [MachineKind; 7] = [
        MachineKind::SkidSteer,
        MachineKind::Excavator,
        MachineKind::Dozer,
        MachineKind::DumpTruck,
        MachineKind::ConcreteMixer,
        MachineKind::Compactor,
        MachineKind::Crane,
    ];

    /// All machine kinds in catalog order.
    pub fn all() -> &'static [MachineKind] {
        &Self::ALL
    }

    /// Display name for menus and spoken readouts.
    pub fn label(self) -> &'static str {
        match self {
            MachineKind::SkidSteer => "Skid Steer",
            MachineKind::Excavator => "Excavator",
            MachineKind::Dozer => "Bulldozer",
            MachineKind::DumpTruck => "Dump Truck",
            MachineKind::ConcreteMixer => "Concrete Mixer",
            MachineKind::Compactor => "Vibratory Compactor",
            MachineKind::Crane => "Mobile Crane",
        }
    }

    /// Three-letter equipment code.
    pub fn short_code(self) -> &'static str {
        match self {
            MachineKind::SkidSteer => "SKD",
            MachineKind::Excavator => "EXC",
            MachineKind::Dozer => "DOZ",
            MachineKind::DumpTruck => "DMP",
            MachineKind::ConcreteMixer => "MIX",
            MachineKind::Compactor => "CMP",
            MachineKind::Crane => "CRN",
        }
    }

    /// Career progression tier from 1 to 5.
    pub fn tier(self) -> u8 {
        match self {
            MachineKind::SkidSteer => 1,
            MachineKind::Excavator => 2,
            MachineKind::DumpTruck => 2,
            MachineKind::Dozer => 3,
            MachineKind::Compactor => 3,
            MachineKind::ConcreteMixer => 4,
            MachineKind::Crane => 5,
        }
    }
}

/// Machine-specific upgrades and work attachments (3 per machine, 21 total).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AttachmentKind {
    // SkidSteer
    GeneralBucket,
    PalletForks,
    DebrisGrapple,
    // Excavator
    TrenchBucket,
    RockBucket,
    HydraulicThumb,
    // Dozer
    SixWayBlade,
    RipperShanks,
    GpsLaserMast,
    // DumpTruck
    MudTires,
    HighSideBed,
    HeatedAsphaltBed,
    // ConcreteMixer
    ExtendedBoomPump,
    AutoSlumpSensor,
    HighFreqVibrator,
    // Compactor
    PadfootShell,
    DualAmplitudeDrum,
    DensityMeter,
    // Crane
    HeavyCounterweight,
    AntiSwayRigging,
    ExtendedJib,
}

impl AttachmentKind {
    const ALL: [AttachmentKind; 21] = [
        AttachmentKind::GeneralBucket,
        AttachmentKind::PalletForks,
        AttachmentKind::DebrisGrapple,
        AttachmentKind::TrenchBucket,
        AttachmentKind::RockBucket,
        AttachmentKind::HydraulicThumb,
        AttachmentKind::SixWayBlade,
        AttachmentKind::RipperShanks,
        AttachmentKind::GpsLaserMast,
        AttachmentKind::MudTires,
        AttachmentKind::HighSideBed,
        AttachmentKind::HeatedAsphaltBed,
        AttachmentKind::ExtendedBoomPump,
        AttachmentKind::AutoSlumpSensor,
        AttachmentKind::HighFreqVibrator,
        AttachmentKind::PadfootShell,
        AttachmentKind::DualAmplitudeDrum,
        AttachmentKind::DensityMeter,
        AttachmentKind::HeavyCounterweight,
        AttachmentKind::AntiSwayRigging,
        AttachmentKind::ExtendedJib,
    ];

    const SKID_STEER: [AttachmentKind; 3] = [
        AttachmentKind::GeneralBucket,
        AttachmentKind::PalletForks,
        AttachmentKind::DebrisGrapple,
    ];
    const EXCAVATOR: [AttachmentKind; 3] = [
        AttachmentKind::TrenchBucket,
        AttachmentKind::RockBucket,
        AttachmentKind::HydraulicThumb,
    ];
    const DOZER: [AttachmentKind; 3] = [
        AttachmentKind::SixWayBlade,
        AttachmentKind::RipperShanks,
        AttachmentKind::GpsLaserMast,
    ];
    const DUMP_TRUCK: [AttachmentKind; 3] = [
        AttachmentKind::MudTires,
        AttachmentKind::HighSideBed,
        AttachmentKind::HeatedAsphaltBed,
    ];
    const CONCRETE_MIXER: [AttachmentKind; 3] = [
        AttachmentKind::ExtendedBoomPump,
        AttachmentKind::AutoSlumpSensor,
        AttachmentKind::HighFreqVibrator,
    ];
    const COMPACTOR: [AttachmentKind; 3] = [
        AttachmentKind::PadfootShell,
        AttachmentKind::DualAmplitudeDrum,
        AttachmentKind::DensityMeter,
    ];
    const CRANE: [AttachmentKind; 3] = [
        AttachmentKind::HeavyCounterweight,
        AttachmentKind::AntiSwayRigging,
        AttachmentKind::ExtendedJib,
    ];

    /// All 21 attachments.
    pub fn all() -> &'static [AttachmentKind] {
        &Self::ALL
    }

    /// Returns the three attachments compatible with `kind`.
    pub fn for_machine(kind: MachineKind) -> &'static [AttachmentKind] {
        match kind {
            MachineKind::SkidSteer => &Self::SKID_STEER,
            MachineKind::Excavator => &Self::EXCAVATOR,
            MachineKind::Dozer => &Self::DOZER,
            MachineKind::DumpTruck => &Self::DUMP_TRUCK,
            MachineKind::ConcreteMixer => &Self::CONCRETE_MIXER,
            MachineKind::Compactor => &Self::COMPACTOR,
            MachineKind::Crane => &Self::CRANE,
        }
    }

    /// Which machine class mounts this attachment.
    pub fn machine(self) -> MachineKind {
        match self {
            AttachmentKind::GeneralBucket
            | AttachmentKind::PalletForks
            | AttachmentKind::DebrisGrapple => MachineKind::SkidSteer,
            AttachmentKind::TrenchBucket
            | AttachmentKind::RockBucket
            | AttachmentKind::HydraulicThumb => MachineKind::Excavator,
            AttachmentKind::SixWayBlade
            | AttachmentKind::RipperShanks
            | AttachmentKind::GpsLaserMast => MachineKind::Dozer,
            AttachmentKind::MudTires
            | AttachmentKind::HighSideBed
            | AttachmentKind::HeatedAsphaltBed => MachineKind::DumpTruck,
            AttachmentKind::ExtendedBoomPump
            | AttachmentKind::AutoSlumpSensor
            | AttachmentKind::HighFreqVibrator => MachineKind::ConcreteMixer,
            AttachmentKind::PadfootShell
            | AttachmentKind::DualAmplitudeDrum
            | AttachmentKind::DensityMeter => MachineKind::Compactor,
            AttachmentKind::HeavyCounterweight
            | AttachmentKind::AntiSwayRigging
            | AttachmentKind::ExtendedJib => MachineKind::Crane,
        }
    }

    /// Display label.
    pub fn label(self) -> &'static str {
        match self {
            AttachmentKind::GeneralBucket => "General Purpose Bucket",
            AttachmentKind::PalletForks => "Heavy Pallet Forks",
            AttachmentKind::DebrisGrapple => "Hydra Debris Grapple",
            AttachmentKind::TrenchBucket => "Narrow Trench Bucket",
            AttachmentKind::RockBucket => "Carbide Rock Bucket",
            AttachmentKind::HydraulicThumb => "Hydraulic Thumb Clamp",
            AttachmentKind::SixWayBlade => "Six-Way PAT Blade",
            AttachmentKind::RipperShanks => "Multi-Shank Rear Ripper",
            AttachmentKind::GpsLaserMast => "GPS Laser Grade Mast",
            AttachmentKind::MudTires => "Deep-Lug Mud Tires",
            AttachmentKind::HighSideBed => "High-Side Haul Bed",
            AttachmentKind::HeatedAsphaltBed => "Insulated Heated Bed",
            AttachmentKind::ExtendedBoomPump => "Extended Boom Pump",
            AttachmentKind::AutoSlumpSensor => "Automated Slump Sensor",
            AttachmentKind::HighFreqVibrator => "High-Frequency Vibrator",
            AttachmentKind::PadfootShell => "Padfoot Drum Shell",
            AttachmentKind::DualAmplitudeDrum => "Dual-Amplitude Eccentric",
            AttachmentKind::DensityMeter => "Nuclear Density Meter",
            AttachmentKind::HeavyCounterweight => "Heavy Ballast Counterweight",
            AttachmentKind::AntiSwayRigging => "Active Anti-Sway Rigging",
            AttachmentKind::ExtendedJib => "Telescopic Extended Jib",
        }
    }

    /// Purchase price in USD.
    pub fn price(self) -> i64 {
        match self {
            AttachmentKind::GeneralBucket => 2_200,
            AttachmentKind::PalletForks => 1_800,
            AttachmentKind::DebrisGrapple => 4_200,
            AttachmentKind::TrenchBucket => 3_600,
            AttachmentKind::RockBucket => 6_500,
            AttachmentKind::HydraulicThumb => 5_400,
            AttachmentKind::SixWayBlade => 9_800,
            AttachmentKind::RipperShanks => 8_200,
            AttachmentKind::GpsLaserMast => 14_500,
            AttachmentKind::MudTires => 5_500,
            AttachmentKind::HighSideBed => 7_800,
            AttachmentKind::HeatedAsphaltBed => 11_000,
            AttachmentKind::ExtendedBoomPump => 18_500,
            AttachmentKind::AutoSlumpSensor => 6_800,
            AttachmentKind::HighFreqVibrator => 5_900,
            AttachmentKind::PadfootShell => 7_400,
            AttachmentKind::DualAmplitudeDrum => 9_200,
            AttachmentKind::DensityMeter => 6_200,
            AttachmentKind::HeavyCounterweight => 24_000,
            AttachmentKind::AntiSwayRigging => 19_500,
            AttachmentKind::ExtendedJib => 28_000,
        }
    }

    /// Technical description of the attachment effect.
    pub fn description(self) -> &'static str {
        match self {
            AttachmentKind::GeneralBucket => {
                "Increases loose material bucket capacity and grading throughput on a skid steer."
            }
            AttachmentKind::PalletForks => {
                "Balances palletized site supplies and bundles on the lift arms."
            }
            AttachmentKind::DebrisGrapple => {
                "Clamps bulky brush, timber, and demolition debris for rapid site clearing."
            }
            AttachmentKind::TrenchBucket => {
                "Speeds narrow utility and footing trench excavation."
            }
            AttachmentKind::RockBucket => {
                "Reinforced teeth cut through bedrock and compacted clay without extra wear."
            }
            AttachmentKind::HydraulicThumb => {
                "Secures boulders and pipe segments against the excavator bucket."
            }
            AttachmentKind::SixWayBlade => {
                "Adds faster cut-to-fill blade response and slope trim efficiency."
            }
            AttachmentKind::RipperShanks => {
                "Breaks hardpan clay and weathered rock ahead of bulk blade cuts."
            }
            AttachmentKind::GpsLaserMast => {
                "Widens target grade lock tolerance to plus or minus 6 cm with automatic micro-trim."
            }
            AttachmentKind::MudTires => {
                "Deep tread lugs improve traction through saturated topsoil and mud."
            }
            AttachmentKind::HighSideBed => {
                "Expands dump bed payload capacity from 18 to 24 tons per trip."
            }
            AttachmentKind::HeatedAsphaltBed => {
                "Retains mix temperature in cold or wet weather during long haul runs."
            }
            AttachmentKind::ExtendedBoomPump => {
                "Extends concrete placement reach from the rear chute out to 10 meters."
            }
            AttachmentKind::AutoSlumpSensor => {
                "Extends concrete slump holding window when the mixer drum idles."
            }
            AttachmentKind::HighFreqVibrator => {
                "Consolidates poured concrete forms faster to target density."
            }
            AttachmentKind::PadfootShell => {
                "Concentrates compactive effort in cohesive clay and deep trench backfill."
            }
            AttachmentKind::DualAmplitudeDrum => {
                "Increases high-mode compaction rate per pass on granular subgrades."
            }
            AttachmentKind::DensityMeter => {
                "Provides continuous real-time Proctor compaction density telemetry."
            }
            AttachmentKind::HeavyCounterweight => {
                "Increases crane load moment capacity at extended trolley radii."
            }
            AttachmentKind::AntiSwayRigging => {
                "Applies strong cable damping to suppress pendulum swing in high wind gusts."
            }
            AttachmentKind::ExtendedJib => {
                "Extends maximum crane trolley working radius from 24 meters to 34 meters."
            }
        }
    }
}

/// Static machine catalog specification.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MachineSpec {
    pub kind: MachineKind,
    pub label: &'static str,
    pub tier: u8,
    pub new_price: i64,
    pub used_price: i64,
    pub daily_rent: i64,
    pub certification_fee: i64,
    pub fuel_capacity_gal: f32,
    pub burn_rate_gph: f32,
    pub max_speed_mps: f32,
    pub work_capacity: f32,
    pub description: &'static str,
}

/// Looks up catalog specifications for a machine kind.
pub fn spec(kind: MachineKind) -> MachineSpec {
    match kind {
        MachineKind::SkidSteer => MachineSpec {
            kind,
            label: kind.label(),
            tier: kind.tier(),
            new_price: 48_000,
            used_price: 28_000,
            daily_rent: 450,
            certification_fee: 500,
            fuel_capacity_gal: 25.0,
            burn_rate_gph: 4.5,
            max_speed_mps: 5.5,
            work_capacity: 1.5,
            description: "Compact wheeled loader with zero-turn skid steering and lift arms for clearing debris and loose material.",
        },
        MachineKind::Excavator => MachineSpec {
            kind,
            label: kind.label(),
            tier: kind.tier(),
            new_price: 145_000,
            used_price: 88_000,
            daily_rent: 1_100,
            certification_fee: 1_200,
            fuel_capacity_gal: 85.0,
            burn_rate_gph: 11.0,
            max_speed_mps: 2.2,
            work_capacity: 3.0,
            description: "Tracked hydraulic excavator with 360-degree slewing cab, articulating boom, stick, and bucket.",
        },
        MachineKind::Dozer => MachineSpec {
            kind,
            label: kind.label(),
            tier: kind.tier(),
            new_price: 195_000,
            used_price: 118_000,
            daily_rent: 1_450,
            certification_fee: 1_500,
            fuel_capacity_gal: 110.0,
            burn_rate_gph: 14.5,
            max_speed_mps: 3.4,
            work_capacity: 4.5,
            description: "Tracked bulldozer with adjustable blade height and tilt for cut-to-fill earthwork and finish grading.",
        },
        MachineKind::DumpTruck => MachineSpec {
            kind,
            label: kind.label(),
            tier: kind.tier(),
            new_price: 125_000,
            used_price: 74_000,
            daily_rent: 950,
            certification_fee: 1_000,
            fuel_capacity_gal: 100.0,
            burn_rate_gph: 12.5,
            max_speed_mps: 13.5,
            work_capacity: 18.0,
            description: "Multi-gear haul truck with locking differentials and hydraulic tipping dump bed.",
        },
        MachineKind::ConcreteMixer => MachineSpec {
            kind,
            label: kind.label(),
            tier: kind.tier(),
            new_price: 215_000,
            used_price: 132_000,
            daily_rent: 1_650,
            certification_fee: 1_800,
            fuel_capacity_gal: 95.0,
            burn_rate_gph: 11.5,
            max_speed_mps: 11.0,
            work_capacity: 10.0,
            description: "Transit concrete mixer with variable drum speed, swinging discharge chute, pour valve, and vibrator.",
        },
        MachineKind::Compactor => MachineSpec {
            kind,
            label: kind.label(),
            tier: kind.tier(),
            new_price: 115_000,
            used_price: 68_000,
            daily_rent: 900,
            certification_fee: 1_100,
            fuel_capacity_gal: 65.0,
            burn_rate_gph: 8.5,
            max_speed_mps: 4.8,
            work_capacity: 10.0,
            description: "Single-drum vibratory soil compactor with selectable low and high amplitude modes.",
        },
        MachineKind::Crane => MachineSpec {
            kind,
            label: kind.label(),
            tier: kind.tier(),
            new_price: 420_000,
            used_price: 265_000,
            daily_rent: 3_200,
            certification_fee: 3_500,
            fuel_capacity_gal: 140.0,
            burn_rate_gph: 15.0,
            max_speed_mps: 3.0,
            work_capacity: 35.0,
            description: "Mobile crane with deployable outriggers, 360-degree slewing jib, trolley, hook winch, and LMI limiter.",
        },
    }
}

/// Runtime mechanical and positional state for a single machine on site.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MachineState {
    pub id: usize,
    pub name: String,
    pub kind: MachineKind,
    pub pos: Vec3,
    pub heading_deg: f32,
    pub speed_mps: f32,
    pub gear: i8,
    pub diff_lock: bool,
    pub throttle: f32,
    pub fuel_pct: f32,
    pub condition_pct: f32,
    pub rpm: f32,
    pub hydraulic_load: f32,
    pub payload: f32,
    pub max_payload: f32,
    pub axis_primary: f32,
    pub axis_secondary: f32,
    pub axis_tertiary: f32,
    pub cab_slew_deg: f32,
    pub outriggers_deployed: bool,
    pub rigged_target_id: Option<usize>,
    pub rigged_load_tons: f32,
    pub sway_rad: f32,
    pub sway_vel: f32,
    pub slump_timer_s: f32,
    pub slump_spoiled: bool,
    pub vibrator_on: bool,
    pub attachments: Vec<AttachmentKind>,
    pub odometer_m: f32,
    pub haul_trips_done: u32,
}

impl MachineState {
    /// Creates a ready-to-operate machine state at `spawn_pos` for `kind`.
    pub fn for_kind(
        id: usize,
        name: impl Into<String>,
        kind: MachineKind,
        spawn_pos: Vec3,
    ) -> Self {
        let s = spec(kind);
        let (axis_primary, axis_secondary, payload, slump_timer_s) = match kind {
            MachineKind::SkidSteer => (0.2, 0.0, 0.0, 0.0),
            MachineKind::Excavator => (0.2, 0.5, 0.0, 0.0),
            MachineKind::Dozer => (0.0, 0.0, 0.0, 0.0),
            MachineKind::DumpTruck => (0.0, 0.0, 0.0, 0.0),
            MachineKind::ConcreteMixer => (0.5, 0.5, s.work_capacity, 45.0),
            MachineKind::Compactor => (0.5, 0.0, 0.0, 0.0),
            MachineKind::Crane => (0.5, 0.25, 0.0, 0.0),
        };
        Self {
            id,
            name: name.into(),
            kind,
            pos: spawn_pos,
            heading_deg: 0.0,
            speed_mps: 0.0,
            gear: 1,
            diff_lock: false,
            throttle: 0.0,
            fuel_pct: 100.0,
            condition_pct: 100.0,
            rpm: 750.0,
            hydraulic_load: 0.0,
            payload,
            max_payload: s.work_capacity,
            axis_primary,
            axis_secondary,
            axis_tertiary: 0.0,
            cab_slew_deg: 0.0,
            outriggers_deployed: false,
            rigged_target_id: None,
            rigged_load_tons: 0.0,
            sway_rad: 0.0,
            sway_vel: 0.0,
            slump_timer_s,
            slump_spoiled: false,
            vibrator_on: false,
            attachments: Vec::new(),
            odometer_m: 0.0,
            haul_trips_done: 0,
        }
    }

    /// Returns true if this machine currently carries `attachment`.
    pub fn has_attachment(&self, attachment: AttachmentKind) -> bool {
        self.attachments.contains(&attachment)
    }

    /// Effective maximum payload accounting for mounted attachments.
    pub fn effective_max_payload(&self) -> f32 {
        match self.kind {
            MachineKind::DumpTruck if self.has_attachment(AttachmentKind::HighSideBed) => {
                self.max_payload.max(24.0)
            }
            MachineKind::SkidSteer if self.has_attachment(AttachmentKind::GeneralBucket) => {
                self.max_payload * 1.3
            }
            _ => self.max_payload,
        }
    }

    /// Current working radius in meters when operating as a crane.
    pub fn crane_radius_m(&self) -> f32 {
        let max_radius = if self.has_attachment(AttachmentKind::ExtendedJib) {
            34.0
        } else {
            24.0
        };
        4.0 + self.axis_secondary.clamp(0.0, 1.0) * (max_radius - 4.0)
    }

    /// Current hook elevation above machine base in meters when operating as a crane.
    pub fn crane_hook_height_m(&self) -> f32 {
        self.axis_primary.clamp(0.0, 1.0) * 25.0
    }
}
