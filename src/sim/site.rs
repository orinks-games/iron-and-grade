//! 3D job-site grid, soil, weather, buried utilities, phases, and spatial queries.

use hearken::Vec3;
use serde::{Deserialize, Serialize};

use crate::sim::machines::MachineKind;

/// Surface and subsurface material classification for a site cell.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoilType {
    Topsoil,
    Clay,
    Gravel,
    Bedrock,
    Mud,
    Concrete,
    Asphalt,
}

impl SoilType {
    /// Display name for inspection and telemetry readouts.
    pub fn label(self) -> &'static str {
        match self {
            SoilType::Topsoil => "Topsoil",
            SoilType::Clay => "Clay",
            SoilType::Gravel => "Gravel",
            SoilType::Bedrock => "Bedrock",
            SoilType::Mud => "Mud",
            SoilType::Concrete => "Concrete",
            SoilType::Asphalt => "Asphalt",
        }
    }

    /// Baseline tire/track traction multiplier in `(0.0, 1.0]`.
    pub fn traction(self) -> f32 {
        match self {
            SoilType::Topsoil => 0.85,
            SoilType::Clay => 0.78,
            SoilType::Gravel => 0.95,
            SoilType::Bedrock => 0.90,
            SoilType::Mud => 0.40,
            SoilType::Concrete => 1.0,
            SoilType::Asphalt => 1.0,
        }
    }

    /// Relative digging resistance multiplier.
    pub fn dig_hardness(self) -> f32 {
        match self {
            SoilType::Topsoil => 0.8,
            SoilType::Clay => 1.1,
            SoilType::Gravel => 1.0,
            SoilType::Bedrock => 2.4,
            SoilType::Mud => 0.6,
            SoilType::Concrete => 2.8,
            SoilType::Asphalt => 2.5,
        }
    }
}

/// Site atmospheric condition affecting traction, wind gusts, and concrete pours.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeatherKind {
    Clear,
    Overcast,
    LightRain,
    HeavyRain,
    HighWind,
    Fog,
}

impl WeatherKind {
    /// Normalized rainfall intensity in `[0.0, 1.0]`.
    pub fn rain_intensity(self) -> f32 {
        match self {
            WeatherKind::Clear | WeatherKind::Overcast | WeatherKind::HighWind => 0.0,
            WeatherKind::Fog => 0.05,
            WeatherKind::LightRain => 0.4,
            WeatherKind::HeavyRain => 1.0,
        }
    }

    /// Baseline sustained wind speed in meters per second.
    pub fn base_wind_mps(self) -> f32 {
        match self {
            WeatherKind::Clear => 2.5,
            WeatherKind::Overcast => 4.0,
            WeatherKind::LightRain => 6.0,
            WeatherKind::HeavyRain => 11.0,
            WeatherKind::HighWind => 17.0,
            WeatherKind::Fog => 1.5,
        }
    }

    /// Display name for weather conditions.
    pub fn label(self) -> &'static str {
        match self {
            WeatherKind::Clear => "Clear",
            WeatherKind::Overcast => "Overcast",
            WeatherKind::LightRain => "Light Rain",
            WeatherKind::HeavyRain => "Heavy Rain",
            WeatherKind::HighWind => "High Wind",
            WeatherKind::Fog => "Fog",
        }
    }
}

/// Buried utility line category tracked for 811 clearance.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UtilityKind {
    Gas,
    Water,
    Electric,
}

impl UtilityKind {
    /// Display name for utility warnings and strikes.
    pub fn label(self) -> &'static str {
        match self {
            UtilityKind::Gas => "Gas line",
            UtilityKind::Water => "Water main",
            UtilityKind::Electric => "High-voltage electric conduit",
        }
    }
}

/// Marked subsurface utility hazard on the job site.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BuriedUtility {
    pub id: usize,
    pub pos: Vec3,
    pub radius_m: f32,
    pub depth_m: f32,
    pub kind: UtilityKind,
    pub struck: bool,
}

/// Construction discipline required for a work phase.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkPhaseKind {
    ClearDebris,
    Excavate,
    HaulMaterial,
    Grade,
    Compact,
    PourConcrete,
    CraneErect,
}

