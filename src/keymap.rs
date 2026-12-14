//! Experimentally verified IO Type 68 telemetry index -> Linux keycode map.
//!
//! Indices are the keyboard firmware's `key_index` values, not Linux keycodes.
//! Fn is intentionally omitted: it is normally handled inside the keyboard
//! firmware and has no standard Linux key event.

// Linux input-event-codes.h values (KEY_*).
const KEY_ESC: u16 = 1;
const KEY_1: u16 = 2;
const KEY_2: u16 = 3;
const KEY_3: u16 = 4;
const KEY_4: u16 = 5;
const KEY_5: u16 = 6;
const KEY_6: u16 = 7;
const KEY_7: u16 = 8;
const KEY_8: u16 = 9;
const KEY_9: u16 = 10;
const KEY_0: u16 = 11;
const KEY_MINUS: u16 = 12;
const KEY_EQUAL: u16 = 13;
const KEY_BACKSPACE: u16 = 14;
const KEY_TAB: u16 = 15;
const KEY_Q: u16 = 16;
const KEY_W: u16 = 17;
const KEY_E: u16 = 18;
const KEY_R: u16 = 19;
const KEY_T: u16 = 20;
const KEY_Y: u16 = 21;
const KEY_U: u16 = 22;
const KEY_I: u16 = 23;
const KEY_O: u16 = 24;
const KEY_P: u16 = 25;
const KEY_LEFTBRACE: u16 = 26;
const KEY_RIGHTBRACE: u16 = 27;
const KEY_ENTER: u16 = 28;
const KEY_LEFTCTRL: u16 = 29;
const KEY_A: u16 = 30;
const KEY_S: u16 = 31;
const KEY_D: u16 = 32;
const KEY_F: u16 = 33;
const KEY_G: u16 = 34;
const KEY_H: u16 = 35;
const KEY_J: u16 = 36;
const KEY_K: u16 = 37;
const KEY_L: u16 = 38;
const KEY_SEMICOLON: u16 = 39;
const KEY_APOSTROPHE: u16 = 40;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_BACKSLASH: u16 = 43;
const KEY_Z: u16 = 44;
const KEY_X: u16 = 45;
const KEY_C: u16 = 46;
const KEY_V: u16 = 47;
const KEY_B: u16 = 48;
const KEY_N: u16 = 49;
const KEY_M: u16 = 50;
const KEY_COMMA: u16 = 51;
const KEY_DOT: u16 = 52;
const KEY_SLASH: u16 = 53;
const KEY_RIGHTSHIFT: u16 = 54;
const KEY_LEFTALT: u16 = 56;
const KEY_SPACE: u16 = 57;
const KEY_CAPSLOCK: u16 = 58;
const KEY_SYSRQ: u16 = 99;
const KEY_RIGHTCTRL: u16 = 97;
const KEY_RIGHTALT: u16 = 100;
const KEY_UP: u16 = 103;
const KEY_PAGEUP: u16 = 104;
const KEY_LEFT: u16 = 105;
const KEY_RIGHT: u16 = 106;
const KEY_DOWN: u16 = 108;
const KEY_PAGEDOWN: u16 = 109;
const KEY_DELETE: u16 = 111;
const KEY_LEFTMETA: u16 = 125;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyMapping {
    pub index: u8,
    pub keycode: u16,
    pub name: &'static str,
}

