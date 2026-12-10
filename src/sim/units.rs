//! Measurement conversions and text formatting helpers for site readouts.

use crate::UnitSystem;

pub const METERS_TO_FEET: f32 = 3.280_84;
pub const METERS_TO_INCHES: f32 = 39.370_08;
pub const CUBIC_METERS_TO_CUBIC_YARDS: f32 = 1.307_951;
pub const TONNES_TO_SHORT_TONS: f32 = 1.102_311;
pub const MPS_TO_MPH: f32 = 2.236_936;
pub const MPS_TO_KMH: f32 = 3.6;
pub const GALLONS_TO_LITERS: f32 = 3.785_412;

const CLOCK_BEARINGS: [&str; 12] = [
    "12 o'clock",
    "1 o'clock",
    "2 o'clock",
    "3 o'clock",
    "4 o'clock",
    "5 o'clock",
    "6 o'clock",
    "7 o'clock",
    "8 o'clock",
    "9 o'clock",
    "10 o'clock",
    "11 o'clock",
];

fn sanitize(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

fn clean_zero(value: f32, eps: f32) -> f32 {
    if value.abs() < eps {
        0.0
    } else {
        value
    }
}

/// Formats a horizontal or span distance given in meters.
pub fn fmt_distance(meters: f32, units: UnitSystem) -> String {
    let meters = sanitize(meters);
    match units {
        UnitSystem::Imperial => {
            let feet = meters * METERS_TO_FEET;
            if feet.abs() < 0.04 {
                "0 ft".to_string()
            } else if feet.abs() < 1.0 {
                let inches = clean_zero((feet * 12.0).round(), 0.5);
                format!("{inches:.0} in")
            } else if feet.abs() < 100.0 {
                let feet = clean_zero(feet, 0.05);
                format!("{feet:.1} ft")
            } else {
                format!("{:.0} ft", feet.round())
            }
        }
        UnitSystem::Metric => {
            if meters.abs() < 0.005 {
                "0 m".to_string()
            } else if meters.abs() < 1.0 {
                let cm = clean_zero((meters * 100.0).round(), 0.5);
                format!("{cm:.0} cm")
            } else if meters.abs() < 100.0 {
                let meters = clean_zero(meters, 0.05);
                format!("{meters:.1} m")
            } else {
                format!("{:.0} m", meters.round())
            }
        }
    }
}

/// Formats a vertical depth or grade offset given in meters.
pub fn fmt_depth(meters: f32, units: UnitSystem) -> String {
    let meters = sanitize(meters);
    match units {
        UnitSystem::Imperial => {
            let feet = meters * METERS_TO_FEET;
            if feet.abs() < 2.0 {
                let inches = clean_zero(feet * 12.0, 0.05);
                format!("{inches:.1} in")
            } else {
                let feet = clean_zero(feet, 0.05);
                format!("{feet:.1} ft")
            }
        }
        UnitSystem::Metric => {
            if meters.abs() < 1.0 {
                let cm = clean_zero(meters * 100.0, 0.05);
                format!("{cm:.1} cm")
            } else {
                let meters = clean_zero(meters, 0.005);
                format!("{meters:.2} m")
            }
        }
    }
}

/// Formats a volume given in cubic meters.
pub fn fmt_volume(cubic_meters: f32, units: UnitSystem) -> String {
    let cubic_meters = sanitize(cubic_meters);
    match units {
        UnitSystem::Imperial => {
            let yd3 = clean_zero(cubic_meters * CUBIC_METERS_TO_CUBIC_YARDS, 0.05);
            format!("{yd3:.1} cu yd")
        }
        UnitSystem::Metric => {
            let m3 = clean_zero(cubic_meters, 0.05);
            format!("{m3:.1} m3")
        }
    }
}

/// Formats a load or mass given in metric tonnes.
pub fn fmt_weight(tonnes: f32, units: UnitSystem) -> String {
    let tonnes = sanitize(tonnes);
    match units {
        UnitSystem::Imperial => {
            let short_tons = clean_zero(tonnes * TONNES_TO_SHORT_TONS, 0.05);
            format!("{short_tons:.1} short tons")
        }
        UnitSystem::Metric => {
            let tonnes = clean_zero(tonnes, 0.05);
            format!("{tonnes:.1} metric tonnes")
        }
    }
}

/// Formats a vehicle speed given in meters per second.
pub fn fmt_speed(mps: f32, units: UnitSystem) -> String {
    let mps = sanitize(mps);
    match units {
        UnitSystem::Imperial => {
            let mph = clean_zero(mps * MPS_TO_MPH, 0.05);
            format!("{mph:.1} mph")
        }
        UnitSystem::Metric => {
            let kmh = clean_zero(mps * MPS_TO_KMH, 0.05);
            format!("{kmh:.1} km/h")
        }
    }
}

/// Formats a fuel quantity given in US gallons.
pub fn fmt_fuel(gallons: f32, units: UnitSystem) -> String {
    let gallons = sanitize(gallons).max(0.0);
    match units {
        UnitSystem::Imperial => format!("{gallons:.1} gal"),
        UnitSystem::Metric => {
            let liters = gallons * GALLONS_TO_LITERS;
            format!("{liters:.1} L")
        }
    }
}

/// Formats a wind speed given in meters per second.
pub fn fmt_wind(mps: f32, units: UnitSystem) -> String {
    let mps = sanitize(mps).max(0.0);
    match units {
        UnitSystem::Imperial => {
            let mph = clean_zero(mps * MPS_TO_MPH, 0.05);
            format!("{mph:.1} mph")
        }
        UnitSystem::Metric => {
            let kmh = clean_zero(mps * MPS_TO_KMH, 0.05);
            format!("{kmh:.1} km/h")
        }
    }
}

/// Formats a monetary amount in USD.
pub fn fmt_money(amount_usd: i64, _units: UnitSystem) -> String {
    let abs = amount_usd.unsigned_abs();
    let digits = abs.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let formatted: String = grouped.chars().rev().collect();
    if amount_usd < 0 {
        format!("-${formatted}")
    } else {
        format!("${formatted}")
    }
}

/// Formats an angle in degrees.
pub fn fmt_angle(deg: f32, _units: UnitSystem) -> String {
    let deg = sanitize(deg);
    let deg = clean_zero(deg, 0.05);
    if (deg - deg.round()).abs() < 0.05 {
        format!("{:.0} deg", deg.round())
    } else {
        format!("{deg:.1} deg")
    }
}

/// Maps a clockwise relative bearing in degrees (`0` ahead, `90` right) to a clock direction.
pub fn fmt_clock_bearing(delta_deg: f32) -> &'static str {
    if !delta_deg.is_finite() {
        return CLOCK_BEARINGS[0];
    }
    let norm = delta_deg.rem_euclid(360.0);
    let index = (((norm + 15.0) / 30.0).floor() as usize) % 12;
    CLOCK_BEARINGS[index]
}
