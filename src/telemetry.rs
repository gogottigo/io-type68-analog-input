//! Decoder for IO's live Hall-effect key-travel frame (55 FB).

use crate::protocol::RESPONSE_MARK;

pub const TELEMETRY_FRAME_TYPE: u8 = 0xFB;
pub const TELEMETRY_MIN_LEN: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TelemetryFrame {
    /// Firmware key index. Mapping this index to a physical legend is a later step.
    pub key_index: u8,
    pub status: u8,
    pub max_value: u16,
    pub min_value: u16,
    pub current_value: u16,
    /// Raw travel in hundredths of a millimetre.
    pub stroke_raw: u16,
    /// Maximum stroke in hundredths of a millimetre.
    pub max_stroke_raw: u16,
}

impl TelemetryFrame {
    /// A small tolerance for ADC variation while a key is at its resting value.
    /// On the captured Type 68 stream, valid zero-travel samples keep currentValue
    /// within a few raw units of maxValue. Some intermittent 55 FB reports instead
    /// zero stroke/current/maxStroke while the calibrated sensor is still far from
    /// rest; accepting those reports momentarily snaps a live XInput axis to zero.
    const ZERO_SAMPLE_REST_TOLERANCE: u16 = 16;

    pub fn stroke_mm(self) -> f32 {
        self.stroke_raw as f32 / 100.0
    }

    pub fn max_stroke_mm(self) -> f32 {
        self.max_stroke_raw as f32 / 100.0
    }

    /// Identify a transient, internally inconsistent zero sample.
    ///
    /// Do not reject all frames with maxStroke=0: the telemetry stream also
    /// contains valid non-zero stroke samples with that field omitted. The guard
    /// is deliberately narrow: it applies only when both travel fields are zero
    /// and the raw current ADC value is far from its calibrated resting maxValue
    /// (or the calibration fields themselves are empty).
    pub fn is_suspicious_zero_sample(self) -> bool {
        self.stroke_raw == 0
            && self.max_stroke_raw == 0
            && (self.max_value == 0
                || self.current_value.abs_diff(self.max_value) > Self::ZERO_SAMPLE_REST_TOLERANCE)
    }
}

fn u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

/// Decode a telemetry frame. Returns `None` for unrelated/short HID reports.
/// The format mirrors IO Hub's decoder:
/// 55 FB key status maxValueLE minValueLE currentValueLE strokeLE maxStrokeLE.
pub fn decode(frame: &[u8]) -> Option<TelemetryFrame> {
    if frame.len() < TELEMETRY_MIN_LEN
        || frame[0] != RESPONSE_MARK
        || frame[1] != TELEMETRY_FRAME_TYPE
    {
        return None;
    }

    Some(TelemetryFrame {
        key_index: frame[2],
        status: frame[3],
        max_value: u16_le(frame, 4),
        min_value: u16_le(frame, 6) & 0x7FFF,
        current_value: u16_le(frame, 8),
        stroke_raw: u16_le(frame, 10),
        max_stroke_raw: u16_le(frame, 12),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_little_endian_values_and_millimetres() {
        let frame = [
            0x55, 0xFB, 0x12, 0x03,
            0xE8, 0x03, // max = 1000
            0xD0, 0x87, // min = 0x07D0 after masking bit 15 = 2000
            0xB8, 0x0B, // current = 3000
            0x7B, 0x00, // stroke = 123 => 1.23 mm
            0xC8, 0x00, // max stroke = 200 => 2.00 mm
        ];

        let decoded = decode(&frame).expect("valid telemetry frame");
        assert_eq!(decoded.key_index, 0x12);
        assert_eq!(decoded.status, 0x03);
        assert_eq!(decoded.max_value, 1000);
        assert_eq!(decoded.min_value, 2000);
        assert_eq!(decoded.current_value, 3000);
        assert_eq!(decoded.stroke_raw, 123);
        assert!((decoded.stroke_mm() - 1.23).abs() < 0.001);
        assert!((decoded.max_stroke_mm() - 2.0).abs() < 0.001);
    }

    #[test]
    fn ignores_short_or_unrelated_reports() {
        assert!(decode(&[0x55, 0xFB, 1, 2]).is_none());
        assert!(decode(&[0x55, 0x66, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_none());
    }

    #[test]
    fn identifies_transient_zero_sample_without_rejecting_valid_samples() {
        let make = |current_value, max_value, stroke_raw, max_stroke_raw| TelemetryFrame {
            key_index: 34,
            status: 1,
            max_value,
            min_value: 1640,
            current_value,
            stroke_raw,
            max_stroke_raw,
        };

        // These patterns were present in the multi-direction diagnostic capture:
        // the frame zeros the travel even though the calibrated sensor is still
        // far from its resting ADC value.
        assert!(make(0, 2392, 0, 0).is_suspicious_zero_sample());
        assert!(make(2007, 2392, 0, 0).is_suspicious_zero_sample());
        assert!(make(0, 0, 0, 0).is_suspicious_zero_sample());

        // Small resting variation is valid, and a non-zero stroke remains valid
        // even when the firmware omits maxStroke in that particular frame.
        assert!(!make(2387, 2392, 0, 0).is_suspicious_zero_sample());
        assert!(!make(2002, 2392, 248, 0).is_suspicious_zero_sample());
        assert!(!make(2392, 2392, 0, 34).is_suspicious_zero_sample());
    }
}
