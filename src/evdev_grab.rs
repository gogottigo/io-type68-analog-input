//! Grab the physical keyboard's evdev node so its ordinary HID key events do
//! not duplicate the virtual events generated from Hall telemetry.

use anyhow::{bail, Context, Result};
use std::fs::{self, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::mem::size_of;

const EV_KEY: u64 = 0x01;
const KEY_A: usize = 30;
const KEY_ENTER: usize = 28;

#[repr(C)]
#[derive(Default)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

const fn ioc(dir: u64, kind: u64, nr: u64, size: u64) -> libc::c_ulong {
    ((dir << 30) | (size << 16) | (kind << 8) | nr) as libc::c_ulong
}

fn ev_iocgbit(event_type: u64, len: usize) -> libc::c_ulong {
    ioc(2, b'E' as u64, 0x20 + event_type, len as u64)
}

fn ev_iocgid() -> libc::c_ulong {
    ioc(2, b'E' as u64, 0x02, size_of::<InputId>() as u64)
}

fn ev_iocgrab() -> libc::c_ulong {
    ioc(1, b'E' as u64, 0x90, size_of::<libc::c_int>() as u64)
}

fn ioctl_read<T>(file: &File, request: libc::c_ulong, value: &mut T) -> bool {
    // SAFETY: request size and output pointer match the Linux evdev ioctl ABI.
    unsafe { libc::ioctl(file.as_raw_fd(), request, value as *mut T) >= 0 }
}

fn has_bit(bits: &[u8], bit: usize) -> bool {
    bits.get(bit / 8)
        .map(|byte| byte & (1 << (bit % 8)) != 0)
        .unwrap_or(false)
}

fn event_paths() -> Result<Vec<PathBuf>> {
    let entries = fs::read_dir("/dev/input").context("cannot read /dev/input")?;
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let name = path.file_name().and_then(|part| part.to_str()).unwrap_or("");
        if name.starts_with("event") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Opens and EVIOCGRABs all matching keyboard event nodes. The returned file
/// handles must stay alive for the duration of telemetry-to-uinput operation.
pub fn grab_physical_keyboard() -> Result<Vec<File>> {
    let mut grabbed = Vec::new();
    let mut matching_nodes = 0usize;

    for path in event_paths()? {
        let file = match OpenOptions::new().read(true).write(true).open(&path) {
            Ok(file) => file,
            Err(_) => continue,
        };

        let mut id = InputId::default();
        if !ioctl_read(&file, ev_iocgid(), &mut id)
            || id.vendor != 0x0C45
            || id.product != 0x0256
        {
            continue;
        }

        let mut key_bits = [0u8; 96];
        if !ioctl_read(&file, ev_iocgbit(EV_KEY, key_bits.len()), &mut key_bits)
            || !has_bit(&key_bits, KEY_A)
            || !has_bit(&key_bits, KEY_ENTER)
        {
            continue;
        }
        matching_nodes += 1;

        // EVIOCGRAB consumes the integer value directly (1 = grab).
        let result = unsafe { libc::ioctl(file.as_raw_fd(), ev_iocgrab(), 1 as libc::c_ulong) };
        if result < 0 {
            return Err(std::io::Error::last_os_error())
                .with_context(|| format!("could not grab physical keyboard at {}", path.display()));
        }
        eprintln!("Grabbed physical keyboard input: {}", path.display());
        grabbed.push(file);
    }

    if grabbed.is_empty() {
        if matching_nodes > 0 {
            bail!("found the keyboard's evdev node but could not grab it; check permissions or close other grabbers");
        }
        bail!("could not find the IO Type 68 keyboard under /dev/input/event* (VID:PID 0c45:0256); check permissions and device enumeration");
    }

    Ok(grabbed)
}
