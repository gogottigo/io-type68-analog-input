#[cfg(target_os = "linux")]
mod evdev_grab;
mod hid;
mod gamepad;
mod axis_status;
mod keymap;
mod protocol;
mod telemetry;
mod telemetry_analyzer;
#[cfg(target_os = "linux")]
mod uinput;
#[cfg(target_os = "linux")]
mod uinput_gamepad;
#[cfg(target_os = "windows")]
mod windows_backend;

use anyhow::{bail, Context, Result};
use hidapi::{HidApi, HidDevice};
use protocol::{command_frame, is_command_response, SET_SIMULATION_TEST_OFF, SET_SIMULATION_TEST_ON};
#[cfg(target_os = "linux")]
use std::collections::HashSet;
use std::env;
#[cfg(target_os = "linux")]
use std::fs::File;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "help".to_string());
    let rest: Vec<String> = args.collect();

    match command.as_str() {
        "list" => {
            let api = HidApi::new().context("failed to initialize HIDAPI")?;
            hid::list_devices(&api);
            Ok(())
        }
        "axis-status" => {
            let api = HidApi::new().context("failed to initialize HIDAPI")?;
            let device = hid::open_keyboard(&api)?;
            axis_status::run(&device)
        }
        "telemetry" => {
            let api = HidApi::new().context("failed to initialize HIDAPI")?;
            let device = hid::open_keyboard(&api)?;
            let raw = rest.iter().any(|arg| arg == "--raw");
            run_telemetry(&device, raw)
        }
        "analyze" => {
            let options = telemetry_analyzer::parse_options(&rest)?;
            let api = HidApi::new().context("failed to initialize HIDAPI")?;
            let device = hid::open_keyboard(&api)?;
            run_telemetry_analysis(&device, &options)
        }
        "keyboard" => {
            #[cfg(target_os = "linux")]
            {
                let options = KeyboardOptions::parse(&rest)?;
                let api = HidApi::new().context("failed to initialize HIDAPI")?;
                let device = hid::open_keyboard(&api)?;
                run_keyboard(&device, options)
            }
            #[cfg(not(target_os = "linux"))]
            {
                bail!("keyboard mode is currently Linux-only; on Windows, ordinary non-directional keys remain native")
            }
        }
        "gamepad" => {
            let options = GamepadOptions::parse(&rest)?;
            let api = HidApi::new().context("failed to initialize HIDAPI")?;
            let device = hid::open_keyboard(&api)?;
            #[cfg(target_os = "linux")]
            { run_gamepad(&device, options) }
            #[cfg(target_os = "windows")]
            { windows_backend::run_gamepad(&device, options) }
            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            { bail!("gamepad mode is currently supported on Linux and Windows only") }
        }
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        other => {
            print_help();
            bail!("unknown command: {other}");
        }
    }
}

fn print_help() {
    println!("type68-driver — experimental IO Type 68 Magnetic HID telemetry reader");
    println!();
    println!("Commands:");
    println!("  list                 List matching HID interfaces");
    println!("  telemetry [--raw]    Enable temporary key-travel telemetry and stream 55 FB frames");
    println!("  analyze [options]    Measure telemetry timing and export samples to CSV");
    println!("    --duration SEC     Measurement duration, 1..3600 (default: 30)");
    println!("    --csv PATH         Save raw telemetry samples and timing to CSV");
    println!("  axis-status          Probe IO Hub v2 polling (0x69/0x68), then send OFF (0x6A)");
    #[cfg(target_os = "linux")]
    println!("  keyboard [options]   Convert Hall travel into Linux key events via /dev/uinput");
    #[cfg(target_os = "linux")]
    println!("  gamepad [options]    Convert four configured keys into a virtual analog left stick");
    #[cfg(target_os = "windows")]
    println!("  gamepad [options]    Convert configured keys into virtual Xbox 360 (XInput) analog sticks");
    println!("    --press-mm N       Digital-key press threshold in mm (default: 0.50)");
    println!("    --release-mm N     Digital-key release threshold in mm (default: 0.30)");
    println!("    --deadzone-mm N    Analog stick deadzone in mm (default: 0.15)");
    println!("    --full-mm N        Override full-travel scaling; default uses each sensor's maxStroke");
    println!("    --raw              Print unrelated HID reports as hex");
    println!("    --trace-axes       Print axis changes and save per-key diagnostics CSV to logs/");
    println!("    --socd MODE        Opposing keys: subtract (default), neutral, or last");
    println!("    --curve MODE       Axis response: linear (default), precision, or responsive");
    println!("    --analog-map KEYS  Four firmware key indices: forward,left,back,right (default: 34,49,50,51 = WASD)");
    #[cfg(target_os = "windows")]
    println!("    --right-stick      Enable a second analog stick (default mapping: arrow keys)");
    #[cfg(target_os = "windows")]
    println!("    --right-analog-map KEYS  Four firmware key indices for the right stick: forward,left,back,right (default: 90,88,89,91)");
    #[cfg(target_os = "windows")]
    println!("    --no-block-keys    Do not suppress the four selected analog keys (diagnostics only)");
    println!("    --button-map MAP   Map physical Type68 keys to Xbox controls (LT/RT use analog travel 0..255; e.g. 83=y,17=lt)");
    println!("    --space-as-y       Legacy shorthand: map Space to virtual Xbox Y");
    println!("    --space-as-button BUTTON  Legacy shorthand: map Space to Xbox A/B/X/Y");
    println!("    --control-port PORT  Enable localhost STOP control for GUI (Windows only)");
    println!();
    println!("Press Ctrl+C to stop telemetry. The driver sends SET_SIMULATION_TEST_OFF on exit.");
}

