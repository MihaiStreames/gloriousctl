use std::time::Duration;
use std::time::Instant;

use anyhow::Context;
use anyhow::Result;
use serde::Deserialize;
use serde::Serialize;

use super::Model;
use super::Out;
use super::unsupported;
use crate::cli::Command;
use crate::hid;
use crate::hid::Ids;
use crate::hid::Transport;
use crate::hid::Usage;
use crate::types::Debounce;
use crate::types::DpiStages;
use crate::types::Effect;
use crate::types::LedColors;
use crate::types::LiftOff;
use crate::types::Percent;
use crate::types::PollingRate;
use crate::types::ProfileSlot;
use crate::types::SleepTimer;

pub const IDS: Ids = Ids {
    vid: 0x093A,
    usb: 0x822A,
    dongle: 0x822D,
    write: Usage {
        page: 0xFF00,
        id: 0x0001,
    },
    read: Usage {
        page: 0xFF00,
        id: 0xFF00,
    },
    vendor_interface: 1,
};

const MODEL: Model = Model::ModelO2Wireless;
const REPORT_ID: u8 = 0x03;
const INPUT_REPORT_ID: u8 = 0x06;
const PACKET_LEN: usize = 64;

pub type Packet = [u8; PACKET_LEN];
pub type Stages = DpiStages<26_000>;

const CMD_PROFILE: u8 = 0x01;
const CMD_LIGHTING: u8 = 0x02;
const CMD_PERFORMANCE: u8 = 0x04;
const CMD_SLEEP: u8 = 0x06;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub active_profile: ProfileSlot,
    pub profiles: [Profile; 3],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub performance: Performance,
    pub lighting: Lighting,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Defaults {
    profile: Profile,
}

