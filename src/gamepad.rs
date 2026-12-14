//! Convert independent Hall-effect key travel values into a virtual left stick.
//!
//! The input is an event stream: each HID telemetry frame updates one sensor.
//! Values for other sensors are retained, so a stationary held key remains part
//! of the stick while another key generates frames. The watchdog is global, not
//! per-key: it clears all state only after the entire directional stream goes
//! quiet. This mirrors event-driven analog-keyboard mappers more closely than
//! expiring a key merely because another key is currently generating reports.

use crate::telemetry::TelemetryFrame;
use std::time::{Duration, Instant};

pub const INDEX_W: u8 = 34;
pub const INDEX_A: u8 = 49;
pub const INDEX_S: u8 = 50;
pub const INDEX_D: u8 = 51;
pub const INDEX_LEFT: u8 = 88;
pub const INDEX_DOWN: u8 = 89;
pub const INDEX_UP: u8 = 90;
pub const INDEX_RIGHT: u8 = 91;

const AXIS_MAX: i32 = 32_767;
const FALLBACK_FULL_STROKE_RAW: u16 = 400; // 4.00 mm when firmware omits maxStroke.
/// Clear all held directions only after the complete directional event stream
/// has gone quiet. A different key's reports keep already-held keys alive.
pub const DIRECTIONAL_STREAM_IDLE_TIMEOUT: Duration = Duration::from_millis(1_000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocdMode {
    /// Opposing magnitudes subtract (X = D - A, Y = S - W).
    Subtract,
    /// Any simultaneous opposing pair produces a neutral axis.
    Neutral,
    /// The direction whose key was activated most recently wins.
    Last,
}

impl Default for SocdMode {
    fn default() -> Self {
        Self::Subtract
    }
}

/// Default analog layout: Forward, Left, Backward, Right.
pub const DEFAULT_ANALOG_MAP: [u8; 4] = [INDEX_W, INDEX_A, INDEX_S, INDEX_D];

/// Optional Windows right-stick layout: Forward, Left, Backward, Right (arrow keys).
pub const DEFAULT_RIGHT_STICK_MAP: [u8; 4] = [INDEX_UP, INDEX_LEFT, INDEX_DOWN, INDEX_RIGHT];

/// True when a telemetry key is part of the default WASD analog layout.
pub fn is_analog_index(index: u8) -> bool {
    is_analog_index_in(index, DEFAULT_ANALOG_MAP)
}

/// True when a telemetry key is part of a supplied four-direction layout.
pub fn is_analog_index_in(index: u8, mapping: [u8; 4]) -> bool {
    mapping.contains(&index)
}


/// A telemetry sample is accepted only for a configured direction. When the
/// Windows hook owns key lifetime, the corresponding physical key must still
/// be down; this rejects delayed Hall samples after KeyUp.
pub fn directional_frame_allowed(
    slot: Option<usize>,
    block_analog_keys: bool,
    key_states: [bool; 8],
) -> bool {
    slot.map(|slot| !block_analog_keys || key_states.get(slot).copied().unwrap_or(false))
        .unwrap_or(false)
}

#[derive(Debug, Clone)]
pub struct DirectionalAxes {
    // Configured firmware key indices in order: Forward, Left, Backward, Right.
    // The backing arrays stay length 8 for compatibility with the key-state API;
    // only slots 0..4 are used by the analog stick.
    mapping: [u8; 4],
    stroke: [u16; 8],
    max_stroke: [u16; 8],
    // Activation sequence is updated only when a key crosses from released
    // to active, not on every telemetry sample while it remains held.
    press_order: [u64; 8],
    next_press_order: u64,
    last_directional_frame: Option<Instant>,
    external_key_state_tracking: bool,
}

impl Default for DirectionalAxes {
    fn default() -> Self {
        Self {
            mapping: DEFAULT_ANALOG_MAP,
            stroke: [0; 8],
            max_stroke: [FALLBACK_FULL_STROKE_RAW; 8],
            press_order: [0; 8],
            next_press_order: 0,
            last_directional_frame: None,
            external_key_state_tracking: false,
        }
    }
}

impl DirectionalAxes {
    /// Construct an axis processor using four explicit firmware key indices:
    /// Forward, Left, Backward, Right. The caller must validate uniqueness.
    pub fn with_mapping(mapping: [u8; 4]) -> Self {
        Self { mapping, ..Self::default() }
    }

    pub fn mapping(&self) -> [u8; 4] {
        self.mapping
    }

    /// When a backend has an authoritative physical key-down/up source, let it
    /// own key lifetime instead of expiring keys based on telemetry inactivity.
    pub fn set_external_key_state_tracking(&mut self, enabled: bool) {
        self.external_key_state_tracking = enabled;
    }

    /// Clear every direction whose physical key is currently up. Slots 0..4
    /// correspond to the configured Forward, Left, Backward, Right key mapping.
    pub fn clear_released_keys_with_socd(
        &mut self,
        key_down: [bool; 8],
        deadzone_raw: u16,
        socd: SocdMode,
    ) -> Option<(i32, i32)> {
        let mut changed = false;
        for (slot, is_down) in key_down.into_iter().enumerate() {
            if !is_down && self.stroke[slot] != 0 {
                self.stroke[slot] = 0;
                self.press_order[slot] = 0;
                changed = true;
            }
        }
        changed.then(|| self.current_axes_with_socd(deadzone_raw, socd))
    }

    /// Backwards-compatible default: subtract opposing direction magnitudes.
    pub fn update(
        &mut self,
        frame: TelemetryFrame,
        deadzone_raw: u16,
        full_stroke_override: Option<u16>,
    ) -> Option<(i32, i32)> {
        self.update_with_socd(frame, deadzone_raw, full_stroke_override, SocdMode::Subtract)
    }

    pub fn update_with_socd(
        &mut self,
        frame: TelemetryFrame,
        deadzone_raw: u16,
        full_stroke_override: Option<u16>,
        socd: SocdMode,
    ) -> Option<(i32, i32)> {
        self.update_at_with_socd(
            frame,
            deadzone_raw,
            full_stroke_override,
            Instant::now(),
            socd,
        )
    }

    pub fn update_at(
        &mut self,
        frame: TelemetryFrame,
        deadzone_raw: u16,
        full_stroke_override: Option<u16>,
        now: Instant,
    ) -> Option<(i32, i32)> {
        self.update_at_with_socd(
            frame,
            deadzone_raw,
            full_stroke_override,
            now,
            SocdMode::Subtract,
        )
    }

    pub fn update_at_with_socd(
        &mut self,
        frame: TelemetryFrame,
        deadzone_raw: u16,
        full_stroke_override: Option<u16>,
        now: Instant,
        socd: SocdMode,
    ) -> Option<(i32, i32)> {
        let Some(slot) = self.mapping.iter().position(|index| *index == frame.key_index) else {
            return None;
        };

        // Recover from a completely stalled stream before applying this frame.
        self.clear_stale(now);

        let old_full = self.max_stroke[slot];
        let was_active = normalize(self.stroke[slot], old_full, deadzone_raw) > 0;

        self.stroke[slot] = frame.stroke_raw;
        if let Some(full) = full_stroke_override {
            self.max_stroke[slot] = full;
        } else if frame.max_stroke_raw > 0 {
            self.max_stroke[slot] = frame.max_stroke_raw;
        }

        let is_active = normalize(self.stroke[slot], self.max_stroke[slot], deadzone_raw) > 0;
        if !was_active && is_active {
            self.next_press_order = self.next_press_order.wrapping_add(1).max(1);
            self.press_order[slot] = self.next_press_order;
        }

        self.last_directional_frame = Some(now);
        Some(self.current_axes_with_socd(deadzone_raw, socd))
    }

    /// Expire all sensor state only when no directional telemetry has arrived
    /// for the watchdog interval. This avoids dropping a held W merely because
    /// A or D is the key currently producing reports.
    pub fn expire_stale(
        &mut self,
        now: Instant,
        deadzone_raw: u16,
    ) -> Option<(i32, i32)> {
        self.expire_stale_with_socd(now, deadzone_raw, SocdMode::Subtract)
    }

    pub fn expire_stale_with_socd(
        &mut self,
        now: Instant,
        deadzone_raw: u16,
        socd: SocdMode,
    ) -> Option<(i32, i32)> {
        if self.clear_stale(now) {
            Some(self.current_axes_with_socd(deadzone_raw, socd))
        } else {
            None
        }
    }

    fn clear_stale(&mut self, now: Instant) -> bool {
        if self.external_key_state_tracking {
            return false;
        }
        let expired = self
            .last_directional_frame
            .map(|last| now.saturating_duration_since(last) >= DIRECTIONAL_STREAM_IDLE_TIMEOUT)
            .unwrap_or(false);
        if !expired {
            return false;
        }

        let changed = self.stroke.iter().any(|value| *value != 0);
        self.stroke = [0; 8];
        self.press_order = [0; 8];
        self.last_directional_frame = None;
        changed
    }

    pub fn current_axes(&self, deadzone_raw: u16) -> (i32, i32) {
        self.current_axes_with_socd(deadzone_raw, SocdMode::Subtract)
    }

    pub fn current_axes_with_socd(&self, deadzone_raw: u16, socd: SocdMode) -> (i32, i32) {
        let values = std::array::from_fn::<_, 4, _>(|i| {
            normalize(self.stroke[i], self.max_stroke[i], deadzone_raw)
        });

        // Four independent bindings: Forward, Left, Backward, Right.
        // Arrow keys and every other physical key are not aliases unless the
        // user explicitly selects them in the layout editor.
        let x = resolve_axis(
            values[1], self.press_order[1],
            values[3], self.press_order[3],
            socd,
        );
        let y = resolve_axis(
            values[0], self.press_order[0],
            values[2], self.press_order[2],
            socd,
        );

        radial_clamp(x, y)
    }
}


fn resolve_axis(
    negative: i32,
    negative_order: u64,
    positive: i32,
    positive_order: u64,
    mode: SocdMode,
) -> i32 {
    match (negative > 0, positive > 0, mode) {
        (false, false, _) => 0,
        (true, false, _) => -negative,
        (false, true, _) => positive,
        (true, true, SocdMode::Subtract) => positive - negative,
        (true, true, SocdMode::Neutral) => 0,
        (true, true, SocdMode::Last) => {
            if negative_order > positive_order { -negative } else { positive }
        }
    }
}

/// Constrain an (X, Y) stick vector to the circular range with radius AXIS_MAX.
/// Vectors inside the circle are untouched; vectors outside are scaled uniformly
/// so their direction is preserved for every angle around the full 360 degrees.
fn radial_clamp(x: i32, y: i32) -> (i32, i32) {
    let max_squared = i64::from(AXIS_MAX) * i64::from(AXIS_MAX);
    let magnitude_squared = i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y);

    if magnitude_squared <= max_squared || magnitude_squared == 0 {
        return (x, y);
    }

    let scale = AXIS_MAX as f64 / (magnitude_squared as f64).sqrt();
    (
        (x as f64 * scale).trunc() as i32,
        (y as f64 * scale).trunc() as i32,
    )
}