fn send_command(device: &HidDevice, command: u8) -> Result<()> {
    let report = command_frame(command);
    hid::write_report(device, &report)
        .with_context(|| format!("failed to send HFD command 0x{command:02X}"))
}

fn print_telemetry(frame: telemetry::TelemetryFrame, started: Instant) {
    println!(
        "t={:>8} ms  key_index={:>3}  status=0x{:02X}  stroke={:>4}.{:02} mm  current={}  min={}  max={}  max_stroke={:.2} mm",
        started.elapsed().as_millis(),
        frame.key_index,
        frame.status,
        frame.stroke_raw / 100,
        frame.stroke_raw % 100,
        frame.current_value,
        frame.min_value,
        frame.max_value,
        frame.max_stroke_mm(),
    );
}

fn wait_for_start_ack(device: &HidDevice, raw: bool, started: Instant) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut buffer = [0u8; 65];

    while Instant::now() < deadline {
        let Some(report) = hid::read_report(device, &mut buffer, 100)? else {
            continue;
        };

        if raw {
            println!("RX {}", hex_bytes(&report));
        }

        // Telemetry can begin arriving while the start command is being acknowledged.
        if let Some(frame) = telemetry::decode(&report) {
            print_telemetry(frame, started);
            continue;
        }

        if is_command_response(&report, SET_SIMULATION_TEST_ON) {
            println!("Simulation-test mode acknowledged by keyboard.");
            return Ok(());
        }
    }

    bail!("no 0x55 0x66 acknowledgement received within 1 second; telemetry start was not confirmed")
}

fn stream_telemetry(device: &HidDevice, raw: bool, running: &AtomicBool, started: Instant) -> Result<()> {
    let mut buffer = [0u8; 65];
    let mut telemetry_count: u64 = 0;
    let mut other_count: u64 = 0;

    println!("Listening for 0x55 0xFB telemetry frames. Press keys; Ctrl+C to stop.");

    while running.load(Ordering::SeqCst) {
        let Some(report) = hid::read_report(device, &mut buffer, 100)? else {
            continue;
        };

        if let Some(frame) = telemetry::decode(&report) {
            telemetry_count += 1;
            print_telemetry(frame, started);
        } else {
            other_count += 1;
            if raw {
                println!("RX {}", hex_bytes(&report));
            }
        }
    }

    println!(
        "Stopped. Received {telemetry_count} telemetry frames and {other_count} other reports."
    );
    Ok(())
}

fn run_telemetry(device: &HidDevice, raw: bool) -> Result<()> {
    let running = Arc::new(AtomicBool::new(true));
    let signal_flag = Arc::clone(&running);
    ctrlc::set_handler(move || {
        signal_flag.store(false, Ordering::SeqCst);
    })
    .context("could not install Ctrl+C handler")?;

    let started = Instant::now();
    println!("Sending SET_SIMULATION_TEST_ON (0x66)...");
    send_command(device, SET_SIMULATION_TEST_ON)?;

    let start_result = wait_for_start_ack(device, raw, started);
    if let Err(error) = start_result {
        eprintln!("Telemetry start failed: {error:#}");
        let _ = send_command(device, SET_SIMULATION_TEST_OFF);
        return Err(error);
    }

    let stream_result = stream_telemetry(device, raw, &running, started);
    println!("Sending SET_SIMULATION_TEST_OFF (0x67)...");
    let stop_result = send_command(device, SET_SIMULATION_TEST_OFF);

    stream_result?;
    stop_result?;
    println!("Telemetry mode stopped.");
    Ok(())
}

fn run_telemetry_analysis(device: &HidDevice, options: &telemetry_analyzer::AnalyzerOptions) -> Result<()> {
    let running = Arc::new(AtomicBool::new(true));
    let signal_flag = Arc::clone(&running);
    ctrlc::set_handler(move || {
        signal_flag.store(false, Ordering::SeqCst);
    }).context("could not install Ctrl+C handler")?;

    println!("Sending SET_SIMULATION_TEST_ON (0x66)...");
    send_command(device, SET_SIMULATION_TEST_ON)?;
    let started = Instant::now();
    let start_result = wait_for_start_ack(device, false, started);
    if let Err(error) = start_result {
        eprintln!("Telemetry start failed: {error:#}");
        let _ = send_command(device, SET_SIMULATION_TEST_OFF);
        return Err(error);
    }

    let analysis_result = telemetry_analyzer::run(device, &running, options);
    println!("Sending SET_SIMULATION_TEST_OFF (0x67)...");
    let stop_result = send_command(device, SET_SIMULATION_TEST_OFF);
    analysis_result?;
    stop_result?;
    println!("Telemetry analysis stopped.");
    Ok(())
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy)]
struct KeyboardOptions {
    press_raw: u16,
    release_raw: u16,
    raw: bool,
}

#[cfg(target_os = "linux")]
impl Default for KeyboardOptions {
    fn default() -> Self {
        Self {
            press_raw: 50,   // 0.50 mm
            release_raw: 30, // 0.30 mm
            raw: false,
        }
    }
}

