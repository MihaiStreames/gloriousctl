use std::path::PathBuf;

use clap::Args;
use clap::Parser;
use clap::Subcommand;
use clap::ValueEnum;
use clap::builder::styling::AnsiColor;
use clap::builder::styling::Style;
use clap::builder::styling::Styles;

use crate::devices::Model;
use crate::hid::Transport;
use crate::types::Debounce;
use crate::types::Effect;
use crate::types::LiftOff;
use crate::types::Percent;
use crate::types::PollingRate;
use crate::types::ProfileSlot;
use crate::types::RGB;
use crate::types::SleepTimer;

const HEADER: Style = AnsiColor::Green.on_default().bold();
const LITERAL: Style = AnsiColor::Cyan.on_default().bold();
const STYLES: Styles = Styles::styled()
    .header(HEADER)
    .usage(HEADER)
    .literal(LITERAL)
    .placeholder(AnsiColor::Cyan.on_default());

const GLOBAL: &str = "Global options";

const O2_ONLY: &str = "Model O 2 / O 2 Mini / D 2 Wireless only";

const BRIGHTNESS: &str = "Brightness";

/// Configure Glorious mice without Glorious CORE
///
/// gloriousctl saves every change to the config file, so `gloriousctl apply` can send it all again.
#[derive(Parser)]
#[command(version, styles = STYLES, after_help = examples())]
pub struct CLI {
    /// Mouse to talk to [default: the one plugged in]
    #[arg(long, short, global = true, value_enum, help_heading = GLOBAL)]
    pub model: Option<Model>,

    /// Connection to use [default: cable if plugged in, else dongle]
    #[arg(long, global = true, value_enum, value_name = "CONNECTION", help_heading = GLOBAL)]
    pub via: Option<Transport>,

    /// Print the packets instead of sending them, and save nothing
    #[arg(long, global = true, help_heading = GLOBAL)]
    pub dry_run: bool,

    /// Settings file [default: <config dir>/gloriousctl/config.toml]
    #[arg(long, global = true, value_name = "FILE", help_heading = GLOBAL)]
    pub config: Option<PathBuf>,

    /// Onboard profile to edit [default: the active one]
    #[arg(long, short, global = true, value_name = "1-3", help_heading = GLOBAL)]
    pub profile: Option<ProfileSlot>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// List supported mice that are plugged in, and their HID collections
    List,
    /// Print the saved settings and where they live
    Show,
    #[command(flatten)]
    Mouse(MouseCommand),
}

// the commands that need a mouse
#[derive(Subcommand)]
pub enum MouseCommand {
    /// Send the saved settings to the mouse (all profiles, or only --profile)
    Apply,
    /// Switch the active onboard profile
    Switch {
        /// Profile to switch to
        #[arg(value_name = "1-3")]
        slot: ProfileSlot,
    },
    /// Set DPI stages and their indicator colors
    ///
    /// Up to 6 stages, each from 100 to the sensor's limit in steps of 50. The limit is 26000 on the O 2, O 2 Mini and
    /// D 2, and 19000 on the others.
    DPI(DPIArgs),
    /// Set polling rate, debounce and the other sensor settings
    Perf(PerfArgs),
    /// Set the LED effect, colors, speed and brightness
    LED(LEDArgs),
    /// Check whether Glorious has newer firmware
    ///
    /// Asks Glorious's server, and only when you run this. It only checks and links to the update: installing it
    /// still takes Glorious's updater.
    Firmware,
    /// Ask the mouse for its battery level and firmware version
    ///
    /// Not on the O 2, O 2 Mini and D 2: they report their battery on their own, see `gloriousctl watch`.
    Status,
    /// Print the messages the mouse sends on its own
    ///
    /// O 2, O 2 Mini and D 2 only: battery level, profile changes and shortcut button presses.
    Watch {
        /// Stop after this many seconds [default: run until Ctrl+C]
        #[arg(long)]
        seconds: Option<u64>,
    },
}

