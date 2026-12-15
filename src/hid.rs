//! HID discovery and report-ID normalization for the keyboard's vendor page.

use anyhow::{bail, Context, Result};
use hidapi::{DeviceInfo, HidApi, HidDevice};

pub const VENDOR_ID: u16 = 0x0C45;
pub const PRODUCT_ID: u16 = 0x0256;
pub const USAGE_PAGE: u16 = 0xFF68;
pub const USAGE: u16 = 0x0061;

pub fn matches_keyboard(info: &DeviceInfo) -> bool {
    info.vendor_id() == VENDOR_ID
        && info.product_id() == PRODUCT_ID
        && info.usage_page() == USAGE_PAGE
        && info.usage() == USAGE
}

pub fn list_devices(api: &HidApi) {
    let mut found = false;
    for info in api.device_list() {
        if info.vendor_id() == VENDOR_ID && info.product_id() == PRODUCT_ID {
            found = true;
            println!(
                "VID:PID={:04x}:{:04x} interface={} usage_page={:04x} usage={:04x} product={}",
                info.vendor_id(),
                info.product_id(),
                info.interface_number(),
                info.usage_page(),
                info.usage(),
                info.product_string().unwrap_or("(unknown)")
            );
            println!("  path: {}", info.path().to_string_lossy());
            if matches_keyboard(info) {
                println!("  -> matching IO Type 68 Magnetic vendor interface");
            }
        }
    }

    if !found {
        println!("No HID interface with VID:PID={VENDOR_ID:04x}:{PRODUCT_ID:04x} found.");
    }
}

pub fn open_keyboard(api: &HidApi) -> Result<HidDevice> {
    let info = api
        .device_list()
        .find(|info| matches_keyboard(info))
        .context("IO Type 68 Magnetic vendor interface not found (usage page 0xFF68, usage 0x61)")?;

    info.open_device(api).context(
        "could not open the vendor HID interface; close IO Hub/browser tabs and check /dev/hidraw permissions",
    )
}

/// hidapi always includes a leading Report ID byte. This descriptor has no
/// numbered reports, so the prefix is 0 and the actual report is 64 bytes.
pub fn write_report(device: &HidDevice, report: &[u8]) -> Result<()> {
    if report.len() != 64 {
        bail!("expected a 64-byte HID report, got {} bytes", report.len());
    }

    let mut with_report_id = [0u8; 65];
    with_report_id[1..].copy_from_slice(report);
    let written = device.write(&with_report_id).context("HID output report write failed")?;
    if written != with_report_id.len() {
        bail!("short HID write: wrote {written} of {} bytes", with_report_id.len());
    }
    Ok(())
}

/// Read one input report, returning only the 64 report-data bytes.
/// hidapi may report the leading zero Report ID as byte 0 (65 bytes total).
pub fn read_report(device: &HidDevice, buffer: &mut [u8; 65], timeout_ms: i32) -> Result<Option<Vec<u8>>> {
    let count = device
        .read_timeout(buffer, timeout_ms)
        .context("HID input report read failed")?;

    if count == 0 {
        return Ok(None);
    }

    let payload = match count {
        65 if buffer[0] == 0 => &buffer[1..65],
        64 => &buffer[..64],
        other => bail!("unexpected HID report length: {other} bytes (expected 64 or 65 with Report ID 0)"),
    };

    Ok(Some(payload.to_vec()))
}

/// Read one blocking report, then drain any already-queued reports without
/// waiting. This keeps the Windows gamepad loop from doing unrelated work
/// between reports that HIDAPI has already received from the device.
pub fn read_report_batch(
    device: &HidDevice,
    buffer: &mut [u8; 65],
    first_timeout_ms: i32,
    max_reports: usize,
) -> Result<Vec<Vec<u8>>> {
    let mut reports = Vec::with_capacity(max_reports.min(16));
    if max_reports == 0 {
        return Ok(reports);
    }

    if let Some(report) = read_report(device, buffer, first_timeout_ms)? {
        reports.push(report);
    } else {
        return Ok(reports);
    }

    while reports.len() < max_reports {
        // HIDAPI documents timeout 0 as a non-blocking read.
        match read_report(device, buffer, 0)? {
            Some(report) => reports.push(report),
            None => break,
        }
    }

    Ok(reports)
}
