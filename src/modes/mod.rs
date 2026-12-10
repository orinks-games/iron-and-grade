//! Game mode session contract and mode-specific scenario builders.

pub mod certification;
pub mod emergency;
pub mod quick_job;
pub mod sandbox;

use serde::{Deserialize, Serialize};

use crate::audio::band::StyleKind;
use crate::sim::{
    inspect_site, step_machine, ControlInput, GaugeReadings, InspectionReport, MachineKind,
    MachineState, SimEvent, SiteWorld,
};

/// Active gameplay mode driving a [`SiteSession`].
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameModeKind {
    Career,
    CertificationLesson,
    CertificationExam,
    QuickJob,
    Sandbox,
    Emergency,
}

impl GameModeKind {
    pub fn label(self) -> &'static str {
        match self {
            GameModeKind::Career => "Career Contract",
            GameModeKind::CertificationLesson => "Certification Lesson",
            GameModeKind::CertificationExam => "Certification Exam",
            GameModeKind::QuickJob => "Quick Job",
            GameModeKind::Sandbox => "Sandbox",
            GameModeKind::Emergency => "Emergency Dispatch",
        }
    }
}

/// Complete playable shift descriptor shared between menu screens and the site play loop.
#[derive(Clone, Debug, PartialEq)]
pub struct SiteSession {
    pub mode: GameModeKind,
    pub title: String,
    pub briefing: String,
    pub style_kind: StyleKind,
    pub music_key: &'static str,
    pub site: SiteWorld,
    pub machines: Vec<MachineState>,
    pub active_machine_idx: usize,
    pub base_payout: i64,
    pub bonus: i64,
    pub penalty: i64,
    pub career_contract_id: Option<u64>,
    pub cert_machine: Option<MachineKind>,
    pub cert_lesson_steps: Vec<String>,
    pub emergency_id: Option<String>,
    pub unlimited_resources: bool,
    pub time_limit_s: Option<f64>,
}

impl SiteSession {
    /// Returns an immutable reference to the currently operated machine.
    pub fn active_machine(&self) -> &MachineState {
        let idx = self
            .active_machine_idx
            .min(self.machines.len().saturating_sub(1));
        &self.machines[idx]
    }

    /// Returns a mutable reference to the currently operated machine.
    pub fn active_machine_mut(&mut self) -> &mut MachineState {
        let idx = self
            .active_machine_idx
            .min(self.machines.len().saturating_sub(1));
        &mut self.machines[idx]
    }

    /// Advances the active machine and site terrain over `dt` seconds.
    pub fn step_active(&mut self, input: &ControlInput, dt: f32) -> (GaugeReadings, Vec<SimEvent>) {
        if self.machines.is_empty() {
            return (GaugeReadings::default(), Vec::new());
        }
        let idx = self.active_machine_idx.min(self.machines.len() - 1);
        let (gauges, events) = step_machine(&mut self.site, &mut self.machines[idx], input, dt);
        if self.unlimited_resources {
            self.machines[idx].fuel_pct = 100.0;
        }
        (gauges, events)
    }

    /// Cycles control to the next machine on site and returns the new index.
    pub fn switch_machine(&mut self) -> usize {
        if self.machines.is_empty() {
            self.active_machine_idx = 0;
            return 0;
        }
        self.active_machine_idx = (self.active_machine_idx + 1) % self.machines.len();
        self.active_machine_idx
    }

    /// Returns true when this session is a guided certification lesson.
    pub fn is_lesson(&self) -> bool {
        self.mode == GameModeKind::CertificationLesson
    }

    /// Runs final inspection scoring against the current site state.
    pub fn inspect(&self) -> InspectionReport {
        inspect_site(&self.site, self.base_payout, self.bonus, self.penalty)
    }
}