/// The physical-key map collected from live telemetry on this user's board.
pub const MAPPINGS: &[KeyMapping] = &[
    KeyMapping { index: 0, keycode: KEY_ESC, name: "Esc" },
    KeyMapping { index: 17, keycode: KEY_1, name: "1" },
    KeyMapping { index: 18, keycode: KEY_2, name: "2" },
    KeyMapping { index: 19, keycode: KEY_3, name: "3" },
    KeyMapping { index: 20, keycode: KEY_4, name: "4" },
    KeyMapping { index: 21, keycode: KEY_5, name: "5" },
    KeyMapping { index: 22, keycode: KEY_6, name: "6" },
    KeyMapping { index: 23, keycode: KEY_7, name: "7" },
    KeyMapping { index: 24, keycode: KEY_8, name: "8" },
    KeyMapping { index: 25, keycode: KEY_9, name: "9" },
    KeyMapping { index: 26, keycode: KEY_0, name: "0" },
    KeyMapping { index: 27, keycode: KEY_MINUS, name: "-" },
    KeyMapping { index: 28, keycode: KEY_EQUAL, name: "=" },
    KeyMapping { index: 92, keycode: KEY_BACKSPACE, name: "Backspace" },
    KeyMapping { index: 32, keycode: KEY_TAB, name: "Tab" },
    KeyMapping { index: 33, keycode: KEY_Q, name: "Q" },
    KeyMapping { index: 34, keycode: KEY_W, name: "W" },
    KeyMapping { index: 35, keycode: KEY_E, name: "E" },
    KeyMapping { index: 36, keycode: KEY_R, name: "R" },
    KeyMapping { index: 37, keycode: KEY_T, name: "T" },
    KeyMapping { index: 38, keycode: KEY_Y, name: "Y" },
    KeyMapping { index: 39, keycode: KEY_U, name: "U" },
    KeyMapping { index: 40, keycode: KEY_I, name: "I" },
    KeyMapping { index: 41, keycode: KEY_O, name: "O" },
    KeyMapping { index: 42, keycode: KEY_P, name: "P" },
    KeyMapping { index: 43, keycode: KEY_LEFTBRACE, name: "[" },
    KeyMapping { index: 44, keycode: KEY_RIGHTBRACE, name: "]" },
    KeyMapping { index: 60, keycode: KEY_BACKSLASH, name: "\\" },
    KeyMapping { index: 48, keycode: KEY_CAPSLOCK, name: "Caps Lock" },
    KeyMapping { index: 49, keycode: KEY_A, name: "A" },
    KeyMapping { index: 50, keycode: KEY_S, name: "S" },
    KeyMapping { index: 51, keycode: KEY_D, name: "D" },
    KeyMapping { index: 52, keycode: KEY_F, name: "F" },
    KeyMapping { index: 53, keycode: KEY_G, name: "G" },
    KeyMapping { index: 54, keycode: KEY_H, name: "H" },
    KeyMapping { index: 55, keycode: KEY_J, name: "J" },
    KeyMapping { index: 56, keycode: KEY_K, name: "K" },
    KeyMapping { index: 57, keycode: KEY_L, name: "L" },
    KeyMapping { index: 58, keycode: KEY_SEMICOLON, name: ";" },
    KeyMapping { index: 59, keycode: KEY_APOSTROPHE, name: "'" },
    KeyMapping { index: 76, keycode: KEY_ENTER, name: "Enter" },
    KeyMapping { index: 65, keycode: KEY_Z, name: "Z" },
    KeyMapping { index: 66, keycode: KEY_X, name: "X" },
    KeyMapping { index: 67, keycode: KEY_C, name: "C" },
    KeyMapping { index: 68, keycode: KEY_V, name: "V" },
    KeyMapping { index: 69, keycode: KEY_B, name: "B" },
    KeyMapping { index: 70, keycode: KEY_N, name: "N" },
    KeyMapping { index: 71, keycode: KEY_M, name: "M" },
    KeyMapping { index: 72, keycode: KEY_COMMA, name: "," },
    KeyMapping { index: 73, keycode: KEY_DOT, name: "." },
    KeyMapping { index: 74, keycode: KEY_SLASH, name: "/" },
    KeyMapping { index: 64, keycode: KEY_LEFTSHIFT, name: "Left Shift" },
    KeyMapping { index: 75, keycode: KEY_RIGHTSHIFT, name: "Right Shift" },
    KeyMapping { index: 80, keycode: KEY_LEFTCTRL, name: "Left Ctrl" },
    KeyMapping { index: 81, keycode: KEY_LEFTMETA, name: "Left Win" },
    KeyMapping { index: 82, keycode: KEY_LEFTALT, name: "Left Alt" },
    KeyMapping { index: 83, keycode: KEY_SPACE, name: "Space" },
    KeyMapping { index: 84, keycode: KEY_RIGHTALT, name: "Right Alt" },
    // Index 85 is Fn; it is intentionally not exposed as a Linux key.
    KeyMapping { index: 87, keycode: KEY_RIGHTCTRL, name: "Right Ctrl" },
    KeyMapping { index: 88, keycode: KEY_LEFT, name: "Left" },
    KeyMapping { index: 89, keycode: KEY_DOWN, name: "Down" },
    KeyMapping { index: 90, keycode: KEY_UP, name: "Up" },
    KeyMapping { index: 91, keycode: KEY_RIGHT, name: "Right" },
    // The physical Insert-position key is currently assigned Print Screen in IO Hub.
    KeyMapping { index: 103, keycode: KEY_SYSRQ, name: "PrtSc (Insert position)" },
    KeyMapping { index: 105, keycode: KEY_PAGEUP, name: "Page Up" },
    KeyMapping { index: 106, keycode: KEY_DELETE, name: "Delete" },
    KeyMapping { index: 108, keycode: KEY_PAGEDOWN, name: "Page Down" },
];

pub fn by_index(index: u8) -> Option<&'static KeyMapping> {
    MAPPINGS.iter().find(|mapping| mapping.index == index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_rows_match_the_experimental_capture() {
        assert_eq!(by_index(33).unwrap().name, "Q");
        assert_eq!(by_index(34).unwrap().name, "W");
        assert_eq!(by_index(51).unwrap().name, "D");
        assert_eq!(by_index(108).unwrap().name, "Page Down");
    }

    #[test]
    fn fn_and_unmapped_indices_are_not_emitted() {
        assert!(by_index(85).is_none());
        assert!(by_index(16).is_none());
    }

    #[test]
    fn key_indices_and_linux_keycodes_are_unique() {
        for (i, left) in MAPPINGS.iter().enumerate() {
            for right in MAPPINGS.iter().skip(i + 1) {
                assert_ne!(left.index, right.index, "duplicate firmware index");
                assert_ne!(left.keycode, right.keycode, "duplicate Linux keycode");
            }
        }
    }

    #[test]
    fn navigation_keys_keep_the_captured_indices() {
        assert_eq!(by_index(88).unwrap().name, "Left");
        assert_eq!(by_index(89).unwrap().name, "Down");
        assert_eq!(by_index(90).unwrap().name, "Up");
        assert_eq!(by_index(91).unwrap().name, "Right");
        assert_eq!(by_index(103).unwrap().name, "PrtSc (Insert position)");
        assert_eq!(by_index(105).unwrap().name, "Page Up");
        assert_eq!(by_index(106).unwrap().name, "Delete");
        assert_eq!(by_index(108).unwrap().name, "Page Down");
    }
}
