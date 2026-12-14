//! Windows gamepad backend.
//!
//! Reads vendor-HID telemetry, publishes an Xbox 360/XInput controller through
//! ViGEmBus, and suppresses only configured analog-direction and Xbox-button keys.
//! LT/RT are populated from continuous Hall travel, not digital key edges.

use anyhow::{bail, Context, Result};
use hidapi::HidDevice;
use std::ffi::c_void;
use std::ptr;
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    mpsc, Arc, OnceLock,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use vigem_client::{Client, TargetId, Xbox360Wired, XGamepad};

use crate::gamepad::{self, DirectionalAxes};
use crate::protocol::{SET_SIMULATION_TEST_OFF, SET_SIMULATION_TEST_ON};
use crate::telemetry;
use crate::{send_command, wait_for_start_ack, GamepadOptions, XboxControl};

const AXIS_MAX: i32 = 32_767;

// Xbox360Wired is generic over the owner/borrower of the ViGEm Client.
// This backend constructs it with an owned Client, so make that concrete type explicit.
type VirtualXbox360 = Xbox360Wired<Client>;

pub fn run_gamepad(device: &HidDevice, options: GamepadOptions) -> Result<()> {
    let client = Client::connect().context(
        "could not connect to ViGEmBus; install the official ViGEmBus 1.22.0 driver, reboot if requested, and retry",
    )?;
    let mut pad = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
    pad.plugin()
        .context("could not create the virtual Xbox 360 controller through ViGEmBus")?;
    pad.wait_ready()
        .context("ViGEmBus created the controller but it did not become ready")?;

    // Configure the per-key keyboard -> Xbox button map before installing the global hook.
    configure_analog_key_mapping(options.analog_map, options.right_analog_map, options.right_stick_enabled);
    configure_trigger_key_mapping([
        options.button_map[XboxControl::LeftTrigger as usize],
        options.button_map[XboxControl::RightTrigger as usize],
    ]);
    let (trigger_tx, trigger_rx) = mpsc::channel::<(usize, bool)>();
    TRIGGER_EVENT_SENDER
        .set(trigger_tx)
        .map_err(|_| anyhow::anyhow!("trigger event channel was already initialized"))?;
    let button_bindings: Vec<(u8, XboxControl)> = XboxControl::ALL
        .iter()
        .filter_map(|control| options.button_map[*control as usize].map(|key| (key, *control)))
        .collect();
    BUTTON_KEY_MAPPING
        .set(button_bindings)
        .map_err(|_| anyhow::anyhow!("Xbox button mapping was already initialized"))?;
    let (button_tx, button_rx) = mpsc::channel::<(XboxControl, bool)>();
    BUTTON_EVENT_SENDER
        .set(button_tx)
        .map_err(|_| anyhow::anyhow!("Xbox button event channel was already initialized"))?;
    BLOCK_ANALOG_KEYS_ENABLED.store(options.block_analog_keys, Ordering::SeqCst);

    let hook_needed = options.block_analog_keys || options.button_map.iter().any(Option::is_some);
    let _keyboard_hook = if hook_needed {
        Some(KeyboardHook::install()?)
    } else {
        println!("WARNING: no keyboard hook is active; selected keys remain native.");
        None
    };

    println!("Virtual Xbox 360 controller created through ViGEmBus (XInput).");
    println!(
        "Analog directions: Forward={}, Left={}, Backward={}, Right={}; all other physical keys (including arrows by default) remain native.",
        analog_key_name(0), analog_key_name(1), analog_key_name(2), analog_key_name(3)
    );
    for control in XboxControl::ALL {
        if let Some(key_index) = options.button_map[control as usize] {
            let key_name = crate::keymap::by_index(key_index).map(|key| key.name).unwrap_or("?");
            if matches!(control, XboxControl::LeftTrigger | XboxControl::RightTrigger) {
                println!("Physical {} -> analog Xbox {} trigger (Hall travel -> 0..255; native key suppressed).", key_name, control.token());
            } else {
                println!("Physical {} -> virtual Xbox {} button (native key suppressed).", key_name, control.token());
            }
        }
    }
    println!(
        "Analog deadzone={:.2} mm, full travel={}; SOCD={:?}; analog key blocking={}",
        options.deadzone_raw as f32 / 100.0,
        options
            .full_stroke_raw
            .map(|raw| format!("{:.2} mm (manual)", raw as f32 / 100.0))
            .unwrap_or_else(|| "sensor maxStroke (automatic)".to_string()),
        options.socd_mode,
        if options.block_analog_keys { "enabled" } else { "disabled" },
    );
    println!("Press Ctrl+C to stop; the virtual controller will be unplugged and the keyboard hook removed.");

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

    let control_thread = match options.control_port {
        Some(port) => match start_control_listener(port, Arc::clone(&running)) {
            Ok(handle) => Some(handle),
            Err(error) => {
                let _ = send_command(device, SET_SIMULATION_TEST_OFF);
                let _ = update_gamepad(&mut pad, (0, 0), (0, 0), &[false; XboxControl::COUNT], &[0; 2]);
                return Err(error);
            }
        },
        None => None,
    };

    let stream_result = stream_axes(device, &mut pad, options, &running, &button_rx, &trigger_rx);
    // Also let the control-listener thread exit if the HID stream fails.
    running.store(false, Ordering::SeqCst);
    if let Some(handle) = control_thread {
        let _ = handle.join();
    }

    println!("Sending SET_SIMULATION_TEST_OFF (0x67)...");
    let stop_result = send_command(device, SET_SIMULATION_TEST_OFF);
    let center_result = update_gamepad(&mut pad, (0, 0), (0, 0), &[false; XboxControl::COUNT], &[0; 2]);

    stream_result?;
    stop_result?;
    center_result?;
    println!("Telemetry stopped; XInput axes centered. Virtual controller will be removed on exit.");
    Ok(())
}

