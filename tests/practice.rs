use hearken::{Headless, InputEvent, Key};
use iron_and_grade::{GameData, IronAndGradeGame, TitleScreen, UnitSystem};

type Game = Headless<IronAndGradeGame>;

fn enter() -> Game {
    let mut h = Game::new(GameData::new(), TitleScreen::new());
    h.clear();
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "practice");
    assert!(h.spoken()[0].contains("Bulldozer"));
    h
}

fn status(h: &mut Game) -> String {
    h.clear();
    h.press(Key::R);
    h.spoken()[0].clone()
}

#[test]
fn drive_grade_stop_and_reset() {
    let mut h = enter();
    h.app.ctx.settings.game.units = UnitSystem::Metric;
    let initial = status(&mut h);
    assert!(initial.contains("North 4.0 m"));
    h.press(Key::Up);
    h.press(Key::S);
    for _ in 0..20 {
        h.frame(0.05);
    }
    h.send(InputEvent::key_up(Key::Up));
    h.send(InputEvent::key_up(Key::S));
    let moving = status(&mut h);
    assert!(!moving.contains("North 4.0 m"), "{moving}");
    assert!(moving.contains("Blade -"), "{moving}");
    for _ in 0..60 {
        h.frame(0.05);
    }
    assert_eq!(h.spoken().iter().filter(|l| *l == "Stopped.").count(), 1);
    h.press(Key::Escape);
    assert_eq!(h.app.top_name(), "title");
    h.press(Key::Return);
    assert_eq!(status(&mut h), initial);
}

#[test]
fn find_work_and_cycle_the_fleet() {
    let mut h = enter();
    h.clear();
    h.press(Key::B);
    assert!(h.spoken()[0].contains("o'clock"));
    h.press(Key::H);
    assert!(h.played().iter().any(|s| s.contains("sfx/horn")));
    for name in [
        "Dump Truck",
        "Concrete Mixer",
        "Vibratory Compactor",
        "Mobile Crane",
        "Skid Steer",
        "Excavator",
        "Bulldozer",
    ] {
        h.clear();
        h.press(Key::Tab);
        assert!(h.spoken()[0].starts_with(name));
    }
}

#[test]
fn hear_help_and_single_press_feedback() {
    let mut h = enter();
    h.clear();
    h.press(Key::F1);
    assert!(h.spoken().iter().any(|l| l.contains("Escape leaves")));
    h.clear();
    h.press(Key::F);
    h.frame(0.05);
    h.frame(0.05);
    assert_eq!(h.spoken(), ["Differential lock on."]);
    h.clear();
    h.press(Key::Space);
    h.frame(0.05);
    assert_eq!(h.spoken(), ["Use W and S for the blade."]);
}
