# Third-party components and notices

Type68 Control Center includes or relies on third-party software. Each component remains subject to its own license and terms. Consult the corresponding project for the complete license text and notices.

- **Rust crates:** `hidapi`, `vigem-client`, `anyhow`, `ctrlc`, and their transitive dependencies are resolved by Cargo. The source repository's `Cargo.toml` and `Cargo.lock` identify the dependency set used for a particular build; consult each crate's package metadata for its license.
- **ViGEmBus:** the Windows virtual Xbox 360 device is provided by the separately installed ViGEmBus driver. This project does not bundle or redistribute its installer. The last official release is 1.22.0: <https://github.com/nefarius/ViGEmBus/releases/tag/v1.22.0>.
- **ViGEmBus maintenance status:** the upstream project was archived by its maintainer on November 2, 2023. It is no longer actively maintained. Install it only from the official upstream release page and review the upstream terms before use.

Type68 Control Center is an independent community project and is not affiliated with IO, ViGEm, or Nefarius.
