//! Minimal HFD framing used by the IO Type 68 Magnetic firmware.
//!
//! This module intentionally implements only the two temporary simulation-test
//! commands needed to enable/disable live key-travel telemetry. It does not
//! expose configuration writes, firmware updates, or persistent settings.

pub const REPORT_SIZE: usize = 64;
pub const REQUEST_MARK: u8 = 0xAA;
pub const RESPONSE_MARK: u8 = 0x55;

pub const SET_SIMULATION_TEST_ON: u8 = 102;  // 0x66
pub const SET_SIMULATION_TEST_OFF: u8 = 103; // 0x67
pub const GET_MAGNETIC_AXIS_STATUS: u8 = 104; // 0x68
pub const SET_CALIBRATION_ON_V2: u8 = 105; // 0x69
pub const SET_CALIBRATION_OFF_V2: u8 = 106; // 0x6A

/// Build the 64-byte HFD request frame used by IO Hub for a zero-payload
/// command (command, length=0, address=0, last-packet flag at byte 6).
pub fn command_frame(command: u8) -> [u8; REPORT_SIZE] {
    let mut frame = [0u8; REPORT_SIZE];
    frame[0] = REQUEST_MARK;
    frame[1] = command;
    frame[2] = 0; // payload length
    frame[3] = 0; // address low byte
    frame[4] = 0; // address high byte
    frame[6] = 1; // last packet
    frame
}

/// The normal HFD response header is: 0x55, command, length/type, addr LE.
pub fn is_command_response(frame: &[u8], command: u8) -> bool {
    frame.len() >= 8 && frame[0] == RESPONSE_MARK && frame[1] == command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulation_on_frame_matches_hfd_request_layout() {
        let frame = command_frame(SET_SIMULATION_TEST_ON);
        assert_eq!(&frame[..8], &[0xAA, 0x66, 0, 0, 0, 0, 1, 0]);
        assert!(frame[8..].iter().all(|byte| *byte == 0));
        assert_eq!(frame.len(), REPORT_SIZE);
    }

    #[test]
    fn only_matching_hfd_response_is_acknowledged() {
        assert!(is_command_response(&[0x55, 0x66, 0, 0, 0, 0, 0, 0], 0x66));
        assert!(!is_command_response(&[0x55, 0xFB, 0, 0, 0, 0, 0, 0], 0x66));
        assert!(!is_command_response(&[0xAA, 0x66, 0, 0, 0, 0, 0, 0], 0x66));
    }
}