fn stream_axes(
    device: &HidDevice,
    pad: &mut VirtualXbox360,
    options: GamepadOptions,
    running: &AtomicBool,
    button_events: &mpsc::Receiver<(XboxControl, bool)>,
    trigger_events: &mpsc::Receiver<(usize, bool)>,
) -> Result<()> {
    let mut buffer = [0u8; 65];
    let mut left_axes = DirectionalAxes::with_mapping(options.analog_map);
    left_axes.set_external_key_state_tracking(options.block_analog_keys);
    let mut right_axes = DirectionalAxes::with_mapping(options.right_analog_map);
    // Match the left stick: when analog-key blocking is enabled, physical
    // KeyDown/KeyUp events own direction lifetime and prevent stale HID frames
    // from reactivating a key after it has been released.
    right_axes.set_external_key_state_tracking(options.block_analog_keys);
    let mut last_left_axes = (0, 0);
    let mut last_right_axes = (0, 0);
    let mut button_states = [false; XboxControl::COUNT];
    let mut trigger_values = [0u8; 2];
    let mut last_key_states = analog_key_states();
    let mut trigger_waiting_for_zero = [false; 2];
    let mut telemetry_count = 0u64;
    let mut other_count = 0u64;

    println!("Listening for Hall telemetry. Use the configured movement keys to control the Xbox left stick.");
    if options.right_stick_enabled {
        println!("Right stick enabled: Up={}, Left={}, Down={}, Right={}.", analog_key_name(4), analog_key_name(5), analog_key_name(6), analog_key_name(7));
    } else {
        println!("Right stick disabled; arrow keys remain native.");
    }
    if options.block_analog_keys {
        println!("Physical key up/down events are tracked; selected analog keys are suppressed and key-up immediately centers their sensor.");
        println!("For the full analog range, set movement-key actuation as low as practical in IO Hub (ideally near 0.15 mm).");
    }

    while running.load(Ordering::SeqCst) {
        let report = crate::hid::read_report(device, &mut buffer, 5)?;
        let now = Instant::now();

        for (trigger_slot, is_down) in trigger_events.try_iter() {
            if trigger_slot >= 2 { continue; }
            let label = if trigger_slot == 0 { "LT" } else { "RT" };
            if is_down {
                trigger_waiting_for_zero[trigger_slot] = false;
                if options.trace_axes { println!("TRIGGER KEY {label} down; analog samples enabled"); }
            } else {
                trigger_waiting_for_zero[trigger_slot] = true;
                if trigger_values[trigger_slot] != 0 {
                    trigger_values[trigger_slot] = 0;
                    update_gamepad(pad, last_left_axes, last_right_axes, &button_states, &trigger_values)?;
                }
                if options.trace_axes { println!("TRIGGER KEY {label} up -> forced 0/255; waiting for sensor zero"); }
            }
        }

        if let Some(report) = report {
            if let Some(frame) = telemetry::decode(&report) {
                telemetry_count += 1;
                let left_slot = analog_key_slot(frame.key_index, options.analog_map);
                let right_slot = if options.right_stick_enabled {
                    analog_key_slot(frame.key_index, options.right_analog_map).map(|slot| slot + 4)
                } else { None };
                let frame_key_states = if options.block_analog_keys { analog_key_states() } else { [true; 8] };
                // Both sticks use the same physical key-state guard. This is
                // essential on key-up: late/non-zero Hall samples must not
                // reactivate a direction after the physical key was released.
                let accept_left_frame = gamepad::directional_frame_allowed(
                    left_slot,
                    options.block_analog_keys,
                    frame_key_states,
                );
                let accept_right_frame = gamepad::directional_frame_allowed(
                    right_slot,
                    options.block_analog_keys,
                    frame_key_states,
                );

                if accept_left_frame {
                    if let Some((x, y)) = left_axes.update_with_socd(frame, options.deadzone_raw, options.full_stroke_raw, options.socd_mode) {
                        if options.trace_axes && last_left_axes != (x, y) {
                            println!("LEFT AXIS input_index={} stroke={:.2} mm -> X={} Y={} (XInput Y={})", frame.key_index, frame.stroke_mm(), x, y, -y);
                        }
                        if last_left_axes != (x, y) {
                            update_gamepad(pad, (x, y), last_right_axes, &button_states, &trigger_values)?;
                            last_left_axes = (x, y);
                        }
                    }
                }
                if accept_right_frame {
                    if let Some((x, y)) = right_axes.update_with_socd(frame, options.deadzone_raw, options.full_stroke_raw, options.socd_mode) {
                        if options.trace_axes && last_right_axes != (x, y) {
                            println!("RIGHT AXIS input_index={} stroke={:.2} mm -> RX={} RY={} (XInput RY={})", frame.key_index, frame.stroke_mm(), x, y, -y);
                        }
                        if last_right_axes != (x, y) {
                            update_gamepad(pad, last_left_axes, (x, y), &button_states, &trigger_values)?;
                            last_right_axes = (x, y);
                        }
                    }
                }

                if let Some(trigger_slot) = trigger_slot(frame.key_index, options.button_map) {
                    let label = if trigger_slot == 0 { "LT" } else { "RT" };
                    let was_waiting_for_zero = trigger_waiting_for_zero[trigger_slot];
                    if !trigger_sample_allowed(&mut trigger_waiting_for_zero[trigger_slot], frame.stroke_raw, options.deadzone_raw) {
                        if options.trace_axes { println!("TRIGGER {label} ignored delayed sample: {} raw while waiting for zero", frame.stroke_raw); }
                    } else {
                        if was_waiting_for_zero && options.trace_axes { println!("TRIGGER {label} sensor returned to zero ({} raw); re-armed", frame.stroke_raw); }
                        let value = gamepad::normalize_trigger_value(frame.stroke_raw, frame.max_stroke_raw, options.full_stroke_raw, options.deadzone_raw);
                        if trigger_values[trigger_slot] != value {
                            trigger_values[trigger_slot] = value;
                            update_gamepad(pad, last_left_axes, last_right_axes, &button_states, &trigger_values)?;
                            if options.trace_axes { println!("TRIGGER {label} index={} stroke={:.2} mm raw={} max={} -> {value}/255 (LT={}/255 RT={}/255)", frame.key_index, frame.stroke_mm(), frame.stroke_raw, frame.max_stroke_raw, trigger_values[0], trigger_values[1]); }
                        }
                    }
                }
            } else {
                other_count += 1;
                if options.raw { println!("RX {}", report.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")); }
            }
        }

        if options.block_analog_keys {
            let key_states = analog_key_states();
            for slot in 0..8 {
                if last_key_states[slot] != key_states[slot] && options.trace_axes {
                    println!("KEY {} {}", analog_key_name(slot), if key_states[slot] { "down" } else { "up" });
                }
            }
            if let Some((x, y)) = left_axes.clear_released_keys_with_socd(key_states, options.deadzone_raw, options.socd_mode) {
                if last_left_axes != (x, y) {
                    update_gamepad(pad, (x, y), last_right_axes, &button_states, &trigger_values)?;
                    last_left_axes = (x, y);
                    if options.trace_axes { println!("LEFT AXIS key-up -> X={} Y={} (XInput Y={})", x, y, -y); }
                }
            }
            if options.right_stick_enabled {
                // The hook tracks all eight configured physical keys in one
                // array. Rebase right-stick slots 4..7 to DirectionalAxes 0..3.
                let right_key_states: [bool; 8] = std::array::from_fn(|slot| {
                    if slot < 4 { key_states[slot + 4] } else { false }
                });
                if let Some((x, y)) = right_axes.clear_released_keys_with_socd(
                    right_key_states,
                    options.deadzone_raw,
                    options.socd_mode,
                ) {
                    if last_right_axes != (x, y) {
                        update_gamepad(pad, last_left_axes, (x, y), &button_states, &trigger_values)?;
                        last_right_axes = (x, y);
                        if options.trace_axes { println!("RIGHT AXIS key-up -> RX={} RY={} (XInput RY={})", x, y, -y); }
                    }
                }
            }
            last_key_states = key_states;
        } else {
            if let Some((x, y)) = left_axes.expire_stale_with_socd(now, options.deadzone_raw, options.socd_mode) {
                if options.trace_axes && last_left_axes != (x, y) { println!("LEFT AXIS stale-timeout -> X={} Y={} (XInput Y={})", x, y, -y); }
                if last_left_axes != (x, y) {
                    update_gamepad(pad, (x, y), last_right_axes, &button_states, &trigger_values)?;
                    last_left_axes = (x, y);
                }
            }
        }

        // Right-stick state is watchdog-managed independently of the left-key
        // hook. Release telemetry normally centers the axis immediately; the
        // timeout is a fallback if the firmware does not send a zero sample.
        if options.right_stick_enabled && !options.block_analog_keys {
            if let Some((x, y)) = right_axes.expire_stale_with_socd(now, options.deadzone_raw, options.socd_mode) {
                if options.trace_axes && last_right_axes != (x, y) { println!("RIGHT AXIS stale-timeout -> RX={} RY={} (XInput RY={})", x, y, -y); }
                if last_right_axes != (x, y) {
                    update_gamepad(pad, last_left_axes, (x, y), &button_states, &trigger_values)?;
                    last_right_axes = (x, y);
                }
            }
        }

        for (control, is_down) in button_events.try_iter() {
            let slot = control as usize;
            if button_states[slot] != is_down {
                button_states[slot] = is_down;
                update_gamepad(pad, last_left_axes, last_right_axes, &button_states, &trigger_values)?;
                if options.trace_axes { println!("BUTTON Xbox-{} {}", control.token(), if is_down { "down" } else { "up" }); }
            }
        }
    }

    println!("Stopped. Received {telemetry_count} telemetry frames and {other_count} other reports.");
    Ok(())
}

fn start_control_listener(port: u16, running: Arc<AtomicBool>) -> Result<JoinHandle<()>> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .with_context(|| format!("could not bind GUI control listener on 127.0.0.1:{port}; is another Type68 instance already running?"))?;
    listener.set_nonblocking(true).context("could not configure GUI control listener")?;
    println!("GUI control listener active on 127.0.0.1:{port} (send STOP to shut down cleanly).");

    Ok(thread::Builder::new()
        .name("type68-gui-control".to_string())
        .spawn(move || {
            while running.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                        let mut command = [0u8; 32];
                        let count = stream.read(&mut command).unwrap_or(0);
                        if String::from_utf8_lossy(&command[..count]).trim().eq_ignore_ascii_case("STOP") {
                            let _ = stream.write_all(b"OK\n");
                            running.store(false, Ordering::SeqCst);
                            break;
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(40));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(100)),
                }
            }
        })
        .context("could not start GUI control listener")?)
}

