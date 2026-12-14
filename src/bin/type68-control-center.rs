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
    use std::fs::{self, File};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Stdio};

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

    let logs_dir = package_dir.join("logs");
    fs::create_dir_all(&logs_dir)
        .map_err(|error| format!("Не удалось создать папку журналов {}: {error}", logs_dir.display()))?;
    let stdout_path = logs_dir.join("launcher.stdout.log");
    let stderr_path = logs_dir.join("launcher.stderr.log");
    let stdout_file = File::create(&stdout_path)
        .map_err(|error| format!("Не удалось создать журнал {}: {error}", stdout_path.display()))?;
    let stderr_file = File::create(&stderr_path)
        .map_err(|error| format!("Не удалось создать журнал {}: {error}", stderr_path.display()))?;

    // CREATE_NO_WINDOW suppresses the PowerShell console. Do not pass
    // -WindowStyle Hidden: it can also affect the first WPF window shown
    // by the PowerShell process.
    let status = Command::new("powershell.exe")
        .arg("-NoProfile")
        .arg("-STA")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-File")
        .arg(&script)
        .current_dir(package_dir)
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::from(stderr_file))
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status()
        .map_err(|error| format!(
            "Не удалось запустить Windows PowerShell.\n\n{}",
            error
        ))?;

    if !status.success() {
        let stdout = read_log(&stdout_path);
        let stderr = read_log(&stderr_path);
        let details = [stderr.trim(), stdout.trim()]
            .into_iter()
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let details = if details.is_empty() {
            "PowerShell не записал текст ошибки. Попробуй запустить Type68-ControlCenter.cmd из этой же папки.".to_string()
        } else {
            truncate_chars(&details, 3500)
        };

        return Err(format!(
            "Панель управления завершилась с кодом {}.\n\nПодробности:\n{}\n\nПолные журналы:\n{}\n{}",
            status.code().map_or_else(|| "неизвестно".to_string(), |code| code.to_string()),
            details,
            stdout_path.display(),
            stderr_path.display()
        ));
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn read_log(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[cfg(target_os = "windows")]
fn truncate_chars(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let result: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{result}\n… (полный текст находится в logs)")
    } else {
        result
    }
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
