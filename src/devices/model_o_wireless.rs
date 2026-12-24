use std::thread::sleep;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use serde::Deserialize;
use serde::Serialize;

use super::Out;
use super::mouse::Mouse;
use super::mouse::Part;
use super::mouse::ProfileMut;
use crate::hid;
use crate::hid::IDs;
use crate::hid::Transport;
use crate::hid::Usage;
use crate::types::Battery;
use crate::types::DPIStages;
use crate::types::Debounce;
use crate::types::Effect;
use crate::types::LEDColors;
use crate::types::Percent;
use crate::types::PollingRate;
use crate::types::ProfileSlot;
use crate::types::RGB;

const REPORT_ID: u8 = 0x00;
const PACKET_LEN: usize = 65;

const TO_MOUSE: u8 = 0x02;
const TO_DONGLE: u8 = 0x00;

const PERFORMANCE_DELAYS: [u64; 7] = [30, 30, 30, 120, 30, 50, 50];

pub type Packet = [u8; PACKET_LEN];
pub type Stages = DPIStages<19_000>;

pub const fn ids(usb: u16, dongle: u16) -> IDs {
    IDs {
        vid: 0x258A,
        usb,
        dongle,
        write: Usage {
            page: 0xFFFF,
            id: 0x0000,
        },
        read: Usage {
            page: 0x000C,
            id: 0x0001,
        },
        vendor_interface: 2,
    }
}

// polling rate and brightness are for the whole mouse
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub active_profile: ProfileSlot,
    pub polling_rate: PollingRate,
    pub brightness: Percent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wireless_brightness: Option<Percent>,
    pub profiles: [Profile; 3],
}

impl Default for Settings {
    fn default() -> Self {
        let text = include_str!("../../defaults/model_o_wireless.toml");
        let defaults: Defaults = toml::from_str(text).expect("defaults/model_o_wireless.toml is checked by cargo test");

        Self {
            active_profile: ProfileSlot::default(),
            polling_rate: defaults.polling_rate,
            brightness: defaults.brightness,
            wireless_brightness: defaults.wireless_brightness,
            profiles: std::array::from_fn(|_| defaults.profile.clone()),
        }
    }
}

impl Mouse for Settings {
    fn active_profile(&self) -> ProfileSlot {
        self.active_profile
    }

    fn set_active_profile(&mut self, slot: ProfileSlot) {
        self.active_profile = slot;
    }

    // core's lift-off choice does nothing here
    // the mouse has no motion sync or sleep timer to set
    fn profile_mut(&mut self, slot: ProfileSlot) -> ProfileMut<'_> {
        let Profile { performance, lighting } = &mut self.profiles[slot.index()];

