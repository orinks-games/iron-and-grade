use crate::modes::{sandbox::start_sandbox, SiteSession};
use crate::sim::{
    fmt_clock_bearing, fmt_depth, fmt_distance, fmt_speed, ControlInput, MachineKind, SimEvent,
};
use crate::{IronAction::*, IronAndGradeGame, UnitSystem};
use hearken::{Bus, Ctx, InputEvent, Key, Sound, State};

const HELP: &str = "Practice Yard. Default controls. Hold arrows to drive and steer. W and S raise and lower the tool, E and Q adjust the secondary tool, A and D slew. Space operates the tool where fitted, F toggles auxiliary equipment. H horn, B target and utility scan, R status, Tab next machine. Escape leaves and resets the yard.";

pub(crate) struct Yard {
    session: SiteSession,
    engine: Option<Sound>,
    tool: bool,
    aux: bool,
    boundary: bool,
    moving: bool,
}

impl Default for Yard {
    fn default() -> Self {
        Self {
            session: start_sandbox(&Default::default()),
            engine: None,
            tool: false,
            aux: false,
            boundary: false,
            moving: false,
        }
    }
}

impl Yard {
    fn status(&self, u: UnitSystem) -> String {
        let site = &self.session.site;
        let m = self.session.active_machine();
        let tool = if m.kind == MachineKind::Dozer {
            format!("Blade {}", fmt_depth(m.axis_primary, u))
        } else {
            format!("Primary {:.0} percent", 100.0 * m.axis_primary)
        };
        format!(
            "{}. {}. Heading {:.0} degrees. East {}. North {}. {}. Secondary {:.0} percent. Grade error {}.",
            m.kind.label(), fmt_speed(m.speed_mps,u), m.heading_deg,
            fmt_distance(m.pos.x,u), fmt_distance(m.pos.y,u), tool, m.axis_secondary*100.0,
            fmt_depth(site.elevation_error_at(m.pos),u)
        )
    }
    fn scan(&self, u: UnitSystem) -> String {
        let s = &self.session;
        let m = s.active_machine();
        let bearing = |p: hearken::Vec3| {
            let dx = p.x - m.pos.x;
            let dy = p.y - m.pos.y;
            format!(
                "{}, {}",
                fmt_clock_bearing(dx.atan2(dy).to_degrees() - m.heading_deg),
                fmt_distance(dx.hypot(dy), u)
            )
        };
        let target = s.site.nearest_work_target(m.pos).map_or_else(
            || "No work target".into(),
            |p| format!("Work target {}", bearing(p)),
        );
        let utility = s.site.nearest_utility(m.pos).map_or_else(
            || "No nearby utility".into(),
            |(t, _)| format!("{} {}", t.kind.label(), bearing(t.pos)),
        );
        format!("{target}. {utility}.")
    }
}

