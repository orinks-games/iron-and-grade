//! Job-site simulation, equipment catalog, unit conversion, physics, and inspections.

pub mod inspection;
pub mod machines;
pub mod physics;
pub mod site;
pub mod units;

pub use inspection::{inspect_site, InspectionGrade, InspectionReport};
pub use machines::{spec, AttachmentKind, MachineKind, MachineSpec, MachineState};
pub use physics::{step_machine, ControlInput, GaugeReadings, SimEvent};
pub use site::{
    BuriedUtility, CraneTarget, SiteCell, SiteWorld, SoilType, UtilityKind, WeatherKind, WorkPhase,
    WorkPhaseKind,
};
pub use units::{
    fmt_angle, fmt_clock_bearing, fmt_depth, fmt_distance, fmt_fuel, fmt_money, fmt_speed,
    fmt_volume, fmt_weight, fmt_wind,
};