impl WorkPhaseKind {
    /// Display name for the phase category.
    pub fn label(self) -> &'static str {
        match self {
            WorkPhaseKind::ClearDebris => "Clear Debris",
            WorkPhaseKind::Excavate => "Excavate",
            WorkPhaseKind::HaulMaterial => "Haul Material",
            WorkPhaseKind::Grade => "Grade",
            WorkPhaseKind::Compact => "Compact",
            WorkPhaseKind::PourConcrete => "Pour Concrete",
            WorkPhaseKind::CraneErect => "Crane Erection",
        }
    }
}

/// Single sequential contract phase on a job site.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WorkPhase {
    pub kind: WorkPhaseKind,
    pub label: String,
    pub required_machine: MachineKind,
    pub progress: f32,
    pub completed: bool,
    pub assigned_crew_id: Option<u32>,
    pub target_trips: u32,
    pub done_trips: u32,
}

/// Rigging pickup and placement destination for a crane lift item.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CraneTarget {
    pub id: usize,
    pub label: String,
    pub pickup: Vec3,
    pub place: Vec3,
    pub weight_tons: f32,
    pub rigged: bool,
    pub placed: bool,
}

/// Single grid tile on the job site terrain.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SiteCell {
    pub elevation_m: f32,
    pub target_elevation_m: f32,
    pub soil: SoilType,
    pub compaction_pct: f32,
    pub concrete_poured_pct: f32,
    pub concrete_vibrated_pct: f32,
    pub debris_tons: f32,
    pub work_zone: bool,
}

impl Default for SiteCell {
    fn default() -> Self {
        Self {
            elevation_m: 0.0,
            target_elevation_m: 0.0,
            soil: SoilType::Gravel,
            compaction_pct: 70.0,
            concrete_poured_pct: 0.0,
            concrete_vibrated_pct: 0.0,
            debris_tons: 0.0,
            work_zone: false,
        }
    }
}

impl SiteCell {
    /// Creates a terrain cell with explicit elevation, target elevation, and soil type.
    pub fn new(elevation_m: f32, target_elevation_m: f32, soil: SoilType) -> Self {
        Self {
            elevation_m,
            target_elevation_m,
            soil,
            ..Self::default()
        }
    }
}

/// Full 3D job-site state, terrain grid, hazards, weather, and phase progress.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SiteWorld {
    pub cols: usize,
    pub rows: usize,
    pub cell_size_m: f32,
    pub cells: Vec<SiteCell>,
    pub crane_targets: Vec<CraneTarget>,
    pub utilities: Vec<BuriedUtility>,
    pub stockpile_pos: Vec3,
    pub dump_pos: Vec3,
    pub haul_gate_pos: Vec3,
    pub refuel_pos: Vec3,
    pub weather: WeatherKind,
    pub wind_mps: f32,
    pub wind_gust_mps: f32,
    pub weather_clock_s: f32,
    pub phases: Vec<WorkPhase>,
    pub active_phase_idx: usize,
    pub utility_strikes: u32,
    pub lmi_overloads: u32,
    pub collisions: u32,
    pub elapsed_s: f64,
    pub deadline_s: Option<f64>,
    pub rain_concrete_damage: f32,
    pub structures: Vec<(Vec3, f32)>,
}

impl SiteWorld {
    /// Creates a flat job-site grid of `cols` by `rows` cells with `cell_size_m` spacing.
    pub fn new(cols: usize, rows: usize, cell_size_m: f32) -> Self {
        let width = cols as f32 * cell_size_m;
        let height = rows as f32 * cell_size_m;
        Self {
            cols,
            rows,
            cell_size_m,
            cells: vec![SiteCell::default(); cols * rows],
            crane_targets: Vec::new(),
            utilities: Vec::new(),
            stockpile_pos: Vec3::new((width * 0.2).max(2.0), (height * 0.2).max(2.0), 0.0),
            dump_pos: Vec3::new((width * 0.8).max(4.0), (height * 0.2).max(2.0), 0.0),
            haul_gate_pos: Vec3::new((width * 0.9).max(5.0), (height * 0.5).max(3.0), 0.0),
            refuel_pos: Vec3::new((width * 0.1).max(1.5), (height * 0.8).max(4.0), 0.0),
            weather: WeatherKind::Clear,
            wind_mps: WeatherKind::Clear.base_wind_mps(),
            wind_gust_mps: WeatherKind::Clear.base_wind_mps() * 1.25,
            weather_clock_s: 0.0,
            phases: Vec::new(),
            active_phase_idx: 0,
            utility_strikes: 0,
            lmi_overloads: 0,
            collisions: 0,
            elapsed_s: 0.0,
            deadline_s: None,
            rain_concrete_damage: 0.0,
            structures: Vec::new(),
        }
    }

