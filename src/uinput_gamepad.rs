//! Minimal Linux uinput virtual gamepad with two absolute stick axes.

use anyhow::{Context, Result};
use std::fs::{File, OpenOptions};
use std::mem::size_of;
use std::os::fd::AsRawFd;

const UINPUT_MAX_NAME_SIZE: usize = 80;
const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const SYN_REPORT: u16 = 0;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const BUS_VIRTUAL: u16 = 0x06;

// Common gamepad button capabilities help desktop input discovery classify this as a controller.
const GAMEPAD_BUTTONS: &[u16] = &[
    0x130, // BTN_SOUTH
    0x131, // BTN_EAST
    0x133, // BTN_NORTH
    0x134, // BTN_WEST
    0x136, // BTN_TL
    0x137, // BTN_TR
    0x13A, // BTN_SELECT
    0x13B, // BTN_START
    0x13C, // BTN_MODE
    0x13D, // BTN_THUMBL
    0x13E, // BTN_THUMBR
];

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; UINPUT_MAX_NAME_SIZE],
    ff_effects_max: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct InputAbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C)]
struct UinputAbsSetup {
    code: u16,
    absinfo: InputAbsInfo,
}

#[repr(C)]
struct InputEvent {
    time: libc::timeval,
    event_type: u16,
    code: u16,
    value: i32,
}

const fn ioc(dir: u64, kind: u64, nr: u64, size: u64) -> libc::c_ulong {
    ((dir << 30) | (size << 16) | (kind << 8) | nr) as libc::c_ulong
}

const fn io(kind: u64, nr: u64) -> libc::c_ulong {
    ioc(0, kind, nr, 0)
}

const fn iow<T>(kind: u64, nr: u64) -> libc::c_ulong {
    ioc(1, kind, nr, size_of::<T>() as u64)
}

fn ioctl_value(file: &File, request: libc::c_ulong, value: libc::c_ulong) -> Result<()> {
    // UI_SET_*BIT ioctls encode the bit number directly in the third argument.
    let result = unsafe { libc::ioctl(file.as_raw_fd(), request, value) };
    if result < 0 {
        return Err(std::io::Error::last_os_error()).context("uinput capability ioctl failed");
    }
    Ok(())
}

fn ioctl_ptr<T>(file: &File, request: libc::c_ulong, value: &T) -> Result<()> {
    let result = unsafe { libc::ioctl(file.as_raw_fd(), request, value as *const T) };
    if result < 0 {
        return Err(std::io::Error::last_os_error()).context("uinput configuration ioctl failed");
    }
    Ok(())
}

pub struct UinputGamepad {
    file: File,
    created: bool,
    last_axes: Option<(i32, i32)>,
}

impl UinputGamepad {
    pub fn create() -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/uinput")
            .context("cannot open /dev/uinput; load the uinput module and check permissions")?;

        let mut gamepad = Self {
            file,
            created: false,
            last_axes: None,
        };

        let set_evbit = iow::<libc::c_int>(b'U' as u64, 100);
        let set_keybit = iow::<libc::c_int>(b'U' as u64, 101);
        let set_absbit = iow::<libc::c_int>(b'U' as u64, 103);

        ioctl_value(&gamepad.file, set_evbit, EV_SYN as libc::c_ulong)?;
        ioctl_value(&gamepad.file, set_evbit, EV_KEY as libc::c_ulong)?;
        ioctl_value(&gamepad.file, set_evbit, EV_ABS as libc::c_ulong)?;

        for &button in GAMEPAD_BUTTONS {
            ioctl_value(&gamepad.file, set_keybit, button as libc::c_ulong)
                .with_context(|| format!("could not enable gamepad button code {button}"))?;
        }

        for axis in [ABS_X, ABS_Y] {
            ioctl_value(&gamepad.file, set_absbit, axis as libc::c_ulong)
                .with_context(|| format!("could not enable gamepad axis {axis}"))?;
            let setup = UinputAbsSetup {
                code: axis,
                absinfo: InputAbsInfo {
                    value: 0,
                    minimum: -32_767,
                    maximum: 32_767,
                    fuzz: 0,
                    flat: 0,
                    resolution: 0,
                },
            };
            ioctl_ptr(&gamepad.file, iow::<UinputAbsSetup>(b'U' as u64, 4), &setup)
                .with_context(|| format!("could not configure gamepad axis {axis}"))?;
        }

        let mut setup = UinputSetup {
            id: InputId {
                bustype: BUS_VIRTUAL,
                vendor: 0x0001,
                product: 0x0002,
                version: 1,
            },
            name: [0; UINPUT_MAX_NAME_SIZE],
            ff_effects_max: 0,
        };
        let name = b"IO Type 68 Magnetic (Rust Analog Gamepad)";
        setup.name[..name.len()].copy_from_slice(name);
        ioctl_ptr(&gamepad.file, iow::<UinputSetup>(b'U' as u64, 3), &setup)
            .context("UI_DEV_SETUP for gamepad failed")?;

        let result = unsafe { libc::ioctl(gamepad.file.as_raw_fd(), io(b'U' as u64, 1)) };
        if result < 0 {
            return Err(std::io::Error::last_os_error()).context("UI_DEV_CREATE for gamepad failed");
        }
        gamepad.created = true;
        std::thread::sleep(std::time::Duration::from_millis(300));
        Ok(gamepad)
    }

    pub fn emit_axes(&mut self, x: i32, y: i32) -> Result<()> {
        let axes = (x.clamp(-32_767, 32_767), y.clamp(-32_767, 32_767));
        if self.last_axes == Some(axes) {
            return Ok(());
        }

        let events = [
            InputEvent {
                time: libc::timeval { tv_sec: 0, tv_usec: 0 },
                event_type: EV_ABS,
                code: ABS_X,
                value: axes.0,
            },
            InputEvent {
                time: libc::timeval { tv_sec: 0, tv_usec: 0 },
                event_type: EV_ABS,
                code: ABS_Y,
                value: axes.1,
            },
            InputEvent {
                time: libc::timeval { tv_sec: 0, tv_usec: 0 },
                event_type: EV_SYN,
                code: SYN_REPORT,
                value: 0,
            },
        ];
        let bytes = unsafe {
            std::slice::from_raw_parts(
                events.as_ptr() as *const u8,
                size_of::<InputEvent>() * events.len(),
            )
        };
        use std::io::Write;
        self.file.write_all(bytes).context("writing gamepad axes to /dev/uinput failed")?;
        self.last_axes = Some(axes);
        Ok(())
    }
}

impl Drop for UinputGamepad {
    fn drop(&mut self) {
        if self.created {
            unsafe {
                libc::ioctl(self.file.as_raw_fd(), io(b'U' as u64, 2));
            }
            self.created = false;
        }
    }
}
