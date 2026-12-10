#![cfg_attr(windows, windows_subsystem = "windows")]
//! `iron-and-grade`: entry point.

fn main() {
    std::process::exit(hearken::run::<iron_and_grade::IronAndGradeGame>(
        iron_and_grade::GameData::new(),
        || Box::new(iron_and_grade::TitleScreen::new()),
    ));
}