/// Returns whether a Hall sample may update an analog trigger after a physical key-up.
/// Once key-up has been observed, delayed non-zero samples are ignored until the
/// sensor reports its release position inside the configured deadzone.
fn trigger_sample_allowed(waiting_for_zero: &mut bool, stroke_raw: u16, deadzone_raw: u16) -> bool {
    if !*waiting_for_zero {
        return true;
    }
    if stroke_raw <= deadzone_raw {
        *waiting_for_zero = false;
        return true;
    }
    false
}

fn trigger_slot(index: u8, button_map: [Option<u8>; XboxControl::COUNT]) -> Option<usize> {
    if button_map[XboxControl::LeftTrigger as usize] == Some(index) {
        Some(0)
    } else if button_map[XboxControl::RightTrigger as usize] == Some(index) {
        Some(1)
    } else {
        None
    }
}

fn analog_key_slot(index: u8, mapping: [u8; 4]) -> Option<usize> {
    mapping.iter().position(|configured| *configured == index)
}

fn analog_key_name(slot: usize) -> &'static str {
    let Some(value) = ANALOG_KEY_INDICES.get(slot) else { return "?"; };
    let index = value.load(Ordering::SeqCst);
    crate::keymap::by_index(index).map(|key| key.name).unwrap_or("?")
}

