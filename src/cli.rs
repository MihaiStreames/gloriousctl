use std::path::PathBuf;

use clap::Args;
use clap::Parser;
use clap::Subcommand;
use clap::ValueEnum;

use crate::devices::Model;
use crate::hid::Transport;
use crate::types::Debounce;
use crate::types::Effect;
use crate::types::LiftOff;
use crate::types::Percent;
use crate::types::PollingRate;
use crate::types::ProfileSlot;
use crate::types::Rgb;
use crate::types::SleepTimer;

#[derive(Parser)]
#[command(version, about = "Configure Glorious mice without Glorious CORE")]
pub struct Cli {
    #[arg(
        long,
        short,
        global = true,
        value_enum,
        help = "Mouse to talk to [default: the one plugged in]"
    )]
    pub model: Option<Model>,

    #[arg(
        long,
        global = true,
        value_enum,
        help = "Connection to use [default: cable if plugged in, else dongle]"
    )]
    pub via: Option<Transport>,

    #[arg(
        long,
        global = true,
        help = "Print the packets instead of sending them; nothing is saved"
    )]
    pub dry_run: bool,

    #[arg(
        long,
        global = true,
        help = "Settings file [default: <config dir>/gloriousctl/config.toml]"
    )]
    pub config: Option<PathBuf>,

    #[arg(
        long,
        short,
        global = true,
        help = "Onboard profile (1-3) to edit [default: the active one]"
    )]
    pub profile: Option<ProfileSlot>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(about = "List supported mice that are plugged in, and their HID collections")]
    List,
    #[command(about = "Print the saved settings and where they live")]
    Show,
    #[command(about = "Send the saved settings to the mouse (all profiles, or only --profile)")]
    Apply,
    #[command(about = "Switch the active onboard profile")]
    Switch {
        #[arg(help = "Profile number, 1-3")]
        slot: ProfileSlot,
    },
    #[command(about = "Set DPI stages and their indicator colors")]
    Dpi(DpiArgs),
    #[command(about = "Set polling rate, debounce and the other sensor settings")]
    Perf(PerfArgs),
    #[command(about = "Set the LED effect, colors, speed and brightness")]
    Led(LedArgs),
    #[command(about = "Ask the mouse for its battery level and firmware version")]
    Status,
    #[command(about = "Print the messages the mouse sends on its own")]
    Watch {
        #[arg(long, help = "Stop after this many seconds [default: run until Ctrl+C]")]
        seconds: Option<u64>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum OnOff {
    On,
    Off,
}

impl From<OnOff> for bool {
    fn from(v: OnOff) -> Self {
        matches!(v, OnOff::On)
    }
}

#[derive(Args)]
pub struct DpiArgs {
    #[arg(
        long,
        value_delimiter = ',',
        help = "Stage values, e.g. 400,800,1600 (1-6 stages, steps of 50)"
    )]
    pub stages: Option<Vec<u32>>,
    #[arg(long, value_delimiter = ',', help = "One hex color per stage, e.g. ff0000,00ff00")]
    pub colors: Option<Vec<Rgb>>,
    #[arg(long, help = "Stage in use, 1-based")]
    pub active: Option<u8>,
}

#[derive(Args)]
pub struct PerfArgs {
    #[arg(long, help = "Polling rate in Hz: 125, 250, 500 or 1000")]
    pub polling: Option<PollingRate>,
    #[arg(long, help = "Click debounce in ms, 0-16")]
    pub debounce: Option<Debounce>,
    #[arg(long, help = "Lift-off distance in mm: 1 or 2 (Model O 2 only)")]
    pub lod: Option<LiftOff>,
    #[arg(long, value_enum, help = "Motion sync (Model O 2 only)")]
    pub motion_sync: Option<OnOff>,
    #[arg(
        long,
        help = "Wireless sleep timer in minutes, 1-15, or 0 to disable (Model O 2 only)"
    )]
    pub sleep: Option<SleepTimer>,
}

#[derive(Args)]
pub struct LedArgs {
    #[arg(long, value_enum)]
    pub effect: Option<Effect>,
    #[arg(long, value_delimiter = ',', help = "Up to 6 hex colors, e.g. ff0000,0000ff")]
    pub colors: Option<Vec<Rgb>>,
    #[arg(long, help = "Effect speed, 0-100")]
    pub speed: Option<Percent>,
    #[arg(long, help = "Brightness, 0-100 (0 = off)")]
    pub brightness: Option<Percent>,
    #[arg(
        long,
        conflicts_with = "same_brightness",
        help = "Separate brightness when wireless, 0-100"
    )]
    pub wireless_brightness: Option<Percent>,
    #[arg(long, help = "Use the same brightness wired and wireless")]
    pub same_brightness: bool,
}

impl LedArgs {
    // --same-brightness clears it, --wireless-brightness sets it, neither keeps it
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