    pub(crate) fn cell_coords(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        if !x.is_finite() || !y.is_finite() || self.cell_size_m <= 0.0 || x < 0.0 || y < 0.0 {
            return None;
        }
        let col = (x / self.cell_size_m).floor() as usize;
        let row = (y / self.cell_size_m).floor() as usize;
        if col < self.cols && row < self.rows {
            let idx = row * self.cols + col;
            if idx < self.cells.len() {
                return Some((col, row));
            }
        }
        None
    }

    /// Returns the world center position of grid cell `(col, row)`.
    pub fn cell_center(&self, col: usize, row: usize) -> Vec3 {
        let x = (col as f32 + 0.5) * self.cell_size_m;
        let y = (row as f32 + 0.5) * self.cell_size_m;
        let z = self
            .cells
            .get(row * self.cols + col)
            .map_or(0.0, |c| c.elevation_m);
        Vec3::new(x, y, z)
    }

    /// Returns an immutable reference to the cell covering `(x, y)`.
    pub fn cell_at(&self, x: f32, y: f32) -> Option<&SiteCell> {
        let (col, row) = self.cell_coords(x, y)?;
        self.cells.get(row * self.cols + col)
    }

    /// Returns a mutable reference to the cell covering `(x, y)`.
    pub fn cell_at_mut(&mut self, x: f32, y: f32) -> Option<&mut SiteCell> {
        let (col, row) = self.cell_coords(x, y)?;
        self.cells.get_mut(row * self.cols + col)
    }

    /// Returns true when `pos` lies inside the horizontal grid bounds.
    pub fn in_bounds(&self, pos: Vec3) -> bool {
        if !pos.x.is_finite() || !pos.y.is_finite() || self.cell_size_m <= 0.0 {
            return false;
        }
        let width = self.cols as f32 * self.cell_size_m;
        let height = self.rows as f32 * self.cell_size_m;
        pos.x >= 0.0 && pos.x < width && pos.y >= 0.0 && pos.y < height
    }

    /// Returns the currently active work phase, if any.
    pub fn active_phase(&self) -> Option<&WorkPhase> {
        self.phases.get(self.active_phase_idx)
    }

