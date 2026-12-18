# gloriousctl

A small CLI to set up Glorious mice without Glorious CORE on Windows and Linux.

[![Rust](https://img.shields.io/badge/2024-dea184?logo=rust&logoColor=white)](https://doc.rust-lang.org/edition-guide/rust-2024/)
[![Release](https://img.shields.io/github/v/release/MihaiStreames/gloriousctl?label=release)](https://github.com/MihaiStreames/gloriousctl/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/MihaiStreames/gloriousctl/ci.yml?branch=master&label=ci)](https://github.com/MihaiStreames/gloriousctl/actions/workflows/ci.yml)
[![License](https://img.shields.io/github/license/MihaiStreames/gloriousctl?label=license)](LICENSE)

> [!NOTE]
> gloriousctl is not affiliated with, endorsed by, or supported by Glorious. "Glorious", "Glorious CORE" and "Model O" are their trademarks, used here only to say what this works with.

## About

I was tired of opening Glorious CORE every time I wanted to change an LED or a DPI stage, and it doesn't exist on Linux at all. So I pulled the protocol for my two mice out of CORE and wrote this minimal tool.

It only covers my mice. Adding yours is welcome, see [Add a device](#add-a-device).

## Supported devices

| Mouse              | Cable       | Dongle      | Bluetooth |
| ------------------ | ----------- | ----------- | --------- |
| Model O 2 Wireless | `093A:822A` | `093A:822D` | No        |
| Model O Wireless   | `258A:2011` | `258A:2022` | n/a       |

## What it does, what it doesn't

| Feature                               | Glorious CORE | gloriousctl                                  |
| ------------------------------------- | ------------- | -------------------------------------------- |
| DPI stages (1-6) and their colors     | Yes           | Yes                                          |
| Polling rate                          | Yes           | Yes                                          |
| Debounce                              | Yes           | Yes                                          |
| Lift-off distance                     | Yes           | Model O 2 (CORE's Model O option is a no-op) |
| Motion sync                           | Model O 2     | Model O 2                                    |
| Sleep timer                           | Model O 2     | Model O 2                                    |
| LED effect, colors, speed, brightness | Yes           | Yes                                          |
| Separate wired / wireless brightness  | Yes           | Yes                                          |
| 3 onboard profiles                    | Yes           | Yes                                          |
| Battery level                         | Yes           | Yes (`watch` on the O 2, `status` on the O)  |
| Firmware version                      | Yes           | Model O                                      |
| Linux                                 | No            | Yes                                          |
| Button remapping and macros           | Yes           | No                                           |
| Firmware updates                      | Yes           | No, use CORE                                 |
| Dongle pairing                        | Model O 2     | No                                           |
| RGB sync with other Glorious devices  | Model O 2     | No                                           |
| Bluetooth                             | Model O 2     | No                                           |

Each protocol was recovered from CORE and is tested byte for byte against it.

## Install

### Installers

```sh
# linux
curl -LsSf https://github.com/MihaiStreames/gloriousctl/releases/latest/download/gloriousctl-installer.sh | sh

# windows
powershell -c "irm https://github.com/MihaiStreames/gloriousctl/releases/latest/download/gloriousctl-installer.ps1 | iex"
```

Or download the archive for your platform from the [latest release](https://github.com/MihaiStreames/gloriousctl/releases/latest).

### From source

```sh
git clone https://github.com/MihaiStreames/gloriousctl.git
cd gloriousctl
cargo install --locked --path .
```

It builds on stable Rust. `rust-toolchain.toml` pins nightly only for `rustfmt`.

On Linux, hidapi's hidraw backend needs the udev headers:

```sh
apt install libudev-dev pkg-config   # debian / ubuntu
dnf install systemd-devel            # fedora
pacman -S systemd-libs               # arch
```

### Linux permissions

> [!NOTE]
> Normal users can't open hidraw devices, so add a udev rule, then replug the dongle or cable:
>
> ```sh
> # in /etc/udev/rules.d/70-gloriousctl.rules
> KERNEL=="hidraw*", ATTRS{idVendor}=="093a", ATTRS{idProduct}=="822a|822d", TAG+="uaccess"
> KERNEL=="hidraw*", ATTRS{idVendor}=="258a", ATTRS{idProduct}=="2011|2022", TAG+="uaccess"
> sudo udevadm control --reload-rules && sudo udevadm trigger
> ```

Close Glorious CORE while using gloriousctl, or the two will fight over the mouse.

## Usage

```sh
gloriousctl list     # find the mouse
gloriousctl show     # print saved settings
gloriousctl status   # battery and firmware (Model O)
gloriousctl watch    # battery and profile messages (Model O 2)

gloriousctl dpi --stages 400,800,1600 --active 2
gloriousctl dpi --colors ff0000,00ff00,0000ff
gloriousctl perf --polling 1000 --debounce 2
gloriousctl perf --lod 1 --motion-sync off --sleep 5   # Model O 2 only

gloriousctl led --effect solid --colors 00ffaa --brightness 40
gloriousctl led --effect breathing --colors ff0000,0000ff --speed 30
gloriousctl led --brightness 80 --wireless-brightness 0   # dark when wireless
gloriousctl led --effect off

gloriousctl switch 2                # change the active profile
gloriousctl -p 3 dpi --stages 800   # edit another profile
gloriousctl apply                   # send every saved profile
```

| Flag        | Short | Description                                             |
| ----------- | ----- | ------------------------------------------------------- |
| `--model`   | `-m`  | `o2` or `o`, when more than one mouse is plugged in     |
| `--profile` | `-p`  | Onboard profile (1-3) to edit instead of the active one |
| `--via`     |       | `usb` or `dongle` (the cable wins by default)           |
| `--dry-run` |       | Print the packets instead of sending them               |
| `--config`  |       | Use another settings file                               |

LED effects: `off`, `glorious` (rainbow), `seamless-breathing`, `breathing`, `solid`, `breathing-single`, `tail`, `rave`, `wave`. Speed and brightness go from 0 to 100. DPI goes up to 26000 on the Model O 2 and 19000 on the Model O, in steps of 50.

## Settings

Neither mouse can report its settings back, which is why CORE keeps them on disk. gloriousctl does the same, with one section per mouse:

- Windows: `%APPDATA%\gloriousctl\config.toml`
- Linux: `~/.config/gloriousctl/config.toml`

Each command updates the file and sends the change. You can also edit the file by hand and run `gloriousctl apply`.

## Add a device

Glorious mice speak one of a handful of protocols, and all of them live in CORE's main process, in `out/main/index.js` inside its `app.asar`. With [bun](https://bun.sh) installed, this copies that one file into the current folder:

```sh
bunx @electron/asar extract-file "<Glorious CORE>/resources/app.asar" out/main/index.js
```

In `index.js`, search for your mouse's name. Its definition gives the VID, PIDs and HID collections, and `DeviceProductIdHandlerMap` near the end says which handler class speaks to it. Then:

1. Add `src/devices/<mouse>.rs` with its IDs, its packet builders, and its settings laid out the way the mouse keeps them. Then write an `impl Mouse` for it (the trait is in `src/devices/mouse.rs`): `profile_mut` says where each setting lives, and `send` and `switch` say how settings reach the mouse. You don't write any commands, they're shared. Start from whichever existing mouse is closer. The Model O 2 keeps everything per profile and sends settings in groups. The Model O keeps some settings for the whole mouse and sends one setting per command.
2. Register it in the `Model` enum and in `run` in `src/devices/mod.rs`, and add its section to `Config` in `src/config.rs`.
3. Add `defaults/<mouse>.toml`.
4. Add `tools/golden_<mouse>.ts`, which runs CORE's own packet builders on fixed inputs, and check your builders against its output in `tests/<mouse>.rs`.
5. Add its IDs to the udev rule above.

If your mouse uses a handler that's already here, it may only need its IDs and limits.

## Verification

`tests/golden/<mouse>.json` holds the packets that CORE's own builder functions produce for a set of inputs. The builders are taken from your CORE install at run time, none of CORE's code is in this repo. `cargo test` checks that gloriousctl builds the same bytes for the same inputs.

To regenerate them (needs a CORE install and [bun](https://bun.sh)):

```sh
bun tools/golden_model_o2_wireless.ts index.js > tests/golden/model_o2_wireless.json
bun tools/golden_model_o_wireless.ts index.js > tests/golden/model_o_wireless.json
```

## License

MIT. See [LICENSE](LICENSE).

<div align="center">
  Made with ❤️
</div>
