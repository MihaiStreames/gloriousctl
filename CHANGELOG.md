# Changelog

All notable changes to gloriousctl.

## [0.2.0] - 2026-12-24

### Added

- Untested support for eight more mice that speak the same protocols: Model O 2 Mini, D 2, O Minus, O Pro, D, D Minus, D Pro and Series One Pro, all Wireless. gloriousctl warns when it talks to one
- `gloriousctl firmware` checks whether Glorious has newer firmware, without installing it

### Changed

- `gloriousctl list` works even when the settings file is broken

### Fixed

- Model O: a command that the dongle dropped is sent again. Before, the reply to the previous command was taken for its own
- With several mice connected, the error names each one once
- A save that fails halfway no longer damages the settings file

## [0.1.0] - 2026-12-08

### Added

- Model O 2 Wireless support, over the cable and the dongle
- Model O Wireless support, over the cable and the dongle
- Separate LED brightness for wired and wireless, so the LEDs can stay dark on battery
- `gloriousctl status` shows the Model O Wireless's battery level and firmware version, `gloriousctl watch` prints the battery and profile messages the Model O 2 sends on its own
- Settings saved per mouse in `config.toml` (`%APPDATA%\gloriousctl` on Windows, `~/.config/gloriousctl` on Linux), and `gloriousctl apply` sends them all again
- Built-in defaults for each mouse in `defaults/`: one white 1000 DPI stage, the rainbow effect on the cable and no light when wireless
- `--dry-run` prints the packets instead of sending them
- Every packet is checked byte for byte against what Glorious CORE itself sends
- Prebuilt Windows and Linux binaries on each release