#[cfg(target_os = "linux")]
impl KeyboardOptions {
    fn parse(args: &[String]) -> Result<Self> {
        let mut options = Self::default();
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--raw" => options.raw = true,
                "--press-mm" | "--release-mm" => {
                    let flag = args[index].as_str();
                    let value = args
                        .get(index + 1)
                        .with_context(|| format!("{flag} requires a numeric value in millimetres"))?;
                    let mm: f32 = value
                        .parse()
                        .with_context(|| format!("invalid value for {flag}: {value}"))?;
                    if !mm.is_finite() || mm < 0.0 || mm > 6.0 {
                        bail!("{flag} must be between 0 and 6 mm");
                    }
                    let raw = (mm * 100.0).round() as u16;
                    if flag == "--press-mm" {
                        options.press_raw = raw;
                    } else {
                        options.release_raw = raw;
                    }
                    index += 1;
                }
                other => bail!("unknown keyboard option: {other}"),
            }
            index += 1;
        }

        if options.press_raw <= options.release_raw {
            bail!("--press-mm must be greater than --release-mm (hysteresis)");
        }
        Ok(options)
    }
}

/// Virtual Xbox 360 controls exposed by ViGEm/XInput.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum XboxControl {
    DpadUp = 0,
    DpadDown = 1,
    DpadLeft = 2,
    DpadRight = 3,
    Start = 4,
    Back = 5,
    LeftThumb = 6,
    RightThumb = 7,
    LeftShoulder = 8,
    RightShoulder = 9,
    Guide = 10,
    A = 11,
    B = 12,
    X = 13,
    Y = 14,
    LeftTrigger = 15,
    RightTrigger = 16,
}

impl XboxControl {
    pub(crate) const COUNT: usize = 17;
    pub(crate) const ALL: [Self; Self::COUNT] = [
        Self::DpadUp, Self::DpadDown, Self::DpadLeft, Self::DpadRight,
        Self::Start, Self::Back, Self::LeftThumb, Self::RightThumb,
        Self::LeftShoulder, Self::RightShoulder, Self::Guide,
        Self::A, Self::B, Self::X, Self::Y, Self::LeftTrigger, Self::RightTrigger,
    ];

    pub(crate) fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "dpad_up" | "up" => Ok(Self::DpadUp),
            "dpad_down" | "down" => Ok(Self::DpadDown),
            "dpad_left" | "left" => Ok(Self::DpadLeft),
            "dpad_right" | "right" => Ok(Self::DpadRight),
            "start" => Ok(Self::Start),
            "back" => Ok(Self::Back),
            "left_thumb" | "lthumb" | "ls" => Ok(Self::LeftThumb),
            "right_thumb" | "rthumb" | "rs" => Ok(Self::RightThumb),
            "left_shoulder" | "lb" => Ok(Self::LeftShoulder),
            "right_shoulder" | "rb" => Ok(Self::RightShoulder),
            "guide" | "home" => Ok(Self::Guide),
            "a" => Ok(Self::A),
            "b" => Ok(Self::B),
            "x" => Ok(Self::X),
            "y" => Ok(Self::Y),
            "left_trigger" | "lt" => Ok(Self::LeftTrigger),
            "right_trigger" | "rt" => Ok(Self::RightTrigger),
            other => bail!("unknown Xbox control '{other}'"),
        }
    }

    pub(crate) fn token(self) -> &'static str {
        match self {
            Self::DpadUp => "dpad_up", Self::DpadDown => "dpad_down",
            Self::DpadLeft => "dpad_left", Self::DpadRight => "dpad_right",
            Self::Start => "start", Self::Back => "back",
            Self::LeftThumb => "left_thumb", Self::RightThumb => "right_thumb",
            Self::LeftShoulder => "left_shoulder", Self::RightShoulder => "right_shoulder",
            Self::Guide => "guide", Self::A => "a", Self::B => "b", Self::X => "x", Self::Y => "y",
            Self::LeftTrigger => "lt", Self::RightTrigger => "rt",
        }
    }

    pub(crate) fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

#[derive(Debug, Clone, Copy)]
struct GamepadOptions {
    analog_map: [u8; 4],
    right_analog_map: [u8; 4],
    right_stick_enabled: bool,
    /// Per-Xbox-control physical IO Type 68 telemetry key index.
    button_map: [Option<u8>; XboxControl::COUNT],
    press_raw: u16,
    release_raw: u16,
    deadzone_raw: u16,
    full_stroke_raw: Option<u16>,
    raw: bool,
    trace_axes: bool,
    block_analog_keys: bool,
    control_port: Option<u16>,
    socd_mode: gamepad::SocdMode,
    response_curve: gamepad::ResponseCurve,
}

impl Default for GamepadOptions {
    fn default() -> Self {
        Self {
            analog_map: gamepad::DEFAULT_ANALOG_MAP,
            right_analog_map: gamepad::DEFAULT_RIGHT_STICK_MAP,
            right_stick_enabled: false,
            button_map: [None; XboxControl::COUNT],
            press_raw: 50,
            release_raw: 30,
            deadzone_raw: 30,
            full_stroke_raw: None,
            raw: false,
            trace_axes: false,
            block_analog_keys: true,
            control_port: None,
            socd_mode: gamepad::SocdMode::Subtract,
            response_curve: gamepad::ResponseCurve::Linear,
        }
    }
}

