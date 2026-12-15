# Аналоговый ввод для IO by Red Square Type 68 Magnetic

Неофициальный open-source проект для владельцев **IO by Red Square Type 68 Magnetic**. Программа считывает данные о ходе магнитных переключателей и передаёт их играм как аналоговый ввод через виртуальный геймпад Xbox 360.

*Analog input for the IO by Red Square Type 68 Magnetic keyboard.*

> **Статус проекта: экспериментальный.** Это пользовательская разработка, не официальный софт Red Square и не продукт производителя клавиатуры. Совместимость с другими моделями не подтверждена.

## Возможности

- Аналоговый левый стик по WASD с настраиваемыми направлениями.
- **Правый стик по стрелкам ← ↓ ↑ →** включён по умолчанию для управления камерой; его можно отключить в панели.
- Виртуальный **Xbox 360 Controller (XInput)** через ViGEmBus на Windows.
- Назначение физических клавиш на кнопки Xbox, включая аналоговые LT/RT.
- Настройка полного хода, мёртвой зоны и обработки противоположных направлений (SOCD).
- Отдельные JSON-профили для разных игр.
- Экспериментальный Linux backend с виртуальными устройствами через `uinput`; второй стик пока доступен только в Windows XInput backend.

## Совместимость

- **Клавиатура:** IO by Red Square Type 68 Magnetic, vendor HID `VID:PID 0C45:0256`.
- **Windows:** Windows 10/11 x64; графическая панель WPF и виртуальный Xbox 360 через ViGEmBus.
- **Linux:** экспериментальный консольный backend с одним аналоговым стиком.
- Совместимость с другими клавиатурами Red Square и другими Hall Effect-моделями **не подтверждена**.

Программа работает с телеметрией клавиатуры и не заменяет IO Hub. Она не настраивает точку срабатывания, Rapid Trigger, подсветку, макросы или постоянные параметры клавиатуры.

## Скачать и запустить (Windows)