    fn work_zone_indices(&self) -> Vec<usize> {
        let marked: Vec<usize> = self
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, c)| if c.work_zone { Some(i) } else { None })
            .collect();
        if marked.is_empty() {
            (0..self.cells.len()).collect()
        } else {
            marked
        }
    }

    /// Updates active phase progress and advances `active_phase_idx` on completion.
    pub fn recompute_phase_progress(&mut self) {
        if self.phases.is_empty() {
            self.active_phase_idx = 0;
            return;
        }
        if self.active_phase_idx >= self.phases.len() {
            self.active_phase_idx = self.phases.len() - 1;
        }

        let zone = self.work_zone_indices();
        let total = zone.len();

        loop {
            let idx = self.active_phase_idx;
            let kind = self.phases[idx].kind;
            let (progress, completed) = match kind {
                WorkPhaseKind::ClearDebris => {
                    if total == 0 {
                        (0.0, false)
                    } else {
                        let done = zone
                            .iter()
                            .filter(|&&ci| self.cells[ci].debris_tons <= 0.05)
                            .count();
                        ((done as f32 / total as f32).clamp(0.0, 1.0), done == total)
                    }
                }
                WorkPhaseKind::Excavate => {
                    if total == 0 {
                        (0.0, false)
                    } else {
                        let done = zone
                            .iter()
                            .filter(|&&ci| {
                                let c = &self.cells[ci];
                                c.elevation_m <= c.target_elevation_m + 0.12
                            })
                            .count();
                        ((done as f32 / total as f32).clamp(0.0, 1.0), done == total)
                    }
                }
                WorkPhaseKind::HaulMaterial => {
                    let target = self.phases[idx].target_trips.max(1);
                    let done = self.phases[idx].done_trips;
                    (
                        (done as f32 / target as f32).clamp(0.0, 1.0),
                        done >= target,
                    )
                }
                WorkPhaseKind::Grade => {
                    if total == 0 {
                        (0.0, false)
                    } else {
                        let done = zone
                            .iter()
                            .filter(|&&ci| {
                                let c = &self.cells[ci];
                                (c.elevation_m - c.target_elevation_m).abs() <= 0.05
                            })
                            .count();
                        ((done as f32 / total as f32).clamp(0.0, 1.0), done == total)
                    }
                }
                WorkPhaseKind::Compact => {
                    if total == 0 {
                        (0.0, false)
                    } else {
                        let done = zone
                            .iter()
                            .filter(|&&ci| self.cells[ci].compaction_pct >= 95.0)
                            .count();
                        ((done as f32 / total as f32).clamp(0.0, 1.0), done == total)
                    }
                }
                WorkPhaseKind::PourConcrete => {
                    if total == 0 {
                        (0.0, false)
                    } else {
                        let mut sum = 0.0;
                        let mut done = 0usize;
                        for &ci in &zone {
                            let c = &self.cells[ci];
                            let p = (c.concrete_poured_pct / 100.0).clamp(0.0, 1.0);
                            let v = (c.concrete_vibrated_pct / 100.0).clamp(0.0, 1.0);
                            sum += 0.5 * p + 0.5 * v;
                            if c.concrete_poured_pct >= 95.0 && c.concrete_vibrated_pct >= 80.0 {
                                done += 1;
                            }
                        }
                        if done == total {
                            (1.0, true)
                        } else {
                            ((sum / total as f32).clamp(0.0, 0.99), false)
                        }
                    }
                }
                WorkPhaseKind::CraneErect => {
                    let total_t = self.crane_targets.len();
                    if total_t == 0 {
                        (0.0, false)
                    } else {
                        let done_t = self.crane_targets.iter().filter(|t| t.placed).count();
                        (
                            (done_t as f32 / total_t as f32).clamp(0.0, 1.0),
                            done_t == total_t,
                        )
                    }
                }
            };

            self.phases[idx].progress = progress;
            self.phases[idx].completed = completed;

            if completed && idx + 1 < self.phases.len() {
                self.active_phase_idx = idx + 1;
            } else {
                break;
            }
        }
    }

    /// Finds the nearest incomplete target position relevant to the active work phase.
    pub fn nearest_work_target(&self, pos: Vec3) -> Option<Vec3> {
        let phase = self.active_phase()?;
        if self.cols == 0 || self.rows == 0 {
            return None;
        }
        let zone = self.work_zone_indices();

        match phase.kind {
            WorkPhaseKind::ClearDebris => {
                self.nearest_cell_matching(pos, &zone, |c| c.debris_tons > 0.05)
            }
            WorkPhaseKind::Excavate => self
                .nearest_cell_matching(pos, &zone, |c| c.elevation_m > c.target_elevation_m + 0.12),
            WorkPhaseKind::HaulMaterial => {
                if phase.completed {
                    None
                } else {
                    let d_stock =
                        (self.stockpile_pos.x - pos.x).hypot(self.stockpile_pos.y - pos.y);
                    if d_stock <= 7.0 {
                        Some(self.haul_gate_pos)
                    } else {
                        Some(self.stockpile_pos)
                    }
                }
            }
            WorkPhaseKind::Grade => self.nearest_cell_matching(pos, &zone, |c| {
                (c.elevation_m - c.target_elevation_m).abs() > 0.05
            }),
            WorkPhaseKind::Compact => {
                self.nearest_cell_matching(pos, &zone, |c| c.compaction_pct < 95.0)
            }
            WorkPhaseKind::PourConcrete => self.nearest_cell_matching(pos, &zone, |c| {
                c.concrete_poured_pct < 95.0 || c.concrete_vibrated_pct < 80.0
            }),
            WorkPhaseKind::CraneErect => self
                .crane_targets
                .iter()
                .filter(|t| !t.placed)
                .map(|t| if t.rigged { t.place } else { t.pickup })
                .min_by(|a, b| {
                    let da = (a.x - pos.x).hypot(a.y - pos.y);
                    let db = (b.x - pos.x).hypot(b.y - pos.y);
                    da.total_cmp(&db)
                }),
        }
    }

    fn nearest_cell_matching<F>(&self, pos: Vec3, zone: &[usize], pred: F) -> Option<Vec3>
    where
        F: Fn(&SiteCell) -> bool,
    {
        let mut best: Option<(f32, Vec3)> = None;
        for &ci in zone {
            let cell = &self.cells[ci];
            if !pred(cell) {
                continue;
            }
            let col = ci % self.cols;
            let row = ci / self.cols;
            let center = self.cell_center(col, row);
            let dist = (center.x - pos.x).hypot(center.y - pos.y);
            if best.as_ref().is_none_or(|(bd, _)| dist < *bd) {
                best = Some((dist, center));
            }
        }
        best.map(|(_, p)| p)
    }

    /// Returns the nearest buried utility and its horizontal XY distance in meters.
    pub fn nearest_utility(&self, pos: Vec3) -> Option<(&BuriedUtility, f32)> {
        let mut best: Option<(&BuriedUtility, f32)> = None;
        for util in &self.utilities {
            let dist = (util.pos.x - pos.x).hypot(util.pos.y - pos.y);
            if best.as_ref().is_none_or(|(_, bd)| dist < *bd) {
                best = Some((util, dist));
            }
        }
        best
    }

    /// Signed terrain elevation error (`elevation_m - target_elevation_m`) at `pos`.
    pub fn elevation_error_at(&self, pos: Vec3) -> f32 {
        self.cell_at(pos.x, pos.y)
            .map_or(0.0, |c| c.elevation_m - c.target_elevation_m)
    }

    /// Returns true if any site wall or pillar obstructs the line of sight between `listener` and `pos`.
    pub fn is_occluded(&self, listener: Vec3, pos: Vec3) -> bool {
        let ab_x = pos.x - listener.x;
        let ab_y = pos.y - listener.y;
        let ab_z = pos.z - listener.z;
        let len_xy_sq = ab_x * ab_x + ab_y * ab_y;
        if len_xy_sq <= 1e-6 {
            return false;
        }
        for &(center, radius) in &self.structures {
            if radius <= 0.0 {
                continue;
            }
            let ac_x = center.x - listener.x;
            let ac_y = center.y - listener.y;
            let t = ((ac_x * ab_x + ac_y * ab_y) / len_xy_sq).clamp(0.0, 1.0);
            if t <= 0.01 || t >= 0.99 {
                continue;
            }
            let closest_x = listener.x + ab_x * t;
            let closest_y = listener.y + ab_y * t;
            let closest_z = listener.z + ab_z * t;
            let xy_dist = (closest_x - center.x).hypot(closest_y - center.y);
            let wall_half_height = radius.max(4.0);
            if xy_dist <= radius && (closest_z - center.z).abs() <= wall_half_height {
                return true;
            }
        }
        false
    }

    /// Advances site weather, wind gusts, rain mud softening, and exposed concrete rain damage.
    pub fn step_weather(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let prev_clock = self.weather_clock_s;
        self.weather_clock_s += dt;

        let base = self.weather.base_wind_mps();
        let wave1 = (self.weather_clock_s * 0.45).sin();
        let wave2 = (self.weather_clock_s * 1.15 + 0.8).sin();
        let gust_factor = (0.25 + 0.20 * wave1 + 0.15 * wave2).max(0.0);
        self.wind_mps = (base * (1.0 + 0.15 * wave1)).max(0.0);
        self.wind_gust_mps = (base * (1.0 + gust_factor)).max(self.wind_mps);

        let rain = self.weather.rain_intensity();
        if rain > 0.0 {
            let soften_rate = 0.06 * rain;
            let t0 = prev_clock * soften_rate;
            let t1 = self.weather_clock_s * soften_rate;
            let mut poured_cells = 0usize;

            for (idx, cell) in self.cells.iter_mut().enumerate() {
                if matches!(cell.soil, SoilType::Topsoil | SoilType::Clay)
                    && cell.compaction_pct < 96.0
                {
                    let phase = ((idx * 37 + 13) % 101) as f32 / 101.0;
                    if (t1 - phase).floor() > (t0 - phase).floor() {
                        cell.soil = SoilType::Mud;
                    }
                }
                if cell.concrete_poured_pct > 0.0 {
                    poured_cells += 1;
                    if cell.concrete_vibrated_pct < 90.0 {
                        cell.concrete_vibrated_pct =
                            (cell.concrete_vibrated_pct - rain * dt * 0.8).max(0.0);
                    }
                }
            }

            if poured_cells > 0 {
                self.rain_concrete_damage =
                    (self.rain_concrete_damage + rain * dt * 1.5).min(100.0);
            }
        }
    }
}