impl State<IronAndGradeGame> for Yard {
    fn name(&self) -> &'static str {
        "practice"
    }
    fn touch_mode(&self) -> hearken::TouchMode {
        hearken::TouchMode::Play
    }

    fn enter(&mut self, ctx: &mut Ctx<IronAndGradeGame>) {
        let sound = ctx.audio.start_loop("sfx/diesel_idle", None, Bus::EFFECTS);
        ctx.audio.set_volume(sound, 0.22);
        self.engine = Some(sound);
        ctx.say("Practice Yard. Bulldozer. Default keys. Hold Up to drive and S to lower the blade. R status, B scan, Tab next machine, F1 for all controls, Escape to leave.");
    }
    fn exit(&mut self, ctx: &mut Ctx<IronAndGradeGame>) {
        if let Some(sound) = self.engine.take() {
            ctx.audio.stop(sound, 100);
        }
    }
    fn help(&self, _: &Ctx<IronAndGradeGame>) -> String {
        HELP.into()
    }
    fn lines(&self, ctx: &Ctx<IronAndGradeGame>) -> Vec<String> {
        vec![
            "Practice Yard".into(),
            self.status(ctx.settings.game.units),
            HELP.into(),
        ]
    }
    fn handle_input(&mut self, ctx: &mut Ctx<IronAndGradeGame>, event: &InputEvent) {
        if event.is_repeat() {
            return;
        }
        if event.pressed() == Some(Key::Escape) {
            ctx.pop();
            return;
        }
        let u = ctx.settings.game.units;
        match ctx.action_for(event) {
            Some(StatusReadout) => ctx.say(self.status(u)),
            Some(BeaconScan) => {
                ctx.audio.play("sfx/beacon_ping", Bus::EFFECTS);
                ctx.say(self.scan(u));
            }
            Some(Horn) => {
                ctx.audio.play("sfx/horn", Bus::EFFECTS);
            }
            Some(SwitchMachine) => {
                let s = &mut self.session;
                s.active_machine_mut().speed_mps = 0.0;
                let i = s.switch_machine();
                self.tool = false;
                self.aux = false;
                self.moving = false;
                self.boundary = false;
                ctx.say(format!(
                    "{}. {} of {}.",
                    s.active_machine().kind.label(),
                    i + 1,
                    s.machines.len()
                ));
            }
            Some(WorkTertiaryToggle) => self.tool = true,
            Some(AuxToggle) => self.aux = true,
            _ => {}
        }
    }
    fn update(&mut self, ctx: &mut Ctx<IronAndGradeGame>, dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let held = |a| u8::from(ctx.action_held(a)) as f32;
        let input = ControlInput {
            throttle: held(DriveForward),
            brake: held(ReverseBrake),
            steer: held(SteerRight) - held(SteerLeft),
            work_primary: held(WorkPrimaryUp) - held(WorkPrimaryDown),
            work_secondary: held(WorkSecondaryUp) - held(WorkSecondaryDown),
            slew: held(SlewRight) - held(SlewLeft),
            work_tertiary_pulse: std::mem::take(&mut self.tool),
            aux_pulse: std::mem::take(&mut self.aux),
            ..Default::default()
        };
        let s = &mut self.session;
        let (_, events) = s.step_active(&input, dt.min(0.1) as f32);
        let m = s.active_machine();
        if let Some(sound) = self.engine {
            ctx.audio.set_pitch(
                sound,
                1.0 + m.speed_mps.abs().min(8.0) * 0.09 + m.hydraulic_load * 0.15,
            );
        }
        let boundary = events.contains(&SimEvent::BoundaryHit);
        let moving = m.speed_mps.abs() > 0.05;
        if let Some(SimEvent::UtilityStrike { kind }) = events
            .iter()
            .find(|e| matches!(e, SimEvent::UtilityStrike { .. }))
        {
            ctx.audio.play("sfx/utility_strike", Bus::EFFECTS);
            ctx.say(format!("{} struck.", kind.label()));
        } else if boundary && !self.boundary {
            ctx.say("Yard boundary.");
        } else if input.aux_pulse {
            let on_off = |on| if on { "on" } else { "off" };
            ctx.say(match m.kind {
                MachineKind::Crane => if m.outriggers_deployed {
                    "Outriggers deployed."
                } else {
                    "Outriggers retracted."
                }
                .to_string(),
                MachineKind::ConcreteMixer => format!("Vibrator {}.", on_off(m.vibrator_on)),
                MachineKind::Compactor => {
                    format!("Vibration {:.0} percent.", m.axis_secondary * 100.0)
                }
                _ => format!("Differential lock {}.", on_off(m.diff_lock)),
            });
        } else if input.work_tertiary_pulse {
            ctx.say(match m.kind {
                MachineKind::Dozer => "Use W and S for the blade.",
                MachineKind::Compactor => "Use F for vibration.",
                MachineKind::Crane if m.rigged_target_id.is_some() => "Load attached.",
                MachineKind::Crane => "No load attached.",
                MachineKind::ConcreteMixer if m.axis_tertiary > 0.5 => "Gate open.",
                MachineKind::ConcreteMixer => "Gate closed.",
                _ if m.payload > 0.0 => "Material on board.",
                _ => "Empty.",
            });
        } else if !moving && self.moving && !boundary {
            ctx.say("Stopped.");
        }
        self.boundary = boundary;
        self.moving = moving;
    }
}