fn update_gamepad(
    pad: &mut VirtualXbox360,
    left_axes: (i32, i32),
    right_axes: (i32, i32),
    button_states: &[bool; XboxControl::COUNT],
    trigger_values: &[u8; 2],
) -> Result<()> {
    let mut report = XGamepad::default();
    report.left_trigger = trigger_values[0];
    report.right_trigger = trigger_values[1];
    report.thumb_lx = left_axes.0.clamp(-AXIS_MAX, AXIS_MAX) as i16;
    // DirectionalAxes uses Linux-style ABS_Y (negative means up), while
    // XInput uses positive Y for up, so invert the vertical component.
    report.thumb_ly = (-left_axes.1).clamp(-AXIS_MAX, AXIS_MAX) as i16;
    report.thumb_rx = right_axes.0.clamp(-AXIS_MAX, AXIS_MAX) as i16;
    report.thumb_ry = (-right_axes.1).clamp(-AXIS_MAX, AXIS_MAX) as i16;

    let mut buttons = 0u16;
    for control in XboxControl::ALL {
        if !button_states[control as usize] {
            continue;
        }
        match control {
            XboxControl::DpadUp => buttons |= 0x0001,
            XboxControl::DpadDown => buttons |= 0x0002,
            XboxControl::DpadLeft => buttons |= 0x0004,
            XboxControl::DpadRight => buttons |= 0x0008,
            XboxControl::Start => buttons |= 0x0010,
            XboxControl::Back => buttons |= 0x0020,
            XboxControl::LeftThumb => buttons |= 0x0040,
            XboxControl::RightThumb => buttons |= 0x0080,
            XboxControl::LeftShoulder => buttons |= 0x0100,
            XboxControl::RightShoulder => buttons |= 0x0200,
            XboxControl::Guide => buttons |= 0x0400,
            XboxControl::A => buttons |= 0x1000,
            XboxControl::B => buttons |= 0x2000,
            XboxControl::X => buttons |= 0x4000,
            XboxControl::Y => buttons |= 0x8000,
            // LT/RT are populated from continuous Hall travel above, not as digital buttons.
            XboxControl::LeftTrigger | XboxControl::RightTrigger => {}
        }
    }
    report.buttons = vigem_client::XButtons(buttons);

    pad.update(&report)
        .context("failed to update the virtual Xbox 360 controller")
}