fn parse_button_map(value: &str) -> Result<[Option<u8>; XboxControl::COUNT]> {
    let mut map = [None; XboxControl::COUNT];
    let value = value.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("none") {
        return Ok(map);
    }

    let mut seen_keys = [false; 256];
    for entry in value.split(',').map(str::trim).filter(|entry| !entry.is_empty()) {
        let (key_text, control_text) = entry
            .split_once('=')
            .with_context(|| format!("invalid button mapping '{entry}'; expected KEY_INDEX=CONTROL"))?;
        let key_index: u8 = key_text.trim().parse()
            .with_context(|| format!("invalid Type68 key index in mapping '{entry}'"))?;
        let key = keymap::by_index(key_index)
            .with_context(|| format!("key index {key_index} is not in the known Type68 key map"))?;
        if seen_keys[key_index as usize] {
            bail!("physical key '{}' is assigned to more than one Xbox control", key.name);
        }
        seen_keys[key_index as usize] = true;

        let control = XboxControl::parse(control_text)?;
        let slot = control as usize;
        if map[slot].is_some() {
            bail!("Xbox control '{}' is assigned more than once", control.token());
        }
        map[slot] = Some(key_index);
    }
    Ok(map)
}

fn validate_button_map(
    button_map: &[Option<u8>; XboxControl::COUNT],
    analog_map: [u8; 4],
    right_stick_enabled: bool,
    right_analog_map: [u8; 4],
) -> Result<()> {
    let right_map = right_stick_enabled.then_some(right_analog_map);

    if let Some(right_map) = right_map {
        for index in right_map {
            if analog_map.contains(&index) {
                let key = keymap::by_index(index).map(|entry| entry.name).unwrap_or("?");
                bail!("physical key '{key}' cannot be shared by the left and right analog sticks");
            }
        }
    }

    let mut seen_keys = [false; 256];
    for (slot, key_index) in button_map.iter().enumerate() {
        let Some(key_index) = key_index else { continue };
        let key = keymap::by_index(*key_index)
            .with_context(|| format!("button map key index {key_index} is not supported"))?;
        if analog_map.contains(key_index)
            || right_map.map(|mapping| mapping.contains(key_index)).unwrap_or(false)
        {
            let control = XboxControl::from_index(slot).map(XboxControl::token).unwrap_or("?");
            bail!("physical key '{}' cannot control both an analog stick and Xbox '{control}'", key.name);
        }
        if seen_keys[*key_index as usize] {
            bail!("physical key '{}' is assigned to more than one Xbox control", key.name);
        }
        seen_keys[*key_index as usize] = true;
    }
    Ok(())
}

#[cfg(test)]
mod xbox_button_map_tests {
    use super::*;

    #[test]
    fn parses_multiple_distinct_keyboard_to_xbox_bindings() {
        let map = parse_button_map("83=y,66=a,17=dpad_up").unwrap();
        assert_eq!(map[XboxControl::Y as usize], Some(83));
        assert_eq!(map[XboxControl::A as usize], Some(66));
        assert_eq!(map[XboxControl::DpadUp as usize], Some(17));
    }

    #[test]
    fn rejects_one_physical_key_assigned_to_two_xbox_controls() {
        assert!(parse_button_map("83=a,83=b").is_err());
    }

    #[test]
    fn rejects_one_xbox_control_assigned_more_than_once() {
        assert!(parse_button_map("83=a,66=a").is_err());
    }

    #[test]
    fn rejects_keyboard_key_reused_by_analog_stick() {
        let map = parse_button_map("34=a").unwrap();
        assert!(validate_button_map(&map, gamepad::DEFAULT_ANALOG_MAP, false, gamepad::DEFAULT_RIGHT_STICK_MAP).is_err());
    }

    #[test]
    fn rejects_unknown_type68_key_indices() {
        assert!(parse_button_map("250=a").is_err());
    }

    #[test]
    fn allows_space_as_a_digital_xbox_button() {
        let map = parse_button_map("83=y").unwrap();
        assert!(validate_button_map(&map, gamepad::DEFAULT_ANALOG_MAP, false, gamepad::DEFAULT_RIGHT_STICK_MAP).is_ok());
    }

    #[test]
    fn accepts_distinct_analog_trigger_sensor_bindings() {
        let map = parse_button_map("17=lt,18=rt").unwrap();
        assert_eq!(map[XboxControl::LeftTrigger as usize], Some(17));
        assert_eq!(map[XboxControl::RightTrigger as usize], Some(18));
        assert!(validate_button_map(&map, gamepad::DEFAULT_ANALOG_MAP, false, gamepad::DEFAULT_RIGHT_STICK_MAP).is_ok());
    }

    #[test]
    fn arrow_keys_are_reserved_only_when_right_stick_is_enabled() {
        let map = parse_button_map("90=dpad_up").unwrap();
        assert!(validate_button_map(&map, gamepad::DEFAULT_ANALOG_MAP, false, gamepad::DEFAULT_RIGHT_STICK_MAP).is_ok());
        assert!(validate_button_map(&map, gamepad::DEFAULT_ANALOG_MAP, true, gamepad::DEFAULT_RIGHT_STICK_MAP).is_err());
    }

