# Iron & Grade

An audio construction simulator for blind and visually impaired players.

## Playable now

Choose Practice Yard and press Enter. You start in a bulldozer on a gravel grading site. Press B for the nearest work target and utility, hold Up to drive, then tap R for position and grade error. Hold S to cut below grade or W to raise the blade. Tab cycles through seven machines. Escape discards the session and returns to the title.

The yard also has a skid steer, excavator, dump truck, concrete mixer, vibratory compactor and mobile crane. All share one grading site. Specialized jobs, career progression, cab audio and continuous gauges are not available from this screen. Settings and Help are available from the title.

## Design goals

The following modes, equipment and audio systems describe the broader design. Some have simulation or audio code but no playable menu route. The proposed motor grader and wheel loader are absent from the current fleet.

### Five Play Modes
- **Career**: Bid on contracts, buy or rent machines, manage fuel and repairs, and advance across five tiers: Grade & Earthworks, Municipal Roads, Commercial Sites, Civil Bridges & Channels, and Mega Projects.
- **Free Work**: Select any machine, job site, soil profile, and weather condition without financial pressure.
- **Time Trial**: Complete timed grading, excavation, hauling, and lifting runs graded on tolerance and cycle speed.
- **Emergency Dispatch**: Respond to utility line breaks, storm washouts, and urgent debris clearance dispatches.
- **Practice Yard**: Test machine controls, hydraulic implements, audio gauges, and spatial beacons on an open lot.

### Seven Machines
1. **Excavator**: 360-degree slewing cab, boom, stick, and bucket for trenching and bulk excavation.
2. **Bulldozer**: High-traction blade pushing, cut-and-fill passes, and rear ripper shanks.
3. **Motor Grader**: Articulated chassis and multi-axis moldboard for precision finishing and ditching.
4. **Dump Truck**: Aggregate and spoil hauling with hydraulic bed lift and tailgate release.
5. **Wheel Loader**: Articulated front bucket for stockpile loading, carrying, and berm shaping.
6. **Mobile Crane**: Outrigger stabilization, slewing superstructure, hoist winch, and load latching.
7. **Concrete Mixer Truck**: Drum rotation, chute elevation and swing, pour gate control, and concrete vibrator.

### Audio & Telemetry Systems
- **3D Site Spatialization**: Equipment engines, backup alarms, site crews, weather, and survey beacons positioned across a 90-meter spatial field around the operator.
- **Audio Gauges**: Dedicated gauge bus (`gauges`) for continuous grade pitch, slope cues, hydraulic strain, and proximity ticks.
- **Cab Audio & Internet Radio**: Four modes (`Soundtrack`, `DynamicBand`, `CabRadio`, `Off`) on a dedicated radio bus (`radio`) with open/closed cab window attenuation.
- **Spotter & Event Speech**: Paced site callouts across `Spotter`, `Telemetry`, `Hazard`, `Dispatch`, and `Ambient` categories with `Full`, `Standard`, and `Quiet` verbosity presets, plus offline Kokoro voice synthesis and screen reader / braille support via Prism.
- **Imperial & Metric Units**: Switchable measurements in Settings.

## Default Controls

Cab audio, cab window and radio bindings are reserved for future use.

| Action | Keyboard | Controller |
|---|---|---|
| Drive forward | Up | Right Trigger |
| Reverse / brake | Down | Left Trigger |
| Steer left / right | Left / Right | Left Stick Left / Right |
| Primary implement up / down | W / S | Right Stick Up / Down |
| Secondary implement up / down | E / Q | Right Bumper + Right Stick Up / Down |
| Swing / slew left / right | A / D | Right Stick Left / Right |
| Tertiary tool toggle | Space | A |
| Auxiliary toggle | F | X |
| Horn | H | Left Stick Click |
| Beacon scan | B | Left Bumper |
| Status readout | R | Y |
| Switch machine | Tab | Right Bumper + Left Bumper |
| Cycle cab audio mode | C | D-Pad Up |
| Toggle cab window | O | D-Pad Down |
| Previous / next radio station | `[` / `]` | D-Pad Left / Right |
| Menu help / stop speech | F1 / F2 | Back / — |
| Toggle built-in voice | Ctrl+Shift+V | — |

All gameplay actions can be rebound in Settings under Keyboard shortcuts and Controller buttons.

## Building and Running

### Quick Start with Hearken CLI

Install the [Hearken](https://github.com/orinks-games/hearken) CLI and run Iron & Grade directly from GitHub:

```sh
cargo install --locked --git https://github.com/orinks-games/hearken hearken-cli
hearken play orinks-games/iron-and-grade
```

### Building from Source with Cargo

Prerequisites: Rust (`rustup` reads `rust-toolchain.toml`), Git, and CMake 3.24+.

- **Linux (Ubuntu/Debian)**:
  Install GCC 13 and the desktop audio, speech, and SDL2 development headers:
  ```sh
  sudo apt-get update && sudo apt-get install -y --no-install-recommends \
    cmake pkg-config gcc-13 g++-13 libspeechd-dev \
    libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxi-dev \
    libxinerama-dev libxss-dev libxfixes-dev libxkbcommon-dev \
    libwayland-dev wayland-protocols libdecor-0-dev \
    libegl1-mesa-dev libgl1-mesa-dev libgles2-mesa-dev libdrm-dev libgbm-dev \
    libasound2-dev libpulse-dev libpipewire-0.3-dev \
    libdbus-1-dev libudev-dev libibus-1.0-dev mold
  ```
  Build and run (setting `CC=gcc-13`, `CXX=g++-13`, and `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=gcc-13` if your system default compiler is older than GCC 13 or Prism requires matching libstdc++):
  ```sh
  cargo run --release
  ```
- **Windows**:
  Install Visual Studio Build Tools with **Desktop development with C++** and **C++ ATL for latest build tools**, plus standalone CMake, then run `cargo run --release`.
- **macOS**:
  Install Xcode Command Line Tools (`xcode-select --install`) and CMake (`brew install cmake`), then run `cargo run --release`.

### Running Tests

```sh
IRON_AND_GRADE_NO_SPEECH=1 cargo test
```

## Custom Music (Treblo / Suno)

Iron & Grade checks `sounds/music/` next to the executable or repository root for drop-in audio files before falling back to starter or procedural music. Place `.ogg`, `.opus`, `.wav`, `.flac`, or `.mp3` tracks exported from Treblo or Suno into `sounds/music/` using these slot names:

- `sounds/music/title.ogg`
- `sounds/music/office.ogg`
- `sounds/music/tier1_grade.ogg`
- `sounds/music/tier2_municipal.ogg`
- `sounds/music/tier3_commercial.ogg`
- `sounds/music/tier4_civil.ogg`
- `sounds/music/tier5_mega.ogg`
- `sounds/music/emergency.ogg`

See [`sounds/README.md`](sounds/README.md) for asset override details.

## License

MIT — see [LICENSE](LICENSE).