        ProfileMut {
            dpi: &mut performance.dpi,
            polling_rate: &mut self.polling_rate,
            debounce: &mut performance.debounce_ms,
            lift_off: None,
            motion_sync: None,
            sleep_timer: None,
            effect: &mut lighting.effect,
            colors: &mut lighting.colors,
            speed: &mut lighting.speed,
            brightness: &mut self.brightness,
            wireless_brightness: &mut self.wireless_brightness,
        }
    }

    fn send(&self, out: &Out, slot: ProfileSlot, parts: &[Part]) -> Result<()> {
        let profile = &self.profiles[slot.index()];

        if parts.contains(&Part::Performance) {
            send_performance(out, slot, &profile.performance, self.polling_rate)?;
        }

        if parts.contains(&Part::Lighting) {
            send(out, "lighting", &effect_packet(slot, &profile.lighting), 30)?;
        }

        if parts.contains(&Part::Brightness) {
            send_brightness(out, self)?;
        }

        Ok(())
    }

    // core resends the lighting after a switch
    fn switch(&self, out: &Out, slot: ProfileSlot) -> Result<()> {
        send(out, "profile", &profile_packet(slot), 50)?;
        send(
            out,
            "lighting",
            &effect_packet(slot, &self.profiles[slot.index()].lighting),
            30,
        )
    }

    // the brightness is for the whole mouse
    // so it goes once rather than with each profile
    fn apply(&self, out: &Out, slots: &[ProfileSlot]) -> Result<()> {
        for &slot in slots {
            self.send(out, slot, &[Part::Performance, Part::Lighting])?;
        }

        send_brightness(out, self)?;
        self.switch(out, self.active_profile)
    }

    fn firmware(&self, out: &Out) -> Result<Option<String>> {
        let Some(reply) = query(out, "firmware", &firmware_query(out.transport), 60)? else {
            return Ok(None);
        };

        parse_firmware(&reply)
            .map(Some)
            .with_context(|| format!("unexpected firmware reply {}", hid::hex(&reply)))
    }

    fn status(&self, out: &Out) -> Result<()> {
        if let Some(reply) = query(out, "battery", &battery_query(), 60)? {
            match parse_battery(&reply) {
                Some(battery) => println!("{battery}"),
                None => println!("battery: unexpected reply {}", hid::hex(&reply)),
            }
        }

        if let Some(version) = self.firmware(out)? {
            println!("{} firmware {version}", out.transport.endpoint());
        }

        Ok(())
    }

    fn watch(&self, out: &Out, _seconds: Option<u64>) -> Result<()> {
        Err(out.unsupported("messages of its own to watch; ask it with `gloriousctl status`"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    // flattened to keep the old file layout
    #[serde(flatten)]
    pub performance: Performance,
    pub lighting: Lighting,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Performance {
    #[serde(flatten)]
    pub dpi: Stages,
    pub debounce_ms: Debounce,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lighting {
    pub effect: Effect,
    pub colors: LEDColors,
    pub speed: Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Busy,
    Failed,
    MouseUnreachable,
    Other(u8),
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

pub fn profile_packet(slot: ProfileSlot) -> Packet {
    packet(TO_MOUSE, 1, 0, 0x05, &[slot.get()])
}

pub fn effect_packet(slot: ProfileSlot, lighting: &Lighting) -> Packet {
    let colors = lighting.colors.as_slice();

    // seamless breathing always cycles from red, whatever colors are set
    let sent: &[RGB] = if lighting.effect == Effect::SeamlessBreathing {
        &[RGB::RED]
    } else {
        colors
    };

    let mut data = vec![
        slot.get(),
        0xFF,
        lighting.effect.code(),
        0,
        speed_code(lighting.effect, lighting.speed),
    ];
    data.extend(sent.iter().flat_map(|color| color.bytes()));

    packet(TO_MOUSE, colors.len() as u8 * 3 + 5, 2, 0x00, &data)
}

pub fn brightness_packets(wired: Percent, wireless: Option<Percent>) -> [Packet; 2] {
    let wireless = wireless.unwrap_or(wired);
    [
        packet(TO_MOUSE, 2, 2, 0x02, &[1, brightness_code(wired)]),
        packet(TO_MOUSE, 2, 2, 0x02, &[0, brightness_code(wireless)]),
    ]
}

// same commands and order as core
pub fn performance_packets(slot: ProfileSlot, performance: &Performance, polling_rate: PollingRate) -> [Packet; 7] {
    let stages = performance.dpi.stages();
    let count = stages.len() as u8;

    let mut dpi = vec![slot.get(), count];

    for stage in stages {
        // x and y, big endian
        let [hi, lo] = stage.dpi.value().to_be_bytes();
        dpi.extend([hi, lo, hi, lo]);
    }

    let mut colors = vec![slot.get()];
    colors.extend(stages.iter().flat_map(|stage| stage.color.bytes()));

    [
        packet(TO_MOUSE, count * 4 + 2, 1, 0x01, &dpi),
        packet(TO_MOUSE, 19, 2, 0x01, &colors),

        // lift-off, core sends 1 for both choices
        packet(TO_MOUSE, 1, 1, 0x08, &[1]),
        packet(TO_MOUSE, 2, 1, 0x02, &[slot.get(), performance.dpi.active_stage()]),
        packet(TO_MOUSE, 1, 1, 0x00, &[polling_code(polling_rate)]),
        packet(TO_MOUSE, 2, 0, 0x08, &[slot.get(), performance.debounce_ms.get()]),

        // motion sync, 0xff means not supported
        packet(TO_MOUSE, 2, 1, 0x09, &[0xFF, 0]),
    ]
}

pub fn battery_query() -> Packet {
    packet(TO_MOUSE, 2, 0, 0x83, &[])
}

pub fn firmware_query(transport: Transport) -> Packet {
    let target = match transport {
        Transport::USB => TO_MOUSE,
        Transport::Dongle => TO_DONGLE,
    };
    packet(target, 3, 0, 0x81, &[])
}

// report id, status, then the command echoed back
pub const fn status(reply: &Packet) -> Status {
    match reply[1] {
        0xA1 => Status::Ok,
        0xA0 => Status::Busy,
        0xA2 => Status::Failed,
        0xA4 => Status::MouseUnreachable,
        other => Status::Other(other),
    }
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

// settings come back whole, queries only with their name
fn answers(reply: &Packet, packet: &Packet) -> bool {
    let is_query = packet[6] & 0x80 != 0;
    let data = if is_query { 0 } else { usize::from(packet[4]) };
    reply[5..7 + data] == packet[5..7 + data]
}

fn packet(target: u8, len: u8, class: u8, cmd: u8, data: &[u8]) -> Packet {
    let mut packet = [0u8; PACKET_LEN];
    packet[3..7].copy_from_slice(&[target, len, class, cmd]);
    packet[7..7 + data.len()].copy_from_slice(data);
    packet
}

const fn polling_code(rate: PollingRate) -> u8 {
    match rate {
        PollingRate::Hz125 => 8,
        PollingRate::Hz250 => 4,
        PollingRate::Hz500 => 2,
        PollingRate::Hz1000 => 1,
    }
}

// higher is slower, rave and wave have a finer scale
const fn speed_code(effect: Effect, speed: Percent) -> u8 {
    let inverse = 105 - speed.get();
    match effect {
        Effect::Rave | Effect::Wave => inverse * 2,
        _ => inverse / 5,
    }
}

const fn brightness_code(brightness: Percent) -> u8 {
    (brightness.get() as u16 * 255 / 100) as u8
}

// sends a command and waits for the mouse to take it
fn query(out: &Out, label: &str, packet: &Packet, delay_ms: u64) -> Result<Option<Packet>> {
    let Some(link) = out.link() else {
        out.send(label, &[packet], 0)?;
        return Ok(None);
    };

    link.send(packet, delay_ms)?;

    let mut reply = link.read_reply(REPORT_ID)?;

    for _ in 0..10 {
        match status(&reply) {
            Status::Busy | Status::MouseUnreachable => sleep(Duration::from_millis(40)),
            Status::Ok | Status::Other(_) if answers(&reply, packet) => return Ok(Some(reply)),
            // refused, or dropped and this is still an older reply
            _ => link.send(packet, delay_ms)?,
        }

        reply = link.read_reply(REPORT_ID)?;
    }

    match status(&reply) {
        Status::MouseUnreachable => bail!("the dongle cannot reach the mouse: is it switched on and in range?"),
        Status::Ok => bail!("the mouse did not answer the {label} command"),
        last => bail!("the mouse did not accept the {label} command ({last:?})"),
    }
}

fn send(out: &Out, label: &str, packet: &Packet, delay_ms: u64) -> Result<()> {
    query(out, label, packet, delay_ms).map(drop)
}

fn send_performance(out: &Out, slot: ProfileSlot, performance: &Performance, polling_rate: PollingRate) -> Result<()> {
    for (packet, delay) in performance_packets(slot, performance, polling_rate)
        .iter()
        .zip(PERFORMANCE_DELAYS)
    {
        send(out, "performance", packet, delay)?;
    }

    Ok(())
}

fn send_brightness(out: &Out, settings: &Settings) -> Result<()> {
    for packet in &brightness_packets(settings.brightness, settings.wireless_brightness) {
        send(out, "brightness", packet, 30)?;
    }

    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_o_wireless.rs"]
mod tests;