impl Default for Settings {
    fn default() -> Self {
        let text = include_str!("../../defaults/model_o2_wireless.toml");
        let d: Defaults = toml::from_str(text).expect("defaults/model_o2_wireless.toml is checked by cargo test");

        Self {
            active_profile: ProfileSlot::default(),
            profiles: std::array::from_fn(|_| d.profile.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Performance {
    #[serde(flatten)]
    pub dpi: Stages,
    pub polling_rate: PollingRate,
    pub lift_off_mm: LiftOff,
    pub debounce_ms: Debounce,
    pub motion_sync: bool,
    pub sleep_minutes: SleepTimer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lighting {
    pub effect: Effect,
    pub colors: LedColors,
    pub speed: Percent,
    pub brightness: Percent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wireless_brightness: Option<Percent>,
}

const fn target(t: Transport) -> u8 {
    match t {
        Transport::Usb => 0xFA,
        Transport::Dongle => 0xFB,
    }
}

const fn polling_code(rate: PollingRate) -> u8 {
    match rate {
        PollingRate::Hz125 => 1,
        PollingRate::Hz250 => 2,
        PollingRate::Hz500 => 3,
        PollingRate::Hz1000 => 4,
    }
}

// glorious core's 0-100 sliders become the mouse's 1-20 scale
const fn scale_speed(v: Percent) -> u8 {
    match v.get() {
        0..=4 => 1,
        v => v / 5,
    }
}

const fn scale_brightness(v: Percent) -> u8 {
    match v.get() {
        0 => 0,
        1..=4 => 1,
        v => v / 5,
    }
}

pub fn profile_packet(t: Transport, slot: ProfileSlot) -> Packet {
    let mut p = [0u8; PACKET_LEN];
    p[..4].copy_from_slice(&[REPORT_ID, CMD_PROFILE, target(t), slot.get()]);
    p
}

pub fn lighting_packets(t: Transport, slot: ProfileSlot, l: &Lighting) -> Vec<Packet> {
    let colors = l.colors.as_slice();
    let rate = scale_speed(l.speed);
    let wired = scale_brightness(l.brightness);

    let mut data = [0u8; 32];

    data[0] = rate;
    data[1] = wired;
    data[2] = colors.len() as u8;
    data[3] = rate;
    data[4] = l.wireless_brightness.map_or(wired, scale_brightness);

    let color_offset = match t {
        Transport::Usb => 11,
        Transport::Dongle => 5,
    };

    for (i, c) in colors.iter().enumerate() {
        data[color_offset + i * 3..][..3].copy_from_slice(&c.bytes());
    }

    let header = [REPORT_ID, CMD_LIGHTING, target(t)];
    let (profile, effect) = (slot.get(), l.effect.code());

    match t {
        Transport::Usb => {
            let mut p = [0u8; PACKET_LEN];

            p[..3].copy_from_slice(&header);
            p[3..5].copy_from_slice(&[profile, effect]);
            p[5..34].copy_from_slice(&data[..29]);

            vec![p]
        }
        Transport::Dongle => [0..8, 8..17, 17..26]
            .into_iter()
            .enumerate()
            .map(|(chunk, range)| {
                let mut p = [0u8; PACKET_LEN];

                p[..3].copy_from_slice(&header);
                p[3..6].copy_from_slice(&[chunk as u8, profile, effect]);
                p[6..6 + range.len()].copy_from_slice(&data[range]);

                p
            })
            .collect(),
    }
}

pub fn performance_packets(t: Transport, slot: ProfileSlot, perf: &Performance) -> Vec<Packet> {
    let stages = perf.dpi.stages();

    let mut data = [0u8; 64];

    data[0] = perf.dpi.active_index() as u8;
    data[1] = stages.len() as u8;
    data[2] = u8::from(perf.lift_off_mm);
    data[3] = perf.debounce_ms.get();
    data[4] = polling_code(perf.polling_rate);
    data[5] = u8::from(perf.motion_sync);

    let (start, stride) = match t {
        Transport::Usb => (12, 8),
        Transport::Dongle => (6, 5),
    };

    for (i, s) in stages.iter().enumerate() {
        let at = start + stride * i;
        data[at..at + 2].copy_from_slice(&(s.dpi.value() / 50).to_le_bytes());
        data[at + 2..at + 5].copy_from_slice(&s.color.bytes());
    }

    let header = [REPORT_ID, CMD_PERFORMANCE, target(t)];

    match t {
        Transport::Usb => {
            let mut p = [0u8; PACKET_LEN];

            p[..3].copy_from_slice(&header);
            p[3] = slot.get();
            p[4..64].copy_from_slice(&data[..60]);

            vec![p]
        }
        // the first chunk carries 11 bytes, the rest 10
        Transport::Dongle => [0..11, 11..21, 21..31, 31..41]
            .into_iter()
            .enumerate()
            .map(|(chunk, range)| {
                let mut p = [0u8; PACKET_LEN];
                p[..3].copy_from_slice(&header);
                p[3..5].copy_from_slice(&[chunk as u8, slot.get()]);
                p[5..5 + range.len()].copy_from_slice(&data[range]);
                p
            })
            .collect(),
    }
}

pub fn sleep_packet(t: Transport, sleep: SleepTimer) -> Packet {
    let minutes = match sleep.get() {
        0 => 0xFF,
        m => m,
    };

    let mut p = [0u8; PACKET_LEN];
    p[..4].copy_from_slice(&[REPORT_ID, CMD_SLEEP, target(t), minutes]);
    p
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    ProfileChanged(u8),
    Battery { percent: u8, charging: bool },
    ShortcutButton(u8),
    Unknown(Vec<u8>),
}

pub fn parse_event(report: &[u8]) -> Option<Event> {
    let [INPUT_REPORT_ID, kind, a, rest @ ..] = report else {
        return None;
    };

    let b = rest.first().copied().unwrap_or(0);

    Some(match (*kind, *a) {
        (0xF6, slot) => Event::ProfileChanged(slot),
        (0xFB, percent @ 0..=100) => Event::Battery {
            percent,
            charging: b != 0,
        },
        (0xF9, 0x80..) => Event::ShortcutButton(b),
        _ => Event::Unknown(report.to_vec()),
    })
}

fn send_lighting(out: &Out, slot: ProfileSlot, l: &Lighting) -> Result<()> {
    let delay = match out.transport() {
        Transport::Usb => 100,
        Transport::Dongle => 50,
    };
    out.send("lighting", &lighting_packets(out.transport(), slot, l), delay)
}

fn send_performance(out: &Out, slot: ProfileSlot, perf: &Performance) -> Result<()> {
    let t = out.transport();
    out.send("performance", &performance_packets(t, slot, perf), 150)?;
    out.send("sleep", &[sleep_packet(t, perf.sleep_minutes)], 150)
}

fn send_profile(out: &Out, slot: ProfileSlot) -> Result<()> {
    out.send("profile", &[profile_packet(out.transport(), slot)], 550)
}

pub fn run(cmd: &Command, s: &mut Settings, out: &Out, profile: Option<ProfileSlot>) -> Result<()> {
    let slot = profile.unwrap_or(s.active_profile);
    let p = &mut s.profiles[slot.index()];

    match cmd {
        Command::Apply => {
            let slots: Vec<ProfileSlot> = profile.map_or_else(|| ProfileSlot::all().collect(), |p| vec![p]);

            for slot in slots {
                let p = &s.profiles[slot.index()];
                send_performance(out, slot, &p.performance)?;
                send_lighting(out, slot, &p.lighting)?;
            }

            send_profile(out, s.active_profile)?;
        }
        Command::Switch { slot } => {
            send_profile(out, *slot)?;
            s.active_profile = *slot;
        }
        Command::Dpi(a) => {
            let perf = &mut p.performance;
            perf.dpi = perf
                .dpi
                .edited(a.stages.as_deref(), a.colors.as_deref(), a.active)
                .map_err(anyhow::Error::msg)?;

            send_performance(out, slot, perf)?;
        }
        Command::Perf(a) => {
            let perf = &mut p.performance;

            perf.polling_rate = a.polling.unwrap_or(perf.polling_rate);
            perf.debounce_ms = a.debounce.unwrap_or(perf.debounce_ms);
            perf.lift_off_mm = a.lod.unwrap_or(perf.lift_off_mm);
            perf.motion_sync = a.motion_sync.map_or(perf.motion_sync, bool::from);
            perf.sleep_minutes = a.sleep.unwrap_or(perf.sleep_minutes);

            send_performance(out, slot, perf)?;
        }
        Command::Led(a) => {
            let l = &mut p.lighting;
            if let Some(colors) = &a.colors {
                l.colors = LedColors::try_from(colors.clone()).map_err(anyhow::Error::msg)?;
            }

            l.effect = a.effect.unwrap_or(l.effect);
            l.speed = a.speed.unwrap_or(l.speed);
            l.brightness = a.brightness.unwrap_or(l.brightness);
            l.wireless_brightness = a.wireless_change(l.wireless_brightness);

            send_lighting(out, slot, l)?;
        }
        Command::Status => {
            return Err(unsupported(
                MODEL,
                "battery query: it reports its battery on its own, see `gloriousctl watch`",
            ));
        }
        Command::Watch { seconds } => watch(out, *seconds)?,
        Command::List | Command::Show => unreachable!("handled before a mouse is opened"),
    }

    Ok(())
}

fn watch(out: &Out, seconds: Option<u64>) -> Result<()> {
    let link = out.link().context("watch needs the mouse, not --dry-run")?;
    let reader = link.reader()?;
    println!("Listening on {} (Ctrl+C to stop)...", link.transport);

    let deadline = seconds.map(|s| Instant::now() + Duration::from_secs(s));
    let mut buf = [0u8; 65];

    while deadline.is_none_or(|d| Instant::now() < d) {
        let n = reader.read_timeout(&mut buf, 500)?;
        if n == 0 {
            continue;
        }

        match parse_event(&buf[..n]) {
            Some(Event::Battery { percent, charging }) => {
                println!("battery {percent}%{}", if charging { " (charging)" } else { "" });
            }
            Some(Event::ProfileChanged(p)) => println!("profile changed (raw slot byte {p})"),
            Some(Event::ShortcutButton(b)) => println!("shortcut button {b} pressed"),
            Some(Event::Unknown(r)) => println!("other report: {}", hid::hex(&r)),
            None => println!("unrecognized: {}", hid::hex(&buf[..n])),
        }
    }

    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_o2_wireless.rs"]
mod tests;