// --- Best-effort system-wide suppression of up to eight configured analog keys ---
// A low-level keyboard hook runs before normal keyboard delivery. It is not a
// keyboard filter driver; Raw Input consumers may still observe the hardware
// reports, so this needs an actual game test before we claim universal blocking.

const WH_KEYBOARD_LL: i32 = 13;
const HC_ACTION: i32 = 0;
const LLKHF_EXTENDED: u32 = 0x01;
const LLKHF_INJECTED: u32 = 0x10;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const WM_QUIT: u32 = 0x0012;
const PM_NOREMOVE: u32 = 0x0000;

type HHook = *mut c_void;
type HInstance = *mut c_void;
type HWnd = *mut c_void;
type WParam = usize;
type LParam = isize;
type LResult = isize;

type HookProc = Option<unsafe extern "system" fn(i32, WParam, LParam) -> LResult>;

// Direction slot order: left stick Forward, Left, Backward, Right, then
// right stick Forward, Left, Backward, Right. The right-stick entries are
// disabled by storing u8::MAX when the optional arrow-key stick is off.
static ANALOG_KEYS_DOWN: [AtomicBool; 8] = [
    AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false),
    AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false),
];
static ANALOG_KEY_INDICES: [AtomicU8; 8] = [
    AtomicU8::new(gamepad::INDEX_W),
    AtomicU8::new(gamepad::INDEX_A),
    AtomicU8::new(gamepad::INDEX_S),
    AtomicU8::new(gamepad::INDEX_D),
    AtomicU8::new(u8::MAX),
    AtomicU8::new(u8::MAX),
    AtomicU8::new(u8::MAX),
    AtomicU8::new(u8::MAX),
];

fn configure_analog_key_mapping(mapping: [u8; 4], right_mapping: [u8; 4], right_stick_enabled: bool) {
    let right_mapping = if right_stick_enabled { right_mapping } else { [u8::MAX; 4] };
    for (slot, index) in mapping.into_iter().chain(right_mapping).enumerate() {
        ANALOG_KEY_INDICES[slot].store(index, Ordering::SeqCst);
    }
    for state in &ANALOG_KEYS_DOWN {
        state.store(false, Ordering::SeqCst);
    }
}

// The hook queues keyboard -> Xbox transitions; the stream thread owns ViGEm updates.
static BUTTON_KEY_MAPPING: OnceLock<Vec<(u8, XboxControl)>> = OnceLock::new();
static BUTTON_EVENT_SENDER: OnceLock<mpsc::Sender<(XboxControl, bool)>> = OnceLock::new();
static BLOCK_ANALOG_KEYS_ENABLED: AtomicBool = AtomicBool::new(true);
static TRIGGER_KEY_INDICES: [AtomicU8; 2] = [AtomicU8::new(u8::MAX), AtomicU8::new(u8::MAX)];
static TRIGGER_EVENT_SENDER: OnceLock<mpsc::Sender<(usize, bool)>> = OnceLock::new();

fn configure_trigger_key_mapping(mapping: [Option<u8>; 2]) {
    for (slot, index) in mapping.into_iter().enumerate() {
        TRIGGER_KEY_INDICES[slot].store(index.unwrap_or(u8::MAX), Ordering::SeqCst);
    }
}