    #[test]
    fn left_and_right_stick_mappings_must_not_overlap() {
        let overlap = [gamepad::INDEX_UP, gamepad::INDEX_A, gamepad::INDEX_S, gamepad::INDEX_D];
        assert!(validate_button_map(&[None; XboxControl::COUNT], overlap, true, gamepad::DEFAULT_RIGHT_STICK_MAP).is_err());
    }

    #[test]
    fn custom_right_stick_mapping_is_accepted_and_validated() {
        let custom = parse_right_analog_map("35,36,37,38").unwrap();
        assert_eq!(custom, [35, 36, 37, 38]);
        assert!(parse_right_analog_map("35,36,36,38").is_err());
        assert!(parse_right_analog_map("35,36,37").is_err());
        assert!(validate_button_map(&[None; XboxControl::COUNT], gamepad::DEFAULT_ANALOG_MAP, true, custom).is_ok());
    }

    #[test]
    fn custom_right_stick_mapping_cannot_overlap_left_or_xbox_bindings() {
        let overlap_left = [35, gamepad::INDEX_A, 37, 38];
        assert!(validate_button_map(&[None; XboxControl::COUNT], gamepad::DEFAULT_ANALOG_MAP, true, overlap_left).is_err());

        let mut buttons = [None; XboxControl::COUNT];
        buttons[XboxControl::A as usize] = Some(35);
        assert!(validate_button_map(&buttons, gamepad::DEFAULT_ANALOG_MAP, true, [35, 36, 37, 38]).is_err());
    }
}

fn parse_analog_map(value: &str) -> Result<[u8; 4]> {
    parse_directional_map(value, "--analog-map")
}

fn parse_right_analog_map(value: &str) -> Result<[u8; 4]> {
    parse_directional_map(value, "--right-analog-map")
}

fn parse_directional_map(value: &str, flag: &str) -> Result<[u8; 4]> {
    let parsed = value
        .split(',')
        .map(|part| part.trim().parse::<u8>().with_context(|| format!("invalid key index in {flag}: '{part}'")))
        .collect::<Result<Vec<_>>>()?;
    if parsed.len() != 4 {
        bail!("{flag} requires exactly four comma-separated firmware indices: forward,left,back,right");
    }
    let map: [u8; 4] = parsed.try_into().map_err(|_| anyhow::anyhow!("{flag} requires exactly four indices"))?;
    for (position, index) in map.iter().enumerate() {
        let mapping = keymap::by_index(*index)
            .with_context(|| format!("firmware key index {index} is not present in the known Type68 key map"))?;
        // Avoid assigning OS modifiers or Space as an analog direction. Those
        // keys have global side effects or are reserved for the action mapping.
        if matches!(*index, 64 | 75 | 80 | 81 | 82 | 83 | 84 | 87) {
            bail!("{} cannot be assigned as an analog direction; choose a regular key", mapping.name);
        }
        if map[..position].contains(index) {
            bail!("{flag} contains duplicate key index {index} ({})", mapping.name);
        }
    }
    Ok(map)
}

impl GamepadOptions {
    fn parse(args: &[String]) -> Result<Self> {
        let mut options = Self::default();
        let mut index = 0;
        while index < args.len() {
            match args[index].as_str() {
                "--analog-map" => {
                    let value = args.get(index + 1).context("--analog-map requires forward,left,back,right key indices")?;
                    options.analog_map = parse_analog_map(value)?;
                    index += 1;
                }
                "--right-analog-map" => {
                    let value = args.get(index + 1).context("--right-analog-map requires forward,left,back,right key indices")?;
                    options.right_analog_map = parse_right_analog_map(value)?;
                    index += 1;
                }
                "--raw" => options.raw = true,
                "--trace-axes" => options.trace_axes = true,
                "--no-block-keys" => options.block_analog_keys = false,
                "--right-stick" => options.right_stick_enabled = true,
                "--button-map" => {
                    let value = args.get(index + 1).context("--button-map requires KEY_INDEX=CONTROL pairs or 'none'")?;
                    options.button_map = parse_button_map(value)?;
                    index += 1;
                }
                // Backward-compatible flags from earlier Control Center versions.
                "--space-as-y" => {
                    options.button_map = [None; XboxControl::COUNT];
                    options.button_map[XboxControl::Y as usize] = Some(83);
                }
                "--space-as-button" => {
                    let value = args.get(index + 1).context("--space-as-button requires A, B, X, or Y")?;
                    let control = XboxControl::parse(value)?;
                    if !matches!(control, XboxControl::A | XboxControl::B | XboxControl::X | XboxControl::Y) {
                        bail!("--space-as-button only accepts A, B, X, or Y");
                    }
                    options.button_map = [None; XboxControl::COUNT];
                    options.button_map[control as usize] = Some(83);
                    index += 1;
                }
                "--control-port" => {
                    let value = args.get(index + 1).context("--control-port requires a TCP port")?;
                    let port: u16 = value.parse().context("--control-port must be an integer from 1 to 65535")?;
                    if port == 0 { bail!("--control-port must be between 1 and 65535"); }
                    options.control_port = Some(port);
                    index += 1;
                }
                "--socd" => {
                    let value = args.get(index + 1).context("--socd requires subtract, neutral, or last")?;
                    options.socd_mode = match value.as_str() {
                        "subtract" => gamepad::SocdMode::Subtract,
                        "neutral" => gamepad::SocdMode::Neutral,
                        "last" => gamepad::SocdMode::Last,
                        other => bail!("invalid --socd mode '{other}'; use subtract, neutral, or last"),
                    };
                    index += 1;
                }
                "--curve" => {
                    let value = args.get(index + 1).context("--curve requires linear, precision, or responsive")?;
                    options.response_curve = match value.as_str() {
                        "linear" => gamepad::ResponseCurve::Linear,
                        "precision" => gamepad::ResponseCurve::Precision,
                        "responsive" => gamepad::ResponseCurve::Responsive,
                        other => bail!("invalid --curve mode '{other}'; use linear, precision, or responsive"),
                    };
                    index += 1;
                }
                "--press-mm" | "--release-mm" | "--deadzone-mm" | "--full-mm" => {
                    let flag = args[index].as_str();
                    let value = args
                        .get(index + 1)
                        .with_context(|| format!("{flag} requires a numeric value in millimetres"))?;
                    let mm: f32 = value
                        .parse()
                        .with_context(|| format!("invalid value for {flag}: {value}"))?;
                    if !mm.is_finite() || mm < 0.0 || mm > 6.0 {
                        bail!("{flag} must be between 0 and 6 mm");
                    }
                    let raw = (mm * 100.0).round() as u16;
                    match flag {
                        "--press-mm" => options.press_raw = raw,
                        "--release-mm" => options.release_raw = raw,
                        "--deadzone-mm" => options.deadzone_raw = raw,
                        "--full-mm" => {
                            if raw == 0 {
                                bail!("--full-mm must be greater than 0");
                            }
                            options.full_stroke_raw = Some(raw);
                        }
                        _ => unreachable!(),
                    }
                    index += 1;
                }
                other => bail!("unknown gamepad option: {other}"),
            }
            index += 1;
        }

        if options.press_raw <= options.release_raw {
            bail!("--press-mm must be greater than --release-mm (hysteresis)");
        }
        if let Some(full) = options.full_stroke_raw {
            if full <= options.deadzone_raw {
                bail!("--full-mm must be greater than --deadzone-mm");
            }
        }
        validate_button_map(
            &options.button_map,
            options.analog_map,
            options.right_stick_enabled,
            options.right_analog_map,
        )?;
        Ok(options)
    }
}

