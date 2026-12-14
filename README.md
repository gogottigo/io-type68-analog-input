# Type68 Control Center

Windows/Linux userspace driver and control panel for IO Type 68 Magnetic (VID 0x0C45, PID 0x0256).

## Source and first build

The initial source snapshot is stored in `source-bundle/type68-control-center-v0.5.4-source.zip`. On the first push, GitHub Actions extracts that archive into the repository root, commits the expanded source tree, runs the Windows x64 tests and build, and uploads a ready-to-use ZIP artifact.

After the bootstrap workflow completes, the project source is available as ordinary files in the repository. The Windows user guide is `README-RU-START.md`.

## Windows requirements

The virtual Xbox 360 backend requires a separately installed ViGEmBus 1.22.0 driver. The project does not bundle that driver. See the upstream release and the project's third-party notices.

## Status

v0.5.4 is a candidate user release. It still needs a successful Windows CI run and confirmation on a physical IO Type 68 keyboard, including LT/RT release behavior in GTA IV.
