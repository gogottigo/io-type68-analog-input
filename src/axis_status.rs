//! Diagnostic for IO Hub's v2 magnetic-axis status polling protocol.
//!
//! This is deliberately separate from the 0x66 live telemetry/gamepad path.
//! IO Hub uses 0x69 to enter v2 calibration polling mode, then queries selected
//! key indices with 0x68 in 8-byte request slots. Each response is printed raw
//! and decoded as 8-byte per-key records for comparison with IO Hub.

use anyhow::{bail, Context, Result};
use hidapi::HidDevice;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;
use std::time::{Duration, Instant};

use crate::hid;
use crate::protocol::{
    GET_MAGNETIC_AXIS_STATUS, REPORT_SIZE, RESPONSE_MARK, SET_CALIBRATION_OFF_V2,
    SET_CALIBRATION_ON_V2,
};

const HEADER_SIZE: usize = 8;
const KEY_SLOT_SIZE: usize = 8;
const MAX_KEYS_PER_PACKET: usize = (REPORT_SIZE - HEADER_SIZE) / KEY_SLOT_SIZE;
const POLL_INTERVAL: Duration = Duration::from_millis(120);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(2);

const DIRECTIONAL_KEYS: [(u8, &str); 8] = [
    (34, "W"),
    (49, "A"),
    (50, "S"),
    (51, "D"),
    (88, "Left"),
    (89, "Down"),
    (90, "Up"),
    (91, "Right"),
];

pub fn run(device: &HidDevice) -> Result<()> {
    let running = Arc::new(AtomicBool::new(true));
    let signal_flag = Arc::clone(&running);
    ctrlc::set_handler(move || signal_flag.store(false, Ordering::SeqCst))
        .context("could not install Ctrl+C handler")?;

    println!("IO Hub v2 magnetic-axis status probe");
    println!("Keys: W/A/S/D + arrows; polling interval: {} ms", POLL_INTERVAL.as_millis());
    println!("This test uses calibration polling (0x69/0x68), not live telemetry (0x66).");
    println!("Close IO Hub before continuing. Press Ctrl+C to stop.");

    send_v2_mode_command(device, SET_CALIBRATION_ON_V2)?;
    if let Err(error) = wait_for_command_response(device, SET_CALIBRATION_ON_V2, RESPONSE_TIMEOUT) {
        let _ = send_v2_mode_command(device, SET_CALIBRATION_OFF_V2);
        return Err(error).context("keyboard did not acknowledge calibration polling mode (0x69)");
    }
    println!("Calibration polling mode acknowledged.");

    let run_result = poll_loop(device, &running);

    // Always try to leave the keyboard in its normal mode, including on read errors.
    let stop_result = send_v2_mode_command(device, SET_CALIBRATION_OFF_V2)
        .context("failed to send calibration polling OFF (0x6A)");

    println!("Calibration polling stopped (0x6A sent).");
    run_result?;
    stop_result?;
    Ok(())
}

fn poll_loop(device: &HidDevice, running: &AtomicBool) -> Result<()> {
    let mut cycle = 0u64;
    while running.load(Ordering::SeqCst) {
        cycle += 1;
        for (chunk_index, keys) in DIRECTIONAL_KEYS.chunks(MAX_KEYS_PER_PACKET).enumerate() {
            if !running.load(Ordering::SeqCst) {
                break;
            }

            let address = (chunk_index * (REPORT_SIZE - HEADER_SIZE)) as u16;
            let is_last = (chunk_index + 1) * MAX_KEYS_PER_PACKET >= DIRECTIONAL_KEYS.len();
            let request = status_request_frame(keys, address, is_last);
            hid::write_report(device, &request).context("failed to send GET_MAGNETIC_AXIS_STATUS (0x68)")?;

            match wait_for_status_response(device, address, RESPONSE_TIMEOUT) {
                Ok(response) => print_status_response(cycle, keys, address, &response),
                Err(error) => {
                    eprintln!(
                        "cycle={cycle} chunk={} addr=0x{address:04X}: {error:#}",
                        chunk_index + 1
                    );
                    // A missed sample must not terminate the diagnostic loop.
                }
            }
        }

        // The IO Hub app sleeps 120 ms after completing a full polling pass.
        thread::sleep(POLL_INTERVAL);
    }
    Ok(())
}

fn send_v2_mode_command(device: &HidDevice, command: u8) -> Result<()> {
    // IO Hub's v2 calibration command uses a custom 8-byte header with no
    // last-packet flag (unlike the older zero-payload command helper).
    let frame = v2_mode_command_frame(command);
    hid::write_report(device, &frame)
        .with_context(|| format!("failed to send v2 calibration command 0x{command:02X}"))
}