#[cfg(target_os = "linux")]
struct KeyboardState {
    pressed_indices: HashSet<u8>,
}

#[cfg(target_os = "linux")]
impl KeyboardState {
    fn new() -> Self {
        Self { pressed_indices: HashSet::new() }
    }

    fn handle_frame(
        &mut self,
        frame: telemetry::TelemetryFrame,
        keyboard: &mut uinput::UinputKeyboard,
        options: KeyboardOptions,
    ) -> Result<()> {
        let Some(mapping) = keymap::by_index(frame.key_index) else {
            return Ok(());
        };

        if !self.pressed_indices.contains(&frame.key_index)
            && frame.stroke_raw >= options.press_raw
        {
            keyboard.emit_key(mapping.keycode, 1)?;
            self.pressed_indices.insert(frame.key_index);
            println!(
                "DOWN {:<22} index={:>3} stroke={:.2} mm",
                mapping.name,
                frame.key_index,
                frame.stroke_mm()
            );
        } else if self.pressed_indices.contains(&frame.key_index)
            && frame.stroke_raw <= options.release_raw
        {
            keyboard.emit_key(mapping.keycode, 0)?;
            self.pressed_indices.remove(&frame.key_index);
            println!(
                "UP   {:<22} index={:>3} stroke={:.2} mm",
                mapping.name,
                frame.key_index,
                frame.stroke_mm()
            );
        }
        Ok(())
    }

