# Type68 Control Center

Windows userspace driver and control panel for **IO Type 68 Magnetic** (`VID 0x0C45`, `PID 0x0256`).

## First source import

The repository bootstrap workflow is ready. The source archive must be added once:

1. Download `type68-control-center-v0.5.4-source.zip` from the project handoff.
2. In GitHub, open `source-payload/` and choose **Add file → Upload files**.
3. Upload the ZIP with the exact name `type68-control-center-v0.5.4-source.zip` and commit to `main`.

GitHub Actions verifies the archive SHA-256, expands all original source files into the repository root, removes temporary payload files and the one-time bootstrap workflow, generates and commits `Cargo.lock`, then runs Windows x64 tests and a release build. A successful build uploads `Type68-ControlCenter-v0.5.4-win-x64.zip` as a workflow artifact.

The run currently visible in Actions completed successfully but skipped test/build steps because the source archive had not yet been uploaded. This is expected.

## Windows dependencies

The virtual Xbox 360 backend uses the separately installed ViGEmBus 1.22.0 driver. It is not bundled. ViGEmBus upstream is archived; consult the official upstream release and the project's third-party notices once the source import is complete.

## Release status

v0.5.4 is a candidate user release. It still needs successful Windows CI and a physical keyboard test, especially LT/RT release behavior in GTA IV.