Последняя сборка: **[v0.6.9 — GitHub Releases](https://github.com/gogottigo/io-type68-analog-input/releases/tag/v0.6.9)**.

1. Установи [ViGEmBus 1.22.0](https://github.com/nefarius/ViGEmBus/releases/tag/v1.22.0).
2. Скачай ZIP из раздела Assets и полностью распакуй его в обычную папку.
3. Закрой IO Hub, если он открыт.
4. Запусти `Type68-ControlCenter.exe` из корня распакованной папки.
5. Нажми «Проверить устройство», затем запусти виртуальный контроллер и проверь его через `joy.cpl`.

`target/release/type68-driver.exe` — служебный backend, его не нужно запускать вручную. Альтернативный запуск панели — `Type68-ControlCenter.cmd`. Подробности и устранение неполадок: [README-RU-START.md](README-RU-START.md).

ViGEmBus 1.22.0 — последняя официальная версия проекта ViGEmBus; сам проект архивирован и больше не развивается. Учитывай это ограничение при установке.

## Сборка из исходников

Для Windows x64 нужны Rust 1.85+ и Visual Studio Build Tools с компонентом **Desktop development with C++** и Windows SDK.

```powershell
cargo test --locked
cargo build --release --locked --bins
.\package-windows.ps1
```

Готовый ZIP появится в папке `dist`.

## Команды и технические заметки

```bash
cargo test
cargo build --release
cargo run --release -- list
cargo run --release -- telemetry
```

`telemetry [--raw]` is the diagnostic mode: it enables temporary telemetry with `0x66`, decodes `55 FB` frames, and sends `0x67` on shutdown.

### Virtual keyboard mode

First make sure the uinput module is available:

```bash
sudo modprobe uinput
ls -l /dev/uinput /dev/input/event*
```

Close IO Hub before starting the driver. For an initial permission/device test, run:

```bash
sudo ./target/release/type68-driver keyboard
```

The mode does the following:

1. Finds this keyboard's physical Linux input node by VID/PID and temporarily grabs it with `EVIOCGRAB`, preventing duplicate keystrokes from the original HID keyboard interface.
2. Creates a virtual keyboard named `IO Type 68 Magnetic (Rust uinput)`.
3. Enables temporary Hall telemetry (`0x66`) and translates each mapped sensor into a Linux `EV_KEY` press/release.
4. Uses hysteresis: by default a key presses at `0.50 mm` and releases at `0.30 mm`.
5. On Ctrl+C, releases any keys still held, sends telemetry OFF (`0x67`), destroys the virtual device, and releases the physical keyboard grab.

Thresholds can be adjusted:

```bash
sudo ./target/release/type68-driver keyboard --press-mm 0.80 --release-mm 0.50
```

Use `--raw` to also print unrelated reports received from the vendor HID interface.

**Important:** this is the first functional mapping pass. Only the key-index assignments listed below have been empirically checked. The default 0.50/0.30 mm thresholds are starting values, not a claim that they match the keyboard's configured actuation point. The physical keyboard is grabbed only for the lifetime of the process; if the program crashes, closing its file handles releases the grab.

### Virtual analog gamepad mode

The `gamepad` command creates a virtual two-axis controller and a separate virtual keyboard. By default, only WASD feeds the left stick:

- W: negative Y (up)
- S: positive Y (down)
- A: negative X (left)
- D: positive X (right)

Arrow keys are not aliases and remain ordinary native keyboard input by default. You can choose a different set of four Type68 keys with `--analog-map FORWARD,LEFT,BACK,RIGHT`, using firmware telemetry indices. For example, `--analog-map 34,49,50,51` is the default WASD mapping. In the Windows Control Center, these four bindings can be edited in the «Привязки» tab and saved in profiles.

The default opposing-direction policy is subtractive (`X = Right − Left`, `Y = Backward − Forward`). Use `--socd neutral` to cancel opposing pairs or `--socd last` to let the most recently activated direction win. Each key uses a linear travel-to-axis response after the deadzone. The combined X/Y vector is then radially clamped to a circle: all 360-degree directions preserve their angle, vectors within the circle keep their analog magnitude, and vectors outside it are scaled to the maximum radius. Thus a full forward+left diagonal is approximately (−23169, −23169), not (−32767, −32767), preventing diagonal movement from being faster than straight movement. All other mapped keys are forwarded as normal keyboard events. The default analog deadzone is 0.15 mm; full travel is scaled to each sensor's reported `maxStroke` (or 4.00 mm if the firmware reports zero). Per-key state is retained while any selected directional telemetry continues; a global 1000 ms idle watchdog clears the stick only after the whole selected directional stream goes quiet.

Run it with:

```bash
sudo modprobe uinput
sudo ./target/release/type68-driver gamepad
```

Optional tuning:

```bash
sudo ./target/release/type68-driver gamepad --deadzone-mm 0.20 --full-mm 3.50
# Opposing-key policy: subtract (default), neutral, or last
sudo ./target/release/type68-driver gamepad --socd last
```

The physical keyboard event node is grabbed while the mode is running to prevent duplicate input. Stop with Ctrl+C from the laptop's built-in keyboard or another terminal. The gamepad axes are centered and held keyboard keys released on shutdown.



### Experimental v2 magnetic-axis polling probe (Windows/Linux)

The `axis-status` command is a diagnostic only; it does not create a virtual controller and does not start the `0x66` event telemetry stream. It follows the IO Hub v2 calibration-polling sequence discovered in the bundled IO Hub application code:

1. Send `SET_CALIBRATION_ON_V2` (`0x69`).
2. Query the eight WASD/arrow sensors with `GET_MAGNETIC_AXIS_STATUS` (`0x68`), using 8-byte key-index slots and 56-byte request chunks.
3. Poll at the IO Hub cadence of approximately 120 ms.
4. On Ctrl+C, send `SET_CALIBRATION_OFF_V2` (`0x6A`).

Run after closing IO Hub:

```powershell
.\target\release\type68-driver.exe axis-status
```

The probe prints each raw `0x68` response and a tentative 8-byte-per-sensor decode (status, ADC, travel). On the tested Type 68 firmware, repeated probes returned zero ADC/travel values even while keys were pressed. Therefore this path is not used by the gamepad backend. Do not run `axis-status` and `gamepad` simultaneously; both need exclusive access to the same vendor HID interface.

### Windows 10/11 x64: virtual Xbox 360 (XInput) backend

The Windows backend is present in `src/windows_backend.rs`. It reads the same Type 68 vendor-HID telemetry and the same Rust `DirectionalAxes` processor as Linux, then publishes a virtual wired Xbox 360 controller through ViGEmBus. This gives games an XInput device. It maps both analog sticks and can optionally translate selected physical keyboard keys into Xbox 360 controls through a system-wide low-level keyboard hook; unassigned keys remain native.

Both sticks use configurable full-travel calibration (use `--full-mm 3.58` for the measured Type 68 travel), the 0.15 mm default deadzone, selectable opposing-direction policy (`--socd subtract|neutral|last`), and radial circular clamp. The default left-stick mapping follows `X = D − A`, `Y = S − W`; the right stick uses the arrows by default and accepts a separate `--right-analog-map FORWARD,LEFT,BACK,RIGHT` mapping. XInput's vertical axes are inverted at the Windows backend boundary. In the Windows backend, Hall telemetry now drives the analog axes independently of digital KeyDown, so analog movement can begin before the IO Hub actuation threshold. The low-level keyboard hook still suppresses the selected native keys and reports KeyDown/KeyUp transitions. On KeyUp, the axis follows the Hall sensor toward rest instead of snapping to zero. Rising samples are ignored for the first 8 ms as a guard against queued reports; after that, new analog movement (including partial re-press below digital KeyDown) is accepted. A 100 ms per-sensor silence timeout clears a released sensor only if that sensor stops reporting before returning to rest; steady sub-threshold holds remain active while reports continue. A per-key resting offset is captured only from a telemetry sample observed while that key is up; samples received while the key is already down are ignored until a baseline is available. If the first sample arrives during pre-actuation travel, subsequent lower samples while the key remains up can refine the zero point downward. The offset is subtracted from the sensor sample and accounted for in the calibrated full-travel span. The main HID read timeout remains 5 ms. Detailed axis diagnostics are opt-in and disabled by default in the Control Center, CLI defaults, and bundled profiles. Only when `--trace-axes` is explicitly enabled (also exposed by the Control Center detailed axis log), the Windows backend writes `logs/axis-diagnostics-<timestamp>.csv` with every sample from configured stick keys, per-key HID intervals, observed keyboard-hook transitions, sensor offsets, and calculated XInput coordinates.

**Analog calibration note:** keep the configured movement keys fully released when starting the controller, until each key produces a `SENSOR baseline` line in the detailed axis log; samples received while a key is already down cannot establish its resting offset. This lets the backend capture each sensor's resting offset and reduces stick drift. The IO Hub digital actuation point no longer gates analog-axis movement; the configured deadzone and full-travel value determine the effective analog range.

**Prerequisites (Windows x64):**

1. Install Rust 1.85+ for the `x86_64-pc-windows-msvc` target. If the MSVC linker is missing, install Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK.
2. Close IO Hub and any browser tab that has the keyboard's vendor HID interface open.

Build using Windows PowerShell from the project directory. If PowerShell blocks local scripts, run `Set-ExecutionPolicy -Scope Process Bypass` in that window first:

```powershell
.\build-windows.ps1
.\target\release\type68-driver.exe list
```

`list` must show `VID:PID=0c45:0256` and the vendor interface with usage page `ff68`, usage `0061`. If it does not, stop here: the Windows process cannot yet open the keyboard telemetry interface.

Only after the build succeeds and `list` finds the vendor interface, install the last official [ViGEmBus Setup 1.22.0](https://github.com/nefarius/ViGEmBus/releases/tag/v1.22.0). Restart Windows if its installer requests it.

Start the controller:

```powershell
.\run-windows-gamepad.ps1 -FullMm 3.58 -DeadzoneMm 0.15 -TraceAxes
```

Or invoke it directly:

```powershell
.\target\release\type68-driver.exe gamepad --full-mm 3.58 --deadzone-mm 0.15 --trace-axes --socd subtract
```

To test Space as the virtual Xbox Y button, append `--space-as-y`:

```powershell
.\target\release\type68-driver.exe gamepad --full-mm 3.58 --deadzone-mm 0.15 --socd subtract --space-as-y
```

While the driver is running, open `joy.cpl`. A virtual **Xbox 360 Controller** should appear. Open its Properties and confirm that the left stick follows the four selected keys (W/A/S/D by default). Press Ctrl+C in the driver window to center and unplug the virtual controller.

By default the Windows backend installs a low-level keyboard hook, tracks down/up transitions, and suppresses only the configured analog-stick keys from all physical keyboards while it runs. The left and right stick maps are separate and can be edited in the Control Center; the right stick uses the arrows by default. This is a best-effort duplicate-input workaround, not a HID keyboard filter. Some games that read the physical keyboard through Raw Input may still observe the original key stream. It also means you should not type the selected direction keys in other applications while the hook is active. `--no-block-keys` disables suppression of the selected analog keys and is intended for diagnosis.

**Important maintenance caveat:** ViGEmBus was archived by its maintainer on November 2, 2023; 1.22.0 is its final official release and it no longer receives updates. This is a practical first XInput prototype, not the long-term driver choice. An actively developed alternative is [libvirtualhid](https://github.com/LizardByte/libvirtualhid/): it uses a UMDF2/VHF Windows package and supports HID gamepads for DirectInput, SDL/HIDAPI and GameInput; its Windows driver requires a license, targets Windows 11 x64, and has only a best-effort Windows 10 path. The current project has not yet been ported to that API.

## Verified key-index map

The numbers in this table are firmware telemetry `key_index` values, not Linux keycodes.

| Physical key | `key_index` | Physical key | `key_index` |
|---|---:|---|---:|
| Esc | 0 | Tab | 32 |
| 1–9 | 17–25 | 0 | 26 |
| - / = | 27 / 28 | Backspace | 92 |
| Q–P | 33–42 | [ / ] | 43 / 44 |
| \\ | 60 | Caps Lock | 48 |
| A–L | 49–57 | ; / ' | 58 / 59 |
| Enter | 76 | Z–M | 65–71 |
| , / . / / | 72 / 73 / 74 | Left / Right Shift | 64 / 75 |
| Left Ctrl | 80 | Left Win | 81 |
| Left Alt / Space / Right Alt | 82 / 83 / 84 | Fn | 85 (not emitted) |
| Right Ctrl | 87 | Arrows ← ↓ ↑ → | 88 / 89 / 90 / 91 |
| Insert-position key (assigned PrtSc in IO Hub) | 103 | Page Up | 105 |
| Delete | 106 | Page Down | 108 |

The physical Insert-position key currently outputs Linux Print Screen (`KEY_SYSRQ`) to match the IO Hub assignment you reported. Change the mapping in `src/keymap.rs` to `KEY_INSERT` if you prefer the original Insert function.

Fn is not emitted as a Linux key: on most keyboards it is interpreted internally by the keyboard firmware. Because this first version grabs the physical keyboard event node, firmware-layer shortcuts that bypass the Hall telemetry stream (for example, special Fn combinations) are not forwarded yet. The board has no separate Right Win key.

## Debian 13 prerequisites

```bash
sudo apt update
sudo apt install --no-install-recommends build-essential pkg-config libudev-dev rustc cargo
```

`hidapi` uses its Linux hidraw backend. The program also needs access to `/dev/uinput` and the matching `/dev/input/event*` node. Running as root is a convenient first test; for permanent use, configure narrowly scoped udev permissions for this VID/PID and `/dev/uinput` rather than making input devices world-writable.

Close IO Hub/browser tabs before opening the vendor HID interface so another process does not own it.

## Telemetry analyzer (v0.6.3)

The diagnostic CLI can measure the arrival timing of decoded `55 FB` telemetry reports without running the virtual gamepad:

```bash
type68-driver.exe analyze --duration 60 --csv telemetry.csv
```

- `--duration SEC` sets the collection time (1–3600 seconds; default 30).
- `--csv PATH` writes each decoded frame, its monotonic timestamp, inter-report interval, key index, status, and sensor values.
- The summary reports average report rate, interval min/median/mean/p95/p99/max, interval standard deviation, and long intervals above 1.5× the median.
- `Ctrl+C` ends collection early. The driver sends the telemetry OFF command when the measurement exits.

The reported rate is the observed rate of decoded telemetry frames, not the HID read timeout or necessarily the keyboard's USB polling rate. A long interval is a timing gap and does not by itself prove a lost USB packet. Compare runs using the same key/action and conditions.

## Protocol notes

- Vendor HID report size: 64 bytes.
- HFD request starts with `AA`, followed by command, payload length, 16-bit address, and header flags; the payload starts at byte 8.
- Telemetry frames start with `55 FB` and are at least 14 bytes long.
- IO Hub v2 calibration polling uses `0x69` (ON), `0x68` (GET magnetic-axis status), and `0x6A` (OFF). Requests place each key index at the start of an 8-byte slot; the IO Hub app groups at most `reportSize - 8` request bytes per HFD packet and polls every 120 ms. The Rust `axis-status` command is a diagnostic reproduction of this path, not yet a replacement for live telemetry.
- Telemetry offsets: key index 2, status 3, max value 4–5, min value 6–7 (masked with `0x7FFF`), current value 8–9, stroke 10–11, max stroke 12–13; multibyte values are little-endian.
- Stroke values are hundredths of a millimetre.

This is an experimental userspace driver, not a kernel module. It does not currently configure actuation, Rapid Trigger, lighting, macros, or persistent keyboard settings.


## Windows GUI: Type68 Control Center (experimental v0.5)

### Analog Xbox triggers (v0.5)

- Mapping a physical Type68 key to LT or RT now sends its continuous Hall travel as an XInput analog trigger value from 0 to 255.
- The same `DeadzoneMm` and `FullMm` settings as the left stick are applied. If the firmware omits `maxStroke`, the driver uses the 4.00 mm fallback.
- LT/RT physical key events are suppressed by the keyboard hook but are not emitted as digital trigger clicks. The analog value is updated from `0x66` telemetry.
- Trigger telemetry is accepted while the mapped physical key is down; a Windows keyboard-hook key-up event immediately releases the corresponding trigger. Set the IO Hub actuation point low to expose as much of the travel range as possible.
- For the widest usable range, set the mapped key's IO Hub actuation point as low as practical.


A Windows PowerShell 5.1 + WPF front-end is included. It uses the existing Rust driver, stores configuration in JSON profiles, and requires no Electron, Python, or Node.js runtime.

1. Build with `.\build-windows.ps1` or use **Собрать драйвер** in the GUI.
2. Launch `Type68-ControlCenter.cmd`.
3. In **Аналог**, tune full travel, deadzone, SOCD, response curve, selected-key blocking, and diagnostics.
4. In **Привязки**, map each of the 17 Xbox 360 controls to a physical Type68 key using the corresponding dropdown.
5. Save the mapping in a profile, then start the driver from **Обзор**.

### Xbox button mapping

The editor lists A/B/X/Y, LB/RB, LT/RT, D-pad directions, Start, Back, left/right stick clicks, and Guide. Each control has its own keyboard-key dropdown. A physical key cannot be assigned to two Xbox controls; keys already reserved for the analog stick are also rejected. The same validation is repeated inside the Rust driver before starting.

LT and RT now use the mapped key’s magnetic travel as analog pressure (0–255). Other Xbox controls remain digital. Guide is exposed through ViGEm, but individual games or XInput wrappers may ignore it. Mapped physical keys are suppressed while the virtual gamepad is running.

The `Skyrim.json` profile keeps Space mapped to Xbox Y (jump). `Default.json` leaves all Xbox buttons unassigned. Older profile files containing `SpaceButton` are still imported as a Space-to-A/B/X/Y mapping.

### Analog left stick

By default, only WASD controls the left analog stick (W/A/S/D = forward/left/back/right). Arrow keys remain ordinary keyboard input and are not blocked. The four analog directions remain configurable, but each must use a distinct key; the driver also prevents one key from being assigned both to the stick and to an Xbox button.

### Driver start/stop

The GUI's Stop button sends `STOP` to a TCP listener bound only to `127.0.0.1` (default port 39068). This asks the driver to center the axes and send `SET_SIMULATION_TEST_OFF` before exit. The control listener is enabled only when `--control-port PORT` is supplied. Do not expose this port beyond loopback.

CLI example:

```powershell
.\target\release\type68-driver.exe gamepad --full-mm 3.58 --deadzone-mm 0.15 --socd subtract --curve linear --analog-map 34,49,50,51 --button-map 83=y,66=a --control-port 39068
```

The `--button-map` syntax is `TYPE68_KEY_INDEX=XBOX_CONTROL`, separated by commas. Use `none` to disable all Xbox button mappings. Legacy `--space-as-y` and `--space-as-button` flags remain supported for compatibility.


## v0.5.3 — Trigger release guard

The Windows backend now queues LT/RT key edges. A physical key-up immediately sends zero for that trigger, and stale non-zero Hall samples are ignored until the sensor reports a value within the deadzone. LT and RT are guarded independently. See `CHANGELOG-v0.5.3-RU.md`.

## v0.5.4 — release packaging

The Windows GUI now distinguishes process launch from confirmed HID/telemetry readiness. The initial Xbox button map is neutral and matches `profiles/Default.json`; Space → Y remains in the `Skyrim` profile. A Windows x64 GitHub Actions workflow tests, builds, and packages the end-user ZIP for `v*` tags. See `CHANGELOG-v0.5.4-RU.md` and `README-RU-START.md`.


### Windows axis sample validation (v0.6.6)

The Windows backend ignores a narrow class of inconsistent zero-travel telemetry samples (`stroke=0`, `maxStroke=0` while the current sensor value is far from its calibrated rest value). Valid rest samples and non-zero travel samples with an omitted `maxStroke` are retained. With detailed axis tracing enabled, ignored samples are written to the axis diagnostics CSV as `INVALID_ZERO_SAMPLE_IGNORED`.

Windows detailed axis diagnostics also logs every decoded telemetry frame outside the configured stick maps as `UNMAPPED_HID_FRAME`. Inconsistent zeroed partial frames are marked `INVALID_ZERO_SAMPLE_IGNORED` and excluded from axis updates.

### Input pipeline improvements (v0.6.8)

- Windows HID input now waits for the first report and then drains a bounded queue of up to 128 already-available reports without blocking between them.
- Added per-key response curves: `linear` (default), `precision` and `responsive`. The curve is applied to each normalized direction before SOCD resolution and radial limiting.
- The default remains linear and unsmoothed to preserve latency and the original control feel.
- The event-driven sensor state is retained between reports; individual keys do not time out merely because their firmware stream is quiet while held.

### Build fix (v0.6.7)

Fixed two Windows diagnostic logger calls to pass physical key state as `Option<bool>`, matching the logger signature.


### Diagnostics defaults (v0.6.9)

Verbose axis/trigger tracing is disabled by default. The `TraceAxes` setting is false in the GUI fallback configuration and bundled profiles, and the CLI gamepad default does not enable `--trace-axes`. The high-volume per-frame CSV and trace lines are generated only after explicit opt-in. Short launcher and driver stdout/stderr logs remain available for startup and error troubleshooting.