    fn release_all(&mut self, keyboard: &mut uinput::UinputKeyboard) -> Result<()> {
        let pending: Vec<u8> = self.pressed_indices.drain().collect();
        for key_index in pending {
            if let Some(mapping) = keymap::by_index(key_index) {
                keyboard.emit_key(mapping.keycode, 0)?;
                println!("UP   {:<22} index={:>3} (shutdown)", mapping.name, key_index);
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn run_keyboard(device: &HidDevice, options: KeyboardOptions) -> Result<()> {
    // Grab the physical evdev keyboard so the original HID events do not
    // arrive alongside the virtual keyboard events.
    let _physical_grabs: Vec<File> = evdev_grab::grab_physical_keyboard()?;

    let keycodes: Vec<u16> = keymap::MAPPINGS.iter().map(|mapping| mapping.keycode).collect();
    let mut virtual_keyboard = uinput::UinputKeyboard::create(&keycodes)?;
    println!(
        "Virtual keyboard created. Press threshold={:.2} mm, release threshold={:.2} mm.",
        options.press_raw as f32 / 100.0,
        options.release_raw as f32 / 100.0
    );
    println!("Physical keyboard events are grabbed; Ctrl+C releases held keys and restores the physical device.");

    let running = Arc::new(AtomicBool::new(true));
    let signal_flag = Arc::clone(&running);
    ctrlc::set_handler(move || {
        signal_flag.store(false, Ordering::SeqCst);
    })
    .context("could not install Ctrl+C handler")?;

    let started = Instant::now();
    println!("Sending SET_SIMULATION_TEST_ON (0x66)...");
    send_command(device, SET_SIMULATION_TEST_ON)?;

    if let Err(error) = wait_for_start_ack(device, options.raw, started) {
        eprintln!("Telemetry start failed: {error:#}");
        let _ = send_command(device, SET_SIMULATION_TEST_OFF);
        return Err(error);
    }

    let mut state = KeyboardState::new();
    let stream_result = stream_as_keyboard(
        device,
        &mut virtual_keyboard,
        &mut state,
        options,
        &running,
    );

    println!("Sending SET_SIMULATION_TEST_OFF (0x67)...");
    let stop_result = send_command(device, SET_SIMULATION_TEST_OFF);
    let release_result = state.release_all(&mut virtual_keyboard);

    stream_result?;
    stop_result?;
    release_result?;
    println!("Telemetry stopped; physical keyboard grab released.");
    Ok(())
}

#[cfg(target_os = "linux")]
struct GamepadState {
    analog: gamepad::DirectionalAxes,
    keyboard: KeyboardState,
    last_axes: (i32, i32),
}

#[cfg(target_os = "linux")]
impl GamepadState {
    fn new(mapping: [u8; 4], response_curve: gamepad::ResponseCurve) -> Self {
        let mut analog = gamepad::DirectionalAxes::with_mapping(mapping);
        analog.set_response_curve(response_curve);
        Self {
            analog,
            keyboard: KeyboardState::new(),
            last_axes: (0, 0),
        }
    }

    fn handle_frame(
        &mut self,
        frame: telemetry::TelemetryFrame,
        keyboard: &mut uinput::UinputKeyboard,
        pad: &mut uinput_gamepad::UinputGamepad,
        options: GamepadOptions,
    ) -> Result<()> {
        if let Some((x, y)) = self.analog.update_with_socd(
            frame,
            options.deadzone_raw,
            options.full_stroke_raw,
            options.socd_mode,
        ) {
            if options.trace_axes && self.last_axes != (x, y) {
                println!(
                    "AXIS input_index={} stroke={:.2} mm -> X={} Y={}",
                    frame.key_index, frame.stroke_mm(), x, y
                );
            }
            self.last_axes = (x, y);
            pad.emit_axes(x, y)?;
        } else {
            self.keyboard.handle_frame(
                frame,
                keyboard,
                KeyboardOptions {
                    press_raw: options.press_raw,
                    release_raw: options.release_raw,
                    raw: options.raw,
                },
            )?;
        }
        Ok(())
    }

    fn expire_stale(
        &mut self,
        pad: &mut uinput_gamepad::UinputGamepad,
        options: GamepadOptions,
        now: Instant,
    ) -> Result<()> {
        if let Some((x, y)) = self.analog.expire_stale_with_socd(
            now,
            options.deadzone_raw,
            options.socd_mode,
        ) {
            if options.trace_axes && self.last_axes != (x, y) {
                println!("AXIS stale-timeout -> X={} Y={}", x, y);
            }
            self.last_axes = (x, y);
            pad.emit_axes(x, y)?;
        }
        Ok(())
    }

    fn release_all(&mut self, keyboard: &mut uinput::UinputKeyboard) -> Result<()> {
        self.keyboard.release_all(keyboard)
    }
}

#[cfg(target_os = "linux")]
fn run_gamepad(device: &HidDevice, options: GamepadOptions) -> Result<()> {
    if options.right_stick_enabled {
        bail!("--right-stick is currently available only in the Windows XInput backend");
    }
    // Capture the physical keyboard to avoid duplicate HID keyboard events.
    let _physical_grabs: Vec<File> = evdev_grab::grab_physical_keyboard()?;

    let keycodes: Vec<u16> = keymap::MAPPINGS
        .iter()
        .filter(|mapping| !gamepad::is_analog_index_in(mapping.index, options.analog_map))
        .map(|mapping| mapping.keycode)
        .collect();
    let mut virtual_keyboard = uinput::UinputKeyboard::create(&keycodes)?;
    let mut virtual_gamepad = uinput_gamepad::UinputGamepad::create()?;

    println!("Virtual analog gamepad created: {:?} -> left stick (ABS_X/ABS_Y).", options.analog_map.map(|index| keymap::by_index(index).map(|key| key.name).unwrap_or("?")));
    println!("Only the four configured keys feed the stick; arrows remain native unless explicitly selected.");
    println!("Other mapped keys are forwarded through a separate virtual keyboard.");
    println!(
        "Analog deadzone={:.2} mm, stale-sensor timeout={:.0} ms, full travel={}; digital press/release={:.2}/{:.2} mm.",
        options.deadzone_raw as f32 / 100.0,
        gamepad::DIRECTIONAL_STREAM_IDLE_TIMEOUT.as_secs_f32() * 1000.0,
        options.full_stroke_raw
            .map(|raw| format!("{:.2} mm (manual)", raw as f32 / 100.0))
            .unwrap_or_else(|| "sensor maxStroke (automatic)".to_string()),
        options.press_raw as f32 / 100.0,
        options.release_raw as f32 / 100.0,
    );
    println!("Physical keyboard events are grabbed; stop with Ctrl+C from the laptop keyboard or another terminal.");

    let running = Arc::new(AtomicBool::new(true));
    let signal_flag = Arc::clone(&running);
    ctrlc::set_handler(move || {
        signal_flag.store(false, Ordering::SeqCst);
    })
    .context("could not install Ctrl+C handler")?;

    let started = Instant::now();
    println!("Sending SET_SIMULATION_TEST_ON (0x66)...");
    send_command(device, SET_SIMULATION_TEST_ON)?;

    if let Err(error) = wait_for_start_ack(device, options.raw, started) {
        eprintln!("Telemetry start failed: {error:#}");
        let _ = send_command(device, SET_SIMULATION_TEST_OFF);
        return Err(error);
    }

    let mut state = GamepadState::new(options.analog_map, options.response_curve);
    let stream_result = stream_as_gamepad(
        device,
        &mut virtual_keyboard,
        &mut virtual_gamepad,
        &mut state,
        options,
        &running,
    );

    println!("Sending SET_SIMULATION_TEST_OFF (0x67)...");
    let stop_result = send_command(device, SET_SIMULATION_TEST_OFF);
    let release_result = state.release_all(&mut virtual_keyboard);
    let center_result = virtual_gamepad.emit_axes(0, 0);

    stream_result?;
    stop_result?;
    release_result?;
    center_result?;
    println!("Telemetry stopped; axes centered and physical keyboard grab released.");
    Ok(())
}

#[cfg(target_os = "linux")]
fn stream_as_gamepad(
    device: &HidDevice,
    keyboard: &mut uinput::UinputKeyboard,
    pad: &mut uinput_gamepad::UinputGamepad,
    state: &mut GamepadState,
    options: GamepadOptions,
    running: &AtomicBool,
) -> Result<()> {
    let mut buffer = [0u8; 65];
    let mut telemetry_count: u64 = 0;
    let mut other_count: u64 = 0;

    println!("Listening. Move the four configured keys through their travel to control the virtual left stick.");
    while running.load(Ordering::SeqCst) {
        let Some(report) = hid::read_report(device, &mut buffer, 100)? else {
            state.expire_stale(pad, options, Instant::now())?;
            continue;
        };

        if let Some(frame) = telemetry::decode(&report) {
            telemetry_count += 1;
            state.handle_frame(frame, keyboard, pad, options)?;
            state.expire_stale(pad, options, Instant::now())?;
        } else {
            other_count += 1;
            if options.raw {
                println!("RX {}", hex_bytes(&report));
            }
        }
    }

    println!("Stopped. Received {telemetry_count} telemetry frames and {other_count} other reports.");
    Ok(())
}

#[cfg(target_os = "linux")]
fn stream_as_keyboard(
    device: &HidDevice,
    keyboard: &mut uinput::UinputKeyboard,
    state: &mut KeyboardState,
    options: KeyboardOptions,
    running: &AtomicBool,
) -> Result<()> {
    let mut buffer = [0u8; 65];
    let mut telemetry_count: u64 = 0;
    let mut other_count: u64 = 0;

    println!("Listening. Type normally; Ctrl+C to stop.");
    while running.load(Ordering::SeqCst) {
        let Some(report) = hid::read_report(device, &mut buffer, 100)? else {
            continue;
        };

        if let Some(frame) = telemetry::decode(&report) {
            telemetry_count += 1;
            state.handle_frame(frame, keyboard, options)?;
        } else {
            other_count += 1;
            if options.raw {
                println!("RX {}", hex_bytes(&report));
            }
        }
    }

    println!("Stopped. Received {telemetry_count} telemetry frames and {other_count} other reports.");
    Ok(())
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod analog_map_tests {
    use super::*;

    #[test]
    fn default_wasd_map_is_valid() {
        assert_eq!(parse_analog_map("34,49,50,51").unwrap(), gamepad::DEFAULT_ANALOG_MAP);
    }

    #[test]
    fn arrow_keys_can_be_selected_explicitly() {
        assert_eq!(parse_analog_map("90,88,89,91").unwrap(), [90, 88, 89, 91]);
    }

    #[test]
    fn duplicate_or_modifier_keys_are_rejected() {
        assert!(parse_analog_map("34,49,50,34").is_err());
        assert!(parse_analog_map("34,49,50,83").is_err());
        assert!(parse_analog_map("34,49,50").is_err());
    }

    #[test]
    fn response_curve_cli_supports_all_presets_and_defaults_to_linear() {
        assert_eq!(GamepadOptions::parse(&[]).unwrap().response_curve, gamepad::ResponseCurve::Linear);
        assert_eq!(GamepadOptions::parse(&["--curve".into(), "precision".into()]).unwrap().response_curve, gamepad::ResponseCurve::Precision);
        assert_eq!(GamepadOptions::parse(&["--curve".into(), "responsive".into()]).unwrap().response_curve, gamepad::ResponseCurve::Responsive);
        assert!(GamepadOptions::parse(&["--curve".into(), "wat".into()]).is_err());
    }

    #[test]
    fn right_stick_is_opt_in_for_the_cli() {
        assert!(!GamepadOptions::parse(&[]).unwrap().right_stick_enabled);
        let options = GamepadOptions::parse(&["--right-stick".to_string()]).unwrap();
        assert!(options.right_stick_enabled);
    }
}

#[cfg(test)]
mod default_diagnostics_tests {
    use super::GamepadOptions;

    #[test]
    fn gamepad_diagnostics_are_disabled_by_default() {
        assert!(!GamepadOptions::default().trace_axes);
    }
}