impl MouseCommand {
    /// Whether the command edits the saved settings, so they need writing back
    pub const fn changes_settings(&self) -> bool {
        !matches!(self, Self::Firmware | Self::Status | Self::Watch { .. })
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum OnOff {
    On,
    Off,
}

impl From<OnOff> for bool {
    fn from(value: OnOff) -> Self {
        matches!(value, OnOff::On)
    }
}

#[derive(Args)]
pub struct DPIArgs {
    /// Stage values, e.g. 400,800,1600
    #[arg(long, value_delimiter = ',', value_name = "DPI,...")]
    pub stages: Option<Vec<u32>>,
    /// One hex color per stage, e.g. ff0000,00ff00,0000ff
    #[arg(long, value_delimiter = ',', value_name = "HEX,...")]
    pub colors: Option<Vec<RGB>>,
    /// Stage in use, counting from 1
    #[arg(long, value_name = "STAGE")]
    pub active: Option<u8>,
}

#[derive(Args)]
pub struct PerfArgs {
    /// Polling rate: 125, 250, 500 or 1000
    #[arg(long, value_name = "HZ")]
    pub polling: Option<PollingRate>,
    /// Click debounce, 0-16
    #[arg(long, value_name = "MS")]
    pub debounce: Option<Debounce>,
    /// Lift-off distance: 1 or 2
    #[arg(long, value_name = "MM", help_heading = O2_ONLY)]
    pub lod: Option<LiftOff>,
    /// Motion sync
    #[arg(long, value_enum, help_heading = O2_ONLY)]
    pub motion_sync: Option<OnOff>,
    /// Wireless sleep timer, 1-15, or 0 to disable
    #[arg(long, value_name = "MINUTES", help_heading = O2_ONLY)]
    pub sleep: Option<SleepTimer>,
}

#[derive(Args)]
pub struct LEDArgs {
    /// Lighting effect
    #[arg(long, value_enum)]
    pub effect: Option<Effect>,
    /// Up to 6 hex colors, e.g. ff0000,0000ff
    #[arg(long, value_delimiter = ',', value_name = "HEX,...")]
    pub colors: Option<Vec<RGB>>,
    /// Effect speed, 0-100
    #[arg(long, value_name = "PERCENT")]
    pub speed: Option<Percent>,
    /// Brightness, 0-100 (0 = off)
    #[arg(long, value_name = "PERCENT", help_heading = BRIGHTNESS)]
    pub brightness: Option<Percent>,
    /// Separate brightness when wireless, 0-100, e.g. 0 to keep the LEDs dark on battery
    #[arg(long, value_name = "PERCENT", conflicts_with = "same_brightness", help_heading = BRIGHTNESS)]
    pub wireless_brightness: Option<Percent>,
    /// Use the same brightness wired and wireless
    #[arg(long, help_heading = BRIGHTNESS)]
    pub same_brightness: bool,
}

impl LEDArgs {
    pub const fn wireless_change(&self, current: Option<Percent>) -> Option<Percent> {
        if self.same_brightness {
            None
        } else if self.wireless_brightness.is_some() {
            self.wireless_brightness
        } else {
            current
        }
    }
}

fn examples() -> String {
    format!(
        "{HEADER}Examples:{HEADER:#}
  # three DPI stages, starting on the second
  {LITERAL}gloriousctl dpi --stages 400,800,1600 --active 2{LITERAL:#}

  # LEDs on with the cable, dark on battery
  {LITERAL}gloriousctl led --brightness 60 --wireless-brightness 0{LITERAL:#}

  # edit profile 2 without switching to it
  {LITERAL}gloriousctl -p 2 perf --polling 500{LITERAL:#}

  # print a Model O 2's packets without one plugged in
  {LITERAL}gloriousctl --dry-run -m o2 apply{LITERAL:#}"
    )
}