fn trigger_key_slot_from_index(index: u8) -> Option<usize> {
    TRIGGER_KEY_INDICES
        .iter()
        .position(|configured| configured.load(Ordering::SeqCst) == index)
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: HWnd,
    message: u32,
    wparam: WParam,
    lparam: LParam,
    time: u32,
    pt: Point,
}

#[repr(C)]
struct KbdLlHookStruct {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(id_hook: i32, proc: HookProc, module: HInstance, thread_id: u32) -> HHook;
    fn CallNextHookEx(hook: HHook, code: i32, wparam: WParam, lparam: LParam) -> LResult;
    fn UnhookWindowsHookEx(hook: HHook) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: HWnd, min: u32, max: u32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: HWnd, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> LResult;
    fn PostThreadMessageW(thread_id: u32, message: u32, wparam: WParam, lparam: LParam) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GetModuleHandleW(module_name: *const u16) -> HInstance;
}

unsafe extern "system" fn low_level_keyboard_proc(code: i32, wparam: WParam, lparam: LParam) -> LResult {
    if code == HC_ACTION
        && matches!(wparam as u32, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP)
        && lparam != 0
    {
        // SAFETY: for HC_ACTION, lParam points to a KBDLLHOOKSTRUCT supplied by Windows.
        let key = unsafe { &*(lparam as *const KbdLlHookStruct) };
        if key.flags & LLKHF_INJECTED == 0 {
            let is_down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if let Some(key_index) = firmware_index_from_keyboard_event(key.vk_code, key.scan_code, key.flags) {
                if let Some((_, control)) = BUTTON_KEY_MAPPING
                    .get()
                    .and_then(|bindings| bindings.iter().find(|(mapped_key, _)| *mapped_key == key_index))
                {
                    // LT/RT consume the physical keyboard event but are driven by
                    // the sensor's continuous analog travel, not this digital edge.
                    if matches!(*control, XboxControl::LeftTrigger | XboxControl::RightTrigger) {
                        if let Some(slot) = trigger_key_slot_from_index(key_index) {
                            if let Some(sender) = TRIGGER_EVENT_SENDER.get() {
                                let _ = sender.send((slot, is_down));
                            }
                        }
                    } else if let Some(sender) = BUTTON_EVENT_SENDER.get() {
                        let _ = sender.send((*control, is_down));
                    }
                    return 1;
                }
            }

            if BLOCK_ANALOG_KEYS_ENABLED.load(Ordering::SeqCst) {
                if let Some(slot) = analog_key_slot_from_event(key.vk_code, key.scan_code, key.flags) {
                    let is_down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                    ANALOG_KEYS_DOWN[slot].store(is_down, Ordering::SeqCst);
                    // Suppress movement key events so the game receives only XInput.
                    return 1;
                }
            }
        }
    }

    // SAFETY: this is the documented forwarding path for a low-level keyboard hook.
    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

fn analog_key_slot_from_event(vk_code: u32, scan: u32, flags: u32) -> Option<usize> {
    let firmware_index = firmware_index_from_keyboard_event(vk_code, scan, flags)?;
    ANALOG_KEY_INDICES
        .iter()
        .position(|configured| configured.load(Ordering::SeqCst) == firmware_index)
}

/// Translate Windows virtual-key identity for the four arrows, falling back
/// to the physical set-1 scan-code map for all other keys. Some keyboards or
/// hook paths do not consistently mark E0 arrow events with LLKHF_EXTENDED.
fn firmware_index_from_keyboard_event(vk_code: u32, scan: u32, flags: u32) -> Option<u8> {
    let arrow_index = match vk_code {
        0x25 => Some(gamepad::INDEX_LEFT),  // VK_LEFT
        0x26 => Some(gamepad::INDEX_UP),    // VK_UP
        0x27 => Some(gamepad::INDEX_RIGHT), // VK_RIGHT
        0x28 => Some(gamepad::INDEX_DOWN),  // VK_DOWN
        _ => None,
    };
    arrow_index.or_else(|| firmware_index_from_scan_code(scan, flags))
}

/// Translate the standard PC set-1 scan code from KBDLLHOOKSTRUCT into the
/// IO Hub firmware key_index captured for this keyboard. Extended keys use E0.
fn firmware_index_from_scan_code(scan: u32, flags: u32) -> Option<u8> {
    let extended = flags & LLKHF_EXTENDED != 0;
    match (scan, extended) {
        (0x01, false) => Some(0),   // Esc
        (0x02, false) => Some(17), (0x03, false) => Some(18),
        (0x04, false) => Some(19), (0x05, false) => Some(20),
        (0x06, false) => Some(21), (0x07, false) => Some(22),
        (0x08, false) => Some(23), (0x09, false) => Some(24),
        (0x0A, false) => Some(25), (0x0B, false) => Some(26),
        (0x0C, false) => Some(27), (0x0D, false) => Some(28),
        (0x0E, false) => Some(92), // Backspace
        (0x0F, false) => Some(32), // Tab
        (0x10, false) => Some(33), (0x11, false) => Some(34),
        (0x12, false) => Some(35), (0x13, false) => Some(36),
        (0x14, false) => Some(37), (0x15, false) => Some(38),
        (0x16, false) => Some(39), (0x17, false) => Some(40),
        (0x18, false) => Some(41), (0x19, false) => Some(42),
        (0x1A, false) => Some(43), (0x1B, false) => Some(44),
        (0x1C, false) => Some(76), // Enter
        (0x39, false) => Some(83), // Space
        (0x1D, false) => Some(80), // Left Ctrl
        (0x1D, true) => Some(87),  // Right Ctrl
        (0x38, false) => Some(82), // Left Alt
        (0x38, true) => Some(84),  // Right Alt
        (0x5B, true) => Some(81),  // Left Windows
        (0x1E, false) => Some(49), (0x1F, false) => Some(50),
        (0x20, false) => Some(51), (0x21, false) => Some(52),
        (0x22, false) => Some(53), (0x23, false) => Some(54),
        (0x24, false) => Some(55), (0x25, false) => Some(56),
        (0x26, false) => Some(57), (0x27, false) => Some(58),
        (0x28, false) => Some(59), (0x2A, false) => Some(64),
        (0x2B, false) => Some(60), (0x2C, false) => Some(65),
        (0x2D, false) => Some(66), (0x2E, false) => Some(67),
        (0x2F, false) => Some(68), (0x30, false) => Some(69),
        (0x31, false) => Some(70), (0x32, false) => Some(71),
        (0x33, false) => Some(72), (0x34, false) => Some(73),
        (0x35, false) => Some(74), (0x36, false) => Some(75),
        (0x3A, false) => Some(48), // Caps Lock
        (0x4B, true) => Some(88),  // Left arrow
        (0x50, true) => Some(89),  // Down arrow
        (0x48, true) => Some(90),  // Up arrow
        (0x4D, true) => Some(91),  // Right arrow
        (0x49, true) => Some(105), // Page Up
        (0x53, true) => Some(106), // Delete
        (0x51, true) => Some(108), // Page Down
        (0x37, _) => Some(103),    // Print Screen / Insert-position key
        _ => None,
    }
}

fn analog_key_states() -> [bool; 8] {
    std::array::from_fn(|slot| ANALOG_KEYS_DOWN[slot].load(Ordering::SeqCst))
}

struct KeyboardHook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl KeyboardHook {
    fn install() -> Result<Self> {
        for state in &ANALOG_KEYS_DOWN {
            state.store(false, Ordering::SeqCst);
        }
        let (ready_tx, ready_rx) = mpsc::sync_channel::<std::result::Result<u32, String>>(1);
        let thread = thread::Builder::new()
            .name("type68-keyboard-hook".to_string())
            .spawn(move || {
                // Force creation of this thread's message queue before publishing its ID.
                let mut msg: Msg = unsafe { std::mem::zeroed() };
                unsafe { PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_NOREMOVE) };
                let thread_id = unsafe { GetCurrentThreadId() };
                let module = unsafe { GetModuleHandleW(ptr::null()) };
                let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), module, 0) };
                if hook.is_null() {
                    let _ = ready_tx.send(Err(std::io::Error::last_os_error().to_string()));
                    return;
                }
                if ready_tx.send(Ok(thread_id)).is_err() {
                    unsafe { UnhookWindowsHookEx(hook) };
                    return;
                }

                loop {
                    let result = unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) };
                    if result <= 0 {
                        break;
                    }
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }

                unsafe { UnhookWindowsHookEx(hook) };
            })
            .context("could not create Windows keyboard-hook thread")?;

        let thread_id = match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(id)) => id,
            Ok(Err(message)) => {
                let _ = thread.join();
                bail!("could not install low-level keyboard hook: {message}");
            }
            Err(error) => {
                let _ = thread.join();
                bail!("keyboard-hook thread did not initialize: {error}");
            }
        };

        println!("Windows keyboard hook active.");
        Ok(Self { thread_id, thread: Some(thread) })
    }
}