fn wait_for_command_response(
    device: &HidDevice,
    command: u8,
    timeout: Duration,
) -> Result<Vec<u8>> {
    let deadline = Instant::now() + timeout;
    let mut buffer = [0u8; 65];

    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let wait_ms = remaining.as_millis().clamp(1, 100) as i32;
        if let Some(report) = hid::read_report(device, &mut buffer, wait_ms)? {
            if report.len() >= HEADER_SIZE && report[0] == RESPONSE_MARK && report[1] == command {
                return Ok(report);
            }
            if report.len() >= 2 && report[0] == RESPONSE_MARK && report[1] == 0xFB {
                println!("Received live telemetry while entering poll mode; ignoring it.");
            }
        }
    }

    bail!("no 0x55 0x{command:02X} response received within {} ms", timeout.as_millis())
}

fn v2_mode_command_frame(command: u8) -> [u8; REPORT_SIZE] {
    let mut frame = [0u8; REPORT_SIZE];
    frame[0] = 0xAA;
    frame[1] = command;
    frame
}

fn status_request_frame(keys: &[(u8, &str)], address: u16, last_packet: bool) -> [u8; REPORT_SIZE] {
    let mut frame = [0u8; REPORT_SIZE];
    let content_len = keys.len() * KEY_SLOT_SIZE;

    frame[0] = 0xAA;
    frame[1] = GET_MAGNETIC_AXIS_STATUS;
    frame[2] = content_len as u8;
    frame[3] = (address & 0xFF) as u8;
    frame[4] = (address >> 8) as u8;
    frame[6] = u8::from(last_packet);

    // IO Hub places each key index at the start of an 8-byte request slot.
    for (slot, (key_index, _)) in keys.iter().enumerate() {
        frame[HEADER_SIZE + slot * KEY_SLOT_SIZE] = *key_index;
    }

    frame
}

fn wait_for_status_response(
    device: &HidDevice,
    expected_address: u16,
    timeout: Duration,
) -> Result<Vec<u8>> {
    let deadline = Instant::now() + timeout;
    let mut buffer = [0u8; 65];

    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let wait_ms = remaining.as_millis().clamp(1, 100) as i32;
        if let Some(report) = hid::read_report(device, &mut buffer, wait_ms)? {
            if report.len() >= HEADER_SIZE
                && report[0] == RESPONSE_MARK
                && report[1] == GET_MAGNETIC_AXIS_STATUS
            {
                let address = u16::from_le_bytes([report[3], report[4]]);
                if address == expected_address {
                    return Ok(report);
                }
            }
        }
    }

    bail!(
        "no matching 0x55 0x68 response for address 0x{expected_address:04X} within {} ms",
        timeout.as_millis()
    )
}

fn print_status_response(
    cycle: u64,
    keys: &[(u8, &str)],
    address: u16,
    response: &[u8],
) {
    println!(
        "cycle={cycle} cmd=0x68 addr=0x{address:04X} len={} raw={}",
        response.len(),
        hex(&response[HEADER_SIZE..])
    );

    // IO Hub's decoder treats each returned sensor record as an 8-byte slot:
    // status, ADC (LE u16), travel (LE u16), then three reserved bytes.
    let payload = &response[HEADER_SIZE..];
    for (slot, (key_index, name)) in keys.iter().enumerate() {
        let offset = slot * KEY_SLOT_SIZE;
        if offset + 5 > payload.len() {
            break;
        }
        let status = payload[offset];
        let adc = u16::from_le_bytes([payload[offset + 1], payload[offset + 2]]);
        let stroke = u16::from_le_bytes([payload[offset + 3], payload[offset + 4]]);
        println!(
            "  key={name:<5} index={key_index:>3} status=0x{status:02X} adc={adc:>5} stroke_raw={stroke:>5} ({:.2} mm)",
            stroke as f32 / 100.0
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v2_mode_command_uses_custom_header_without_last_packet_flag() {
        let frame = v2_mode_command_frame(SET_CALIBRATION_ON_V2);
        assert_eq!(&frame[..8], &[0xAA, 0x69, 0, 0, 0, 0, 0, 0]);
        assert!(frame[8..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn request_uses_eight_byte_slots_and_reports_address() {
        let keys = &DIRECTIONAL_KEYS[..7];
        let frame = status_request_frame(keys, 0, false);
        assert_eq!(&frame[..8], &[0xAA, 0x68, 56, 0, 0, 0, 0, 0]);
        for (slot, (key, _)) in keys.iter().enumerate() {
            assert_eq!(frame[HEADER_SIZE + slot * KEY_SLOT_SIZE], *key);
            assert!(frame[HEADER_SIZE + slot * KEY_SLOT_SIZE + 1..HEADER_SIZE + (slot + 1) * KEY_SLOT_SIZE]
                .iter().all(|byte| *byte == 0));
        }
    }

    #[test]
    fn final_request_uses_next_report_address_and_last_packet_flag() {
        let keys = &DIRECTIONAL_KEYS[7..];
        let frame = status_request_frame(keys, 56, true);
        assert_eq!(&frame[..8], &[0xAA, 0x68, 8, 56, 0, 0, 1, 0]);
        assert_eq!(frame[HEADER_SIZE], 91);
    }
}
