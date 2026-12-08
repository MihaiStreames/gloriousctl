use std::thread::sleep;
use std::time::Duration;

use anyhow::Result;
use anyhow::bail;
use serde::Deserialize;
use serde::Serialize;

use super::Model;
use super::Out;
use super::unsupported;
use crate::cli::Command;
use crate::hid::Ids;
use crate::hid::Transport;
use crate::hid::Usage;
use crate::types::Debounce;
use crate::types::DpiStages;
use crate::types::Effect;
use crate::types::LedColors;
use crate::types::Percent;
use crate::types::PollingRate;
use crate::types::ProfileSlot;
use crate::types::Rgb;

pub const IDS: Ids = Ids {
    vid: 0x258A,
    usb: 0x2011,
    dongle: 0x2022,
    write: Usage {
        page: 0xFFFF,
        id: 0x0000,
    },
    read: Usage {
        page: 0x000C,
        id: 0x0001,
    },
    vendor_interface: 2,
};

const MODEL: Model = Model::ModelOWireless;
const REPORT_ID: u8 = 0x00;
const PACKET_LEN: usize = 65;

pub type Packet = [u8; PACKET_LEN];
pub type Stages = DpiStages<19_000>;

const TO_MOUSE: u8 = 0x02;
const TO_DONGLE: u8 = 0x00;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub active_profile: ProfileSlot,
    pub polling_rate: PollingRate,
    pub brightness: Percent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wireless_brightness: Option<Percent>,
    pub profiles: [Profile; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Defaults {
    polling_rate: PollingRate,
    brightness: Percent,
    #[serde(default)]
    wireless_brightness: Option<Percent>,
    profile: Profile,
}

impl Default for Settings {
    fn default() -> Self {
        let text = include_str!("../../defaults/model_o_wireless.toml");
        let d: Defaults = toml::from_str(text).expect("defaults/model_o_wireless.toml is checked by cargo test");

        Self {
            active_profile: ProfileSlot::default(),
            polling_rate: d.polling_rate,
            brightness: d.brightness,
            wireless_brightness: d.wireless_brightness,
            profiles: std::array::from_fn(|_| d.profile.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    #[serde(flatten)]
    pub dpi: Stages,
    pub debounce_ms: Debounce,
    pub lighting: Lighting,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lighting {
    pub effect: Effect,
    pub colors: LedColors,
    pub speed: Percent,
}

fn packet(target: u8, len: u8, class: u8, cmd: u8, data: &[u8]) -> Packet {
    let mut p = [0u8; PACKET_LEN];
    p[3..7].copy_from_slice(&[target, len, class, cmd]);
    p[7..7 + data.len()].copy_from_slice(data);
    p
}

const fn polling_code(rate: PollingRate) -> u8 {
    match rate {
        PollingRate::Hz125 => 8,
        PollingRate::Hz250 => 4,
        PollingRate::Hz500 => 2,
        PollingRate::Hz1000 => 1,
    }
}

// higher is slower on the mouse; rave and wave run on a finer scale
const fn speed_code(effect: Effect, speed: Percent) -> u8 {
    let inverse = 105 - speed.get();
    match effect {
        Effect::Rave | Effect::Wave => inverse * 2,
        _ => inverse / 5,
    }
}

const fn brightness_code(v: Percent) -> u8 {
    (v.get() as u16 * 255 / 100) as u8
}

pub fn profile_packet(slot: ProfileSlot) -> Packet {
    packet(TO_MOUSE, 1, 0, 0x05, &[slot.get()])
}

pub fn effect_packet(slot: ProfileSlot, l: &Lighting) -> Packet {
    let colors = l.colors.as_slice();

    // seamless breathing always cycles from red, whatever colors are set
    let sent: &[Rgb] = if l.effect == Effect::SeamlessBreathing {
        &[Rgb::RED]
    } else {
        colors
    };

    let mut data = vec![slot.get(), 0xFF, l.effect.code(), 0, speed_code(l.effect, l.speed)];
    data.extend(sent.iter().flat_map(|c| c.bytes()));

    packet(TO_MOUSE, colors.len() as u8 * 3 + 5, 2, 0x00, &data)
}

pub fn brightness_packets(wired: Percent, wireless: Option<Percent>) -> [Packet; 2] {
    let wireless = wireless.unwrap_or(wired);
    [
        packet(TO_MOUSE, 2, 2, 0x02, &[1, brightness_code(wired)]),
        packet(TO_MOUSE, 2, 2, 0x02, &[0, brightness_code(wireless)]),
    ]
}

// the same seven commands, in the same order, as glorious core
pub fn performance_packets(slot: ProfileSlot, p: &Profile, polling: PollingRate) -> [Packet; 7] {
    let stages = p.dpi.stages();
    let n = stages.len() as u8;

    let mut dpi = vec![slot.get(), n];

    for s in stages {
        // x and y, big endian
        let [hi, lo] = s.dpi.value().to_be_bytes();
        dpi.extend([hi, lo, hi, lo]);
    }

    let mut colors = vec![slot.get()];
    colors.extend(stages.iter().flat_map(|s| s.color.bytes()));

    [
        packet(TO_MOUSE, n * 4 + 2, 1, 0x01, &dpi),
        packet(TO_MOUSE, 19, 2, 0x01, &colors),

        // lift-off: glorious core sends 1 for both of its choices on this mouse
        packet(TO_MOUSE, 1, 1, 0x08, &[1]),
        packet(TO_MOUSE, 2, 1, 0x02, &[slot.get(), p.dpi.active_stage()]),
        packet(TO_MOUSE, 1, 1, 0x00, &[polling_code(polling)]),
        packet(TO_MOUSE, 2, 0, 0x08, &[slot.get(), p.debounce_ms.get()]),

        // motion sync: 0xff means not supported
        packet(TO_MOUSE, 2, 1, 0x09, &[0xFF, 0]),
    ]
}

const PERFORMANCE_DELAYS: [u64; 7] = [30, 30, 30, 120, 30, 50, 50];

pub fn battery_query() -> Packet {
    packet(TO_MOUSE, 2, 0, 0x83, &[])
}

pub fn firmware_query(t: Transport) -> Packet {
    let target = match t {
        Transport::Usb => TO_MOUSE,
        Transport::Dongle => TO_DONGLE,
    };
    packet(target, 3, 0, 0x81, &[])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Busy,
    Failed,
    MouseUnreachable,
    Other(u8),
}

// replies keep hidapi's report id byte in front, then the status, then the command echoed back
pub const fn status(reply: &Packet) -> Status {
    match reply[1] {
        0xA1 => Status::Ok,
        0xA0 => Status::Busy,
        0xA2 => Status::Failed,
        0xA4 => Status::MouseUnreachable,
        other => Status::Other(other),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

pub fn parse_battery(reply: &Packet) -> Option<Battery> {
    (status(reply) == Status::Ok && reply[6] == 0x83).then(|| Battery {
        percent: reply[8],
        charging: reply[7] != 0,
    })
}

pub fn parse_firmware(reply: &Packet) -> Option<String> {
    (status(reply) == Status::Ok && reply[6] == 0x81)
        .then(|| format!("{}.{}.{}.{}", reply[7], reply[8], reply[9], reply[10]))
}

// sends one command and waits for the mouse to report how it went; a dry run only prints it
fn query(out: &Out, label: &str, p: &Packet, delay_ms: u64) -> Result<Option<Packet>> {
    let Some(link) = out.link() else {
        out.send(label, &[p], 0)?;
        return Ok(None);
    };

    link.send(p, delay_ms)?;

    let mut reply = link.read_reply(REPORT_ID)?;

    for _ in 0..10 {
        match status(&reply) {
            Status::Busy | Status::MouseUnreachable => sleep(Duration::from_millis(40)),
            Status::Failed => link.send(p, delay_ms)?,
            Status::Ok | Status::Other(_) => return Ok(Some(reply)),
        }

        reply = link.read_reply(REPORT_ID)?;
    }

    match status(&reply) {
        Status::MouseUnreachable => bail!("the dongle cannot reach the mouse: is it switched on and in range?"),
        last => bail!("the mouse did not accept the {label} command ({last:?})"),
    }
}

fn send(out: &Out, label: &str, p: &Packet, delay_ms: u64) -> Result<()> {
    query(out, label, p, delay_ms).map(drop)
}

fn send_performance(out: &Out, slot: ProfileSlot, p: &Profile, polling: PollingRate) -> Result<()> {
    for (packet, delay) in performance_packets(slot, p, polling).iter().zip(PERFORMANCE_DELAYS) {
        send(out, "performance", packet, delay)?;
    }

    Ok(())
}

fn send_brightness(out: &Out, s: &Settings) -> Result<()> {
    for p in &brightness_packets(s.brightness, s.wireless_brightness) {
        send(out, "brightness", p, 30)?;
    }

    Ok(())
}

// glorious core sends the profile's lighting again after switching to it
fn send_switch(out: &Out, s: &Settings, slot: ProfileSlot) -> Result<()> {
    send(out, "profile", &profile_packet(slot), 50)?;
    send(
        out,
        "lighting",
        &effect_packet(slot, &s.profiles[slot.index()].lighting),
        30,
    )
}

pub fn run(cmd: &Command, s: &mut Settings, out: &Out, profile: Option<ProfileSlot>) -> Result<()> {
    let slot = profile.unwrap_or(s.active_profile);

    match cmd {
        Command::Apply => {
            let slots: Vec<ProfileSlot> = profile.map_or_else(|| ProfileSlot::all().collect(), |p| vec![p]);

            for slot in slots {
                let p = &s.profiles[slot.index()];
                send_performance(out, slot, p, s.polling_rate)?;
                send(out, "lighting", &effect_packet(slot, &p.lighting), 30)?;
            }

            send_brightness(out, s)?;
            send_switch(out, s, s.active_profile)?;
        }
        Command::Switch { slot } => {
            send_switch(out, s, *slot)?;
            s.active_profile = *slot;
        }
        Command::Dpi(a) => {
            let p = &mut s.profiles[slot.index()];
            p.dpi = p
                .dpi
                .edited(a.stages.as_deref(), a.colors.as_deref(), a.active)
                .map_err(anyhow::Error::msg)?;

            send_performance(out, slot, p, s.polling_rate)?;
        }
        Command::Perf(a) => {
            if a.lod.is_some() {
                return Err(unsupported(MODEL, "lift-off setting"));
            }
            if a.motion_sync.is_some() {
                return Err(unsupported(MODEL, "motion sync"));
            }
            if a.sleep.is_some() {
                return Err(unsupported(MODEL, "sleep timer that glorious core sets"));
            }

            s.polling_rate = a.polling.unwrap_or(s.polling_rate);
            let p = &mut s.profiles[slot.index()];

            p.debounce_ms = a.debounce.unwrap_or(p.debounce_ms);
            send_performance(out, slot, p, s.polling_rate)?;
        }
        Command::Led(a) => {
            let l = &mut s.profiles[slot.index()].lighting;
            if let Some(colors) = &a.colors {
                l.colors = LedColors::try_from(colors.clone()).map_err(anyhow::Error::msg)?;
            }

            l.effect = a.effect.unwrap_or(l.effect);
            l.speed = a.speed.unwrap_or(l.speed);
            send(out, "lighting", &effect_packet(slot, l), 30)?;

            if a.brightness.is_some() || a.wireless_brightness.is_some() || a.same_brightness {
                s.brightness = a.brightness.unwrap_or(s.brightness);
                s.wireless_brightness = a.wireless_change(s.wireless_brightness);
                send_brightness(out, s)?;
            }
        }
        Command::Status => {
            if let Some(reply) = query(out, "battery", &battery_query(), 60)? {
                match parse_battery(&reply) {
                    Some(b) => println!("battery {}%{}", b.percent, if b.charging { " (charging)" } else { "" }),
                    None => println!("battery: unexpected reply {}", crate::hid::hex(&reply)),
                }
            }

            if let Some(reply) = query(out, "firmware", &firmware_query(out.transport()), 60)? {
                let which = match out.transport() {
                    Transport::Usb => "mouse",
                    Transport::Dongle => "dongle",
                };

                match parse_firmware(&reply) {
                    Some(v) => println!("{which} firmware {v}"),
                    None => println!("firmware: unexpected reply {}", crate::hid::hex(&reply)),
                }
            }
        }
        Command::Watch { .. } => {
            return Err(unsupported(
                MODEL,
                "messages of its own to watch; ask it with `gloriousctl status`",
            ));
        }
        Command::List | Command::Show => unreachable!("handled before a mouse is opened"),
    }

    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_o_wireless.rs"]
mod tests;