impl Drop for KeyboardHook {
    fn drop(&mut self) {
        unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        BLOCK_ANALOG_KEYS_ENABLED.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod layout_hook_tests {
    use super::*;

    #[test]
    fn standard_wasd_scan_codes_map_to_type68_firmware_indices() {
        assert_eq!(firmware_index_from_scan_code(0x11, 0), Some(gamepad::INDEX_W));
        assert_eq!(firmware_index_from_scan_code(0x1E, 0), Some(gamepad::INDEX_A));
        assert_eq!(firmware_index_from_scan_code(0x1F, 0), Some(gamepad::INDEX_S));
        assert_eq!(firmware_index_from_scan_code(0x20, 0), Some(gamepad::INDEX_D));
    }

    #[test]
    fn modifier_scan_codes_map_to_supported_firmware_indices() {
        assert_eq!(firmware_index_from_scan_code(0x1D, 0), Some(80));
        assert_eq!(firmware_index_from_scan_code(0x1D, LLKHF_EXTENDED), Some(87));
        assert_eq!(firmware_index_from_scan_code(0x38, 0), Some(82));
        assert_eq!(firmware_index_from_scan_code(0x38, LLKHF_EXTENDED), Some(84));
        assert_eq!(firmware_index_from_scan_code(0x5B, LLKHF_EXTENDED), Some(81));
    }

    #[test]
    fn arrows_require_the_extended_scan_code_flag_for_scan_code_fallback() {
        assert_eq!(firmware_index_from_scan_code(0x48, LLKHF_EXTENDED), Some(gamepad::INDEX_UP));
        assert_eq!(firmware_index_from_scan_code(0x4B, LLKHF_EXTENDED), Some(gamepad::INDEX_LEFT));
        assert_eq!(firmware_index_from_scan_code(0x48, 0), None);
    }

    #[test]
    fn arrow_virtual_keys_map_correctly_even_without_extended_flag() {
        assert_eq!(firmware_index_from_keyboard_event(0x26, 0x48, 0), Some(gamepad::INDEX_UP));
        assert_eq!(firmware_index_from_keyboard_event(0x25, 0x4B, 0), Some(gamepad::INDEX_LEFT));
        assert_eq!(firmware_index_from_keyboard_event(0x28, 0x50, 0), Some(gamepad::INDEX_DOWN));
        assert_eq!(firmware_index_from_keyboard_event(0x27, 0x4D, 0), Some(gamepad::INDEX_RIGHT));
    }

    #[test]
    fn non_arrow_keys_still_use_scan_code_mapping() {
        assert_eq!(firmware_index_from_keyboard_event(0x57, 0x11, 0), Some(gamepad::INDEX_W));
    }

    #[test]
    fn analog_slot_lookup_uses_the_selected_four_keys_only() {
        let custom = [gamepad::INDEX_UP, gamepad::INDEX_LEFT, gamepad::INDEX_DOWN, gamepad::INDEX_RIGHT];
        assert_eq!(analog_key_slot(gamepad::INDEX_UP, custom), Some(0));
        assert_eq!(analog_key_slot(gamepad::INDEX_RIGHT, custom), Some(3));
        assert_eq!(analog_key_slot(gamepad::INDEX_W, custom), None);
    }

    #[test]
    fn arrow_key_stick_indices_are_appended_after_left_stick_slots() {
        let left = gamepad::DEFAULT_ANALOG_MAP;
        let right = gamepad::DEFAULT_RIGHT_STICK_MAP;
        assert_eq!(analog_key_slot(gamepad::INDEX_W, left), Some(0));
        assert_eq!(analog_key_slot(gamepad::INDEX_UP, right).map(|slot| slot + 4), Some(4));
        assert_eq!(analog_key_slot(gamepad::INDEX_LEFT, right).map(|slot| slot + 4), Some(5));
        assert_eq!(analog_key_slot(gamepad::INDEX_DOWN, right).map(|slot| slot + 4), Some(6));
        assert_eq!(analog_key_slot(gamepad::INDEX_RIGHT, right).map(|slot| slot + 4), Some(7));
    }

    #[test]
    fn trigger_release_ignores_delayed_nonzero_samples_until_sensor_zero() {
        let mut waiting = false;
        assert!(trigger_sample_allowed(&mut waiting, 240, 15));
        waiting = true; // physical key-up
        assert!(!trigger_sample_allowed(&mut waiting, 180, 15));
        assert!(!trigger_sample_allowed(&mut waiting, 40, 15));
        assert!(trigger_sample_allowed(&mut waiting, 15, 15));
        assert!(!waiting);
        assert!(trigger_sample_allowed(&mut waiting, 20, 15));
    }

    #[test]
    fn trigger_guards_are_independent_for_lt_and_rt() {
        let mut lt_waiting = true;
        let mut rt_waiting = false;
        assert!(!trigger_sample_allowed(&mut lt_waiting, 100, 15));
        assert!(trigger_sample_allowed(&mut rt_waiting, 200, 15));
        assert!(trigger_sample_allowed(&mut lt_waiting, 0, 15));
        assert!(!lt_waiting);
        assert!(!rt_waiting);
    }
}
