//! Minimal Linux uinput virtual-keyboard backend.

use anyhow::{bail, Context, Result};
use std::fs::{File, OpenOptions};
use std::mem::size_of;
use std::os::fd::AsRawFd;

const UINPUT_MAX_NAME_SIZE: usize = 80;
const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const SYN_REPORT: u16 = 0;
const BUS_VIRTUAL: u16 = 0x06;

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
    // UI_SET_EVBIT/UI_SET_KEYBIT encode the value directly in ioctl's third argument.
    let result = unsafe { libc::ioctl(file.as_raw_fd(), request, value) };
    if result < 0 {
        return Err(std::io::Error::last_os_error()).context("uinput ioctl failed");
    }
    Ok(())
}

fn ioctl_ptr<T>(file: &File, request: libc::c_ulong, value: &T) -> Result<()> {
    // SAFETY: the ioctl request and pointer type match the Linux uinput ABI.
    let result = unsafe { libc::ioctl(file.as_raw_fd(), request, value as *const T) };
    if result < 0 {
        return Err(std::io::Error::last_os_error()).context("uinput ioctl failed");
    }
    Ok(())
}

pub struct UinputKeyboard {
    file: File,
    created: bool,
}

impl UinputKeyboard {
    pub fn create(keycodes: &[u16]) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/uinput")
            .context("cannot open /dev/uinput; check uinput module and permissions")?;

        let mut keyboard = Self { file, created: false };
        let set_evbit = iow::<libc::c_int>(b'U' as u64, 100);
        let set_keybit = iow::<libc::c_int>(b'U' as u64, 101);
        ioctl_value(&keyboard.file, set_evbit, EV_SYN as libc::c_ulong)
            .context("could not enable EV_SYN")?;
        ioctl_value(&keyboard.file, set_evbit, EV_KEY as libc::c_ulong)
            .context("could not enable EV_KEY")?;

        for &keycode in keycodes {
            ioctl_value(&keyboard.file, set_keybit, keycode as libc::c_ulong)
                .with_context(|| format!("could not enable Linux keycode {keycode}"))?;
        }

        let mut setup = UinputSetup {
            id: InputId {
                bustype: BUS_VIRTUAL,
                vendor: 0x0001,
                product: 0x0001,
                version: 1,
            },
            name: [0; UINPUT_MAX_NAME_SIZE],
            ff_effects_max: 0,
        };
        let device_name = b"IO Type 68 Magnetic (Rust uinput)";
        setup.name[..device_name.len()].copy_from_slice(device_name);
        ioctl_ptr(&keyboard.file, iow::<UinputSetup>(b'U' as u64, 3), &setup)
            .context("UI_DEV_SETUP failed")?;

        // UI_DEV_CREATE is _IO('U', 1), with no argument.
        // SAFETY: ioctl takes no third argument for UI_DEV_CREATE.
        let result = unsafe { libc::ioctl(keyboard.file.as_raw_fd(), io(b'U' as u64, 1)) };
        if result < 0 {
            return Err(std::io::Error::last_os_error()).context("UI_DEV_CREATE failed");
        }
        keyboard.created = true;
        // Give the desktop/input stack a short moment to discover the new device.
        std::thread::sleep(std::time::Duration::from_millis(300));
        Ok(keyboard)
    }

    pub fn emit_key(&mut self, keycode: u16, value: i32) -> Result<()> {
        if !matches!(value, 0 | 1 | 2) {
            bail!("invalid EV_KEY value {value}; expected 0 (release), 1 (press), or 2 (repeat)");
        }
        let events = [
            InputEvent {
                time: libc::timeval { tv_sec: 0, tv_usec: 0 },
                event_type: EV_KEY,
                code: keycode,
                value,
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
        self.file.write_all(bytes).context("writing key event to /dev/uinput failed")
    }
}

impl Drop for UinputKeyboard {
    fn drop(&mut self) {
        if self.created {
            // UI_DEV_DESTROY is _IO('U', 2).
            unsafe {
                libc::ioctl(self.file.as_raw_fd(), io(b'U' as u64, 2));
            }
            self.created = false;
        }
    }
}

