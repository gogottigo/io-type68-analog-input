#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
fn main() {
    if let Err(message) = launch_control_center() {
        show_error(&message);
        std::process::exit(1);
    }
}

#[cfg(target_os = "windows")]
fn launch_control_center() -> Result<(), String> {
    use std::process::Command;
    use std::os::windows::process::CommandExt;

    let executable = std::env::current_exe()
        .map_err(|error| format!("Не удалось определить путь к программе: {error}"))?;
    let package_dir = executable
        .parent()
        .ok_or_else(|| "Не удалось определить папку программы.".to_string())?;
    let script = package_dir.join("Type68-ControlCenter.ps1");

    if !script.is_file() {
        return Err(format!(
            "Не найден файл интерфейса:\n{}\n\nРаспакуй весь архив Type68 Control Center в одну папку и запускай Type68-ControlCenter.exe оттуда.",
            script.display()
        ));
    }

    let status = Command::new("powershell.exe")
        .arg("-NoProfile")
        .arg("-STA")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-WindowStyle")
        .arg("Hidden")
        .arg("-File")
        .arg(&script)
        .current_dir(package_dir)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status()
        .map_err(|error| format!(
            "Не удалось запустить Windows PowerShell.\n\n{}",
            error
        ))?;

    if !status.success() {
        return Err(format!(
            "Панель управления завершилась с кодом {}.\n\nПроверь Type68-ControlCenter.ps1 и журнал событий Windows.",
            status.code().map_or_else(|| "неизвестно".to_string(), |code| code.to_string())
        ));
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn show_error(message: &str) {
    use std::os::windows::ffi::OsStrExt;

    let text: Vec<u16> = std::ffi::OsStr::new(message)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let title: Vec<u16> = std::ffi::OsStr::new("Type68 Control Center")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }

    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            0x0000_0010 | 0x0004_0000, // MB_ICONERROR | MB_TOPMOST
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("Type68-ControlCenter.exe is a Windows-only launcher.");
}