fn normalize(stroke: u16, full_stroke: u16, deadzone: u16) -> i32 {
    let full = full_stroke.max(1);
    let deadzone = deadzone.min(full.saturating_sub(1));
    if stroke <= deadzone {
        return 0;
    }

    let span = (full - deadzone).max(1) as i64;
    let active = (stroke.min(full) - deadzone) as i64;
    ((active * AXIS_MAX as i64) / span) as i32
}

/// Convert a Hall sensor travel sample into an XInput analog trigger value (0..=255).
///
/// The same deadzone and full-travel settings as the left stick are used. If the
/// firmware omits maxStroke, the keyboard's observed/default 4.00 mm fallback is used.
pub fn normalize_trigger_value(
    stroke_raw: u16,
    sensor_max_stroke_raw: u16,
    full_stroke_override: Option<u16>,
    deadzone_raw: u16,
) -> u8 {
    let full_stroke = full_stroke_override
        .or_else(|| (sensor_max_stroke_raw > 0).then_some(sensor_max_stroke_raw))
        .unwrap_or(FALLBACK_FULL_STROKE_RAW)
        .max(1);
    let deadzone = deadzone_raw.min(full_stroke.saturating_sub(1));
    if stroke_raw <= deadzone {
        return 0;
    }

    let span = u64::from((full_stroke - deadzone).max(1));
    let active = u64::from(stroke_raw.min(full_stroke) - deadzone);
    ((active * 255 + span / 2) / span).min(255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(index: u8, stroke: u16, max: u16) -> TelemetryFrame {
        TelemetryFrame {
            key_index: index,
            status: 0,
            max_value: 0,
            min_value: 0,
            current_value: 0,
            stroke_raw: stroke,
            max_stroke_raw: max,
        }
    }

    #[test]
    fn wasd_travel_maps_to_left_stick_axes() {
        let mut axes = DirectionalAxes::default();
        assert_eq!(axes.update(frame(INDEX_W, 200, 400), 0, None), Some((0, -16_383)));
        assert_eq!(axes.update(frame(INDEX_D, 400, 400), 0, None), Some((29_307, -14_653)));
        assert_eq!(axes.update(frame(INDEX_W, 0, 400), 0, None), Some((32_767, 0)));
        assert_eq!(axes.update(frame(INDEX_D, 0, 400), 0, None), Some((0, 0)));
    }

    #[test]
    fn arrow_keys_are_not_part_of_the_default_wasd_stick_mapping() {
        let mut axes = DirectionalAxes::default();
        for index in [INDEX_LEFT, INDEX_DOWN, INDEX_UP, INDEX_RIGHT] {
            assert_eq!(axes.update(frame(index, 400, 400), 0, None), None);
        }
        assert_eq!(axes.current_axes(0), (0, 0));
    }

    #[test]
    fn custom_mapping_can_assign_arrow_keys_to_the_stick() {
        let mut axes = DirectionalAxes::with_mapping([INDEX_UP, INDEX_LEFT, INDEX_DOWN, INDEX_RIGHT]);
        assert_eq!(axes.update(frame(INDEX_UP, 400, 400), 0, None), Some((0, -32_767)));
        assert_eq!(axes.update(frame(INDEX_LEFT, 400, 400), 0, None), Some((-23_169, -23_169)));
    }

    #[test]
    fn default_right_stick_map_uses_the_four_arrow_keys() {
        let mut axes = DirectionalAxes::with_mapping(DEFAULT_RIGHT_STICK_MAP);
        assert_eq!(axes.update(frame(INDEX_UP, 400, 400), 0, None), Some((0, -AXIS_MAX)));
        assert_eq!(axes.update(frame(INDEX_RIGHT, 400, 400), 0, None), Some((23_169, -23_169)));
        assert_eq!(axes.update(frame(INDEX_UP, 0, 400), 0, None), Some((AXIS_MAX, 0)));
        assert_eq!(axes.update(frame(INDEX_RIGHT, 0, 400), 0, None), Some((0, 0)));
    }

    #[test]
    fn opposite_directions_subtract_and_restore_the_remaining_key() {
        let mut axes = DirectionalAxes::default();
        axes.update(frame(INDEX_A, 400, 400), 0, None);
        assert_eq!(axes.update(frame(INDEX_D, 400, 400), 0, None), Some((0, 0)));

        // Releasing A restores D at its own analog strength.
        assert_eq!(axes.update(frame(INDEX_A, 0, 400), 0, None), Some((AXIS_MAX, 0)));
        assert_eq!(axes.update(frame(INDEX_D, 0, 400), 0, None), Some((0, 0)));

        axes.update(frame(INDEX_A, 400, 400), 0, None);
        assert_eq!(axes.update(frame(INDEX_D, 200, 400), 0, None), Some((-16_384, 0)));
    }

    #[test]
    fn opposing_keys_subtract_their_individual_travel_depths() {
        let mut axes = DirectionalAxes::default();
        axes.update(frame(INDEX_A, 350, 400), 0, None);
        // A=28671, D=8191, so X=D-A=-20480.
        assert_eq!(axes.update(frame(INDEX_D, 100, 400), 0, None), Some((-20_480, 0)));
        assert_eq!(axes.update(frame(INDEX_A, 0, 400), 0, None), Some((8_191, 0)));
    }

    #[test]
    fn socd_neutral_and_last_key_modes_are_available() {
        let start = Instant::now();
        let mut neutral = DirectionalAxes::default();
        neutral.update_at_with_socd(frame(INDEX_D, 400, 400), 0, None, start, SocdMode::Neutral);
        assert_eq!(
            neutral.update_at_with_socd(
                frame(INDEX_A, 400, 400), 0, None,
                start + Duration::from_millis(10), SocdMode::Neutral
            ),
            Some((0, 0))
        );

        let mut last = DirectionalAxes::default();
        last.update_at_with_socd(frame(INDEX_D, 400, 400), 0, None, start, SocdMode::Last);
        assert_eq!(
            last.update_at_with_socd(
                frame(INDEX_A, 400, 400), 0, None,
                start + Duration::from_millis(10), SocdMode::Last
            ),
            Some((-AXIS_MAX, 0))
        );
    }

    #[test]
    fn arrow_telemetry_does_not_change_wasd_stick_state() {
        let mut axes = DirectionalAxes::default();
        assert_eq!(axes.update(frame(INDEX_W, 200, 400), 0, None), Some((0, -16_383)));
        assert_eq!(axes.update(frame(INDEX_UP, 400, 400), 0, None), None);
        assert_eq!(axes.current_axes(0), (0, -16_383));
    }

    #[test]
    fn full_w_a_diagonal_has_the_same_maximum_speed_as_straight_travel() {
        let mut axes = DirectionalAxes::default();
        assert_eq!(axes.update(frame(INDEX_W, 400, 400), 0, None), Some((0, -AXIS_MAX)));

        let (x, y) = axes.update(frame(INDEX_A, 400, 400), 0, None).unwrap();
        let radius_squared = i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y);

        assert!(radius_squared <= i64::from(AXIS_MAX) * i64::from(AXIS_MAX));
        assert!((x + 23_169).abs() <= 1);
        assert!((y + 23_169).abs() <= 1);
    }

    #[test]
    fn diagonal_full_travel_is_limited_to_circular_radius() {
        let (x, y) = radial_clamp(-AXIS_MAX, -AXIS_MAX);
        let radius_squared = i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y);

        assert!(radius_squared <= i64::from(AXIS_MAX) * i64::from(AXIS_MAX));
        assert!((x - y).abs() <= 1);
        assert!((x.abs() - 23_169).abs() <= 1);
    }

    #[test]
    fn radial_clamp_preserves_all_360_integer_angle_directions() {
        for degrees in 0..360 {
            let radians = (degrees as f64).to_radians();
            let input_x = (AXIS_MAX as f64 * 1.25 * radians.cos()).round() as i32;
            let input_y = (AXIS_MAX as f64 * 1.25 * radians.sin()).round() as i32;
            let (output_x, output_y) = radial_clamp(input_x, input_y);

            let output_radius_squared = i64::from(output_x) * i64::from(output_x)
                + i64::from(output_y) * i64::from(output_y);
            assert!(
                output_radius_squared <= i64::from(AXIS_MAX) * i64::from(AXIS_MAX),
                "radius exceeded maximum at {degrees} degrees: ({output_x}, {output_y})"
            );

            let input_angle = (input_y as f64).atan2(input_x as f64);
            let output_angle = (output_y as f64).atan2(output_x as f64);
            let mut angle_error = (output_angle - input_angle).abs();
            if angle_error > std::f64::consts::PI {
                angle_error = 2.0 * std::f64::consts::PI - angle_error;
            }
            assert!(
                angle_error < 0.0001,
                "direction changed by {angle_error} radians at {degrees} degrees"
            );
        }
    }

    #[test]
    fn radial_clamp_leaves_vectors_inside_circle_unchanged() {
        assert_eq!(radial_clamp(20_000, 20_000), (20_000, 20_000));
        assert_eq!(radial_clamp(-AXIS_MAX, 0), (-AXIS_MAX, 0));
        assert_eq!(radial_clamp(0, AXIS_MAX), (0, AXIS_MAX));
    }

    #[test]
    fn off_diagonal_vector_keeps_its_direction_and_maximum_radius() {
        let (x, y) = radial_clamp(AXIS_MAX, AXIS_MAX / 2);
        let radius_squared = i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y);
        let cross_product = (i64::from(x) * i64::from(AXIS_MAX / 2)
            - i64::from(y) * i64::from(AXIS_MAX))
        .abs();

        assert!(radius_squared <= i64::from(AXIS_MAX) * i64::from(AXIS_MAX));
        assert!(cross_product < 65_535, "output angle drifted too far");
    }

    #[test]
    fn deadzone_and_full_travel_are_respected() {
        let mut axes = DirectionalAxes::default();
        assert_eq!(axes.update(frame(INDEX_D, 10, 400), 20, None), Some((0, 0)));
        assert_eq!(axes.update(frame(INDEX_D, 210, 400), 20, None), Some((16_383, 0)));
        assert_eq!(axes.update(frame(INDEX_D, 900, 400), 20, None), Some((32_767, 0)));
    }

    #[test]
    fn released_sensor_rest_offset_is_filtered_by_030mm_deadzone() {
        let mut axes = DirectionalAxes::default();
        // The firmware commonly reports roughly 0.28 mm at rest after release.
        assert_eq!(axes.update(frame(INDEX_S, 28, 358), 30, Some(358)), Some((0, 0)));
    }

    #[test]
    fn stale_directional_sensor_is_cleared_after_timeout() {
        let mut axes = DirectionalAxes::default();
        let start = Instant::now();
        assert_eq!(
            axes.update_at(frame(INDEX_S, 358, 358), 30, Some(358), start),
            Some((0, AXIS_MAX))
        );
        assert_eq!(
            axes.expire_stale(start + DIRECTIONAL_STREAM_IDLE_TIMEOUT, 30),
            Some((0, 0))
        );
    }

    #[test]
    fn any_directional_traffic_keeps_all_held_sensors_alive() {
        let mut axes = DirectionalAxes::default();
        let start = Instant::now();
        axes.update_at(frame(INDEX_S, 358, 358), 30, Some(358), start);
        axes.update_at(
            frame(INDEX_D, 358, 358),
            30,
            Some(358),
            start + Duration::from_millis(100),
        );
        assert_eq!(
            axes.expire_stale(start + Duration::from_millis(1_001), 30),
            None
        );
        assert_eq!(
            axes.expire_stale(start + Duration::from_millis(1_101), 30),
            Some((0, 0))
        );
    }

    #[test]
    fn stationary_held_key_survives_other_key_updates() {
        let mut axes = DirectionalAxes::default();
        let start = Instant::now();

        // W is held, then A starts moving. W may not generate another frame
        // while stationary, but it must remain active during the combination.
        axes.update_at(frame(INDEX_W, 358, 358), 30, Some(358), start);
        assert_eq!(
            axes.update_at(
                frame(INDEX_A, 358, 358),
                30,
                Some(358),
                start + Duration::from_millis(200),
            ),
            Some((-23_169, -23_169))
        );
        assert_eq!(
            axes.expire_stale(start + Duration::from_millis(500), 30),
            None
        );
        assert_eq!(axes.current_axes(30), (-23_169, -23_169));

        // If a release report is lost, the watchdog still eventually clears W.
        // The global watchdog is measured from the latest directional frame,
        // not from the last frame for W. A was updated at t=200 ms.
        assert_eq!(
            axes.expire_stale(start + Duration::from_millis(1_001), 30),
            None
        );
        assert_eq!(
            axes.expire_stale(start + Duration::from_millis(1_201), 30),
            Some((0, 0))
        );
    }

    #[test]
    fn held_w_remains_combined_with_a_as_a_continues_reporting() {
        let mut axes = DirectionalAxes::default();
        let start = Instant::now();
        axes.update_at(frame(INDEX_W, 358, 358), 30, Some(358), start);

        // The firmware event stream may send frames for A while W is stationary.
        // Every A frame refreshes the global stream heartbeat, not W's own timer.
        for step in 1..=12 {
            let now = start + Duration::from_millis(step * 250);
            let result = axes.update_at(frame(INDEX_A, 358, 358), 30, Some(358), now);
            assert_eq!(result, Some((-23_169, -23_169)), "step {step}");
            assert_eq!(axes.expire_stale(now + Duration::from_millis(100), 30), None);
        }

        // W is still present after three seconds of A-only telemetry updates.
        assert_eq!(axes.current_axes(30), (-23_169, -23_169));
    }

    #[test]
    fn external_key_states_clear_only_released_directions() {
        let mut axes = DirectionalAxes::default();
        axes.update(frame(INDEX_W, 358, 358), 30, Some(358));
        axes.update(frame(INDEX_A, 358, 358), 30, Some(358));

        // W remains physically held, A has a real key-up event.
        assert_eq!(
            axes.clear_released_keys_with_socd(
                [true, false, false, false, false, false, false, false],
                30,
                SocdMode::Subtract,
            ),
            Some((0, -AXIS_MAX))
        );
    }

    #[test]
    fn external_key_state_tracking_disables_telemetry_idle_expiry() {
        let mut axes = DirectionalAxes::default();
        let start = Instant::now();
        axes.set_external_key_state_tracking(true);
        assert_eq!(
            axes.update_at(frame(INDEX_W, 358, 358), 30, Some(358), start),
            Some((0, -AXIS_MAX))
        );
        assert_eq!(
            axes.expire_stale(start + Duration::from_secs(30), 30),
            None
        );
        assert_eq!(axes.current_axes(30), (0, -AXIS_MAX));
    }

    #[test]
    fn right_stick_uses_key_up_to_clear_and_rejects_delayed_samples() {
        let mut axes = DirectionalAxes::with_mapping(DEFAULT_RIGHT_STICK_MAP);
        axes.set_external_key_state_tracking(true);
        let start = Instant::now();
        assert_eq!(
            axes.update_at(frame(INDEX_UP, 358, 358), 30, Some(358), start),
            Some((0, -AXIS_MAX))
        );

        let mut key_states = [false; 8];
        key_states[4] = true; // right-stick forward slot in the shared hook state
        assert!(directional_frame_allowed(Some(4), true, key_states));

        key_states[4] = false; // physical KeyUp
        assert!(!directional_frame_allowed(Some(4), true, key_states));
        assert_eq!(
            axes.clear_released_keys_with_socd(
                [key_states[4], key_states[5], key_states[6], key_states[7], false, false, false, false],
                30,
                SocdMode::Subtract,
            ),
            Some((0, 0))
        );
        assert_eq!(axes.current_axes(30), (0, 0));

        // The global watchdog remains disabled when the physical hook owns key-up.
        assert_eq!(axes.expire_stale(start + Duration::from_secs(30), 30), None);
    }

    #[test]
    fn frame_guard_rejects_unknown_or_released_slots_but_allows_unblocked_telemetry() {
        assert!(!directional_frame_allowed(None, false, [true; 8]));
        assert!(!directional_frame_allowed(Some(8), true, [true; 8]));
        assert!(!directional_frame_allowed(Some(7), true, [true, true, true, true, true, true, true, false]));
        assert!(directional_frame_allowed(Some(7), true, [true; 8]));
        assert!(directional_frame_allowed(Some(7), false, [false; 8]));
    }

    #[test]
    fn ignores_non_directional_sensors() {
        let mut axes = DirectionalAxes::default();
        assert_eq!(axes.update(frame(33, 200, 400), 0, None), None);
        assert!(!is_analog_index(33));
        for index in [INDEX_W, INDEX_A, INDEX_S, INDEX_D] {
            assert!(is_analog_index(index), "default analog index {index} must feed the stick");
        }
        for index in [INDEX_LEFT, INDEX_DOWN, INDEX_UP, INDEX_RIGHT] {
            assert!(!is_analog_index(index), "arrow index {index} must remain a native key by default");
        }
    }
}


#[cfg(test)]
mod trigger_normalization_tests {
    use super::*;

    #[test]
    fn trigger_is_zero_at_or_below_deadzone() {
        assert_eq!(normalize_trigger_value(0, 400, None, 15), 0);
        assert_eq!(normalize_trigger_value(15, 400, None, 15), 0);
    }

    #[test]
    fn trigger_scales_proportionally_from_deadzone_to_full_travel() {
        assert_eq!(normalize_trigger_value(400, 400, None, 0), 255);
        assert_eq!(normalize_trigger_value(200, 400, None, 0), 128);
        assert_eq!(normalize_trigger_value(208, 400, None, 15), 128);
        assert_eq!(normalize_trigger_value(15, 400, None, 15), 0);
    }

    #[test]
    fn manual_full_travel_override_takes_precedence_over_sensor_value() {
        assert_eq!(normalize_trigger_value(358, 420, Some(358), 15), 255);
        assert!(normalize_trigger_value(358, 420, None, 15) < 255);
    }

    #[test]
    fn missing_sensor_max_uses_four_millimetre_fallback() {
        assert_eq!(normalize_trigger_value(400, 0, None, 0), 255);
        assert_eq!(normalize_trigger_value(200, 0, None, 0), 128);
    }
}
