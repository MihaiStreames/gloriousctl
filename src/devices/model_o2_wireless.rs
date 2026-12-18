use std::time::Duration;
use std::time::Instant;

use anyhow::Context;
use anyhow::Result;
use serde::Deserialize;
use serde::Serialize;

use super::Out;
use super::mouse::Mouse;
use super::mouse::Part;
use super::mouse::ProfileMut;
use super::mouse::unsupported;
use crate::hid;
use crate::hid::IDs;
use crate::hid::Transport;
use crate::hid::Usage;
use crate::types::Battery;
use crate::types::DPIStages;
use crate::types::Debounce;
use crate::types::Effect;
use crate::types::LEDColors;
use crate::types::LiftOff;
use crate::types::Percent;
use crate::types::PollingRate;
use crate::types::ProfileSlot;
use crate::types::SleepTimer;

pub const IDS: IDs = IDs {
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

const REPORT_ID: u8 = 0x03;
const INPUT_REPORT_ID: u8 = 0x06;
const PACKET_LEN: usize = 64;

const CMD_PROFILE: u8 = 0x01;
const CMD_LIGHTING: u8 = 0x02;
const CMD_PERFORMANCE: u8 = 0x04;
const CMD_SLEEP: u8 = 0x06;

pub type Packet = [u8; PACKET_LEN];
pub type Stages = DPIStages<26_000>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub active_profile: ProfileSlot,
    pub profiles: [Profile; 3],
}

impl Default for Settings {
    fn default() -> Self {
        let text = include_str!("../../defaults/model_o2_wireless.toml");
        let defaults: Defaults =
            toml::from_str(text).expect("defaults/model_o2_wireless.toml is checked by cargo test");

        Self {
            active_profile: ProfileSlot::default(),
            profiles: std::array::from_fn(|_| defaults.profile.clone()),
        }
    }
}

impl Mouse for Settings {
    const NAME: &'static str = "Model O 2 Wireless";
    const IDS: IDs = IDS;

    fn active_profile(&self) -> ProfileSlot {
        self.active_profile
    }

    fn set_active_profile(&mut self, slot: ProfileSlot) {
        self.active_profile = slot;
    }

    // everything is kept per profile
    fn profile_mut(&mut self, slot: ProfileSlot) -> ProfileMut<'_> {
        let Profile { performance, lighting } = &mut self.profiles[slot.index()];

        ProfileMut {
            dpi: &mut performance.dpi,
            polling_rate: &mut performance.polling_rate,
            debounce: &mut performance.debounce_ms,
            lift_off: Some(&mut performance.lift_off_mm),
            motion_sync: Some(&mut performance.motion_sync),
            sleep_timer: Some(&mut performance.sleep_minutes),
            effect: &mut lighting.effect,
            colors: &mut lighting.colors,
            speed: &mut lighting.speed,
            brightness: &mut lighting.brightness,
            wireless_brightness: &mut lighting.wireless_brightness,
        }
    }

    fn send(&self, out: &Out, slot: ProfileSlot, parts: &[Part]) -> Result<()> {
        let profile = &self.profiles[slot.index()];

        if parts.contains(&Part::Performance) {
            send_performance(out, slot, &profile.performance)?;
        }

        // one lighting packet carries both
        if parts.contains(&Part::Lighting) || parts.contains(&Part::Brightness) {
            send_lighting(out, slot, &profile.lighting)?;
        }

        Ok(())
    }

    fn switch(&self, out: &Out, slot: ProfileSlot) -> Result<()> {
        out.send("profile", &[profile_packet(out.transport(), slot)], 550)
    }

    fn status(&self, _out: &Out) -> Result<()> {
        Err(unsupported::<Self>(
            "battery query: it reports its battery on its own, see `gloriousctl watch`",
        ))
    }

    fn watch(&self, out: &Out, seconds: Option<u64>) -> Result<()> {
        watch(out, seconds)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub performance: Performance,
    pub lighting: Lighting,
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

// the brightness is kept per profile and sent with the rest of the lighting
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lighting {
    pub effect: Effect,
    pub colors: LEDColors,
    pub speed: Percent,
    pub brightness: Percent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wireless_brightness: Option<Percent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    ProfileChanged(u8),
    Battery(Battery),
    ShortcutButton(u8),
    Unknown(Vec<u8>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Defaults {
    profile: Profile,
}

pub fn profile_packet(transport: Transport, slot: ProfileSlot) -> Packet {
    let mut packet = [0u8; PACKET_LEN];
    packet[..4].copy_from_slice(&[REPORT_ID, CMD_PROFILE, target(transport), slot.get()]);
    packet
}

pub fn lighting_packets(transport: Transport, slot: ProfileSlot, lighting: &Lighting) -> Vec<Packet> {
    let colors = lighting.colors.as_slice();
    let rate = scale_speed(lighting.speed);
    let wired = scale_brightness(lighting.brightness);

    let mut data = [0u8; 32];

    data[0] = rate;
    data[1] = wired;
    data[2] = colors.len() as u8;
    data[3] = rate;
    data[4] = lighting.wireless_brightness.map_or(wired, scale_brightness);

    let color_offset = match transport {
        Transport::USB => 11,
        Transport::Dongle => 5,
    };

    for (i, color) in colors.iter().enumerate() {
        data[color_offset + i * 3..][..3].copy_from_slice(&color.bytes());
    }

    let header = [REPORT_ID, CMD_LIGHTING, target(transport)];
    let (profile, effect) = (slot.get(), lighting.effect.code());

    match transport {
        Transport::USB => {
            let mut packet = [0u8; PACKET_LEN];

            packet[..3].copy_from_slice(&header);
            packet[3..5].copy_from_slice(&[profile, effect]);
            packet[5..34].copy_from_slice(&data[..29]);

            vec![packet]
        }
        Transport::Dongle => [0..8, 8..17, 17..26]
            .into_iter()
            .enumerate()
            .map(|(chunk, range)| {
                let mut packet = [0u8; PACKET_LEN];

                packet[..3].copy_from_slice(&header);
                packet[3..6].copy_from_slice(&[chunk as u8, profile, effect]);
                packet[6..6 + range.len()].copy_from_slice(&data[range]);

                packet
            })
            .collect(),
    }
}

pub fn performance_packets(transport: Transport, slot: ProfileSlot, performance: &Performance) -> Vec<Packet> {
    let stages = performance.dpi.stages();

    let mut data = [0u8; 64];

    data[0] = performance.dpi.active_index() as u8;
    data[1] = stages.len() as u8;
    data[2] = u8::from(performance.lift_off_mm);
    data[3] = performance.debounce_ms.get();
    data[4] = polling_code(performance.polling_rate);
    data[5] = u8::from(performance.motion_sync);

    let (start, stride) = match transport {
        Transport::USB => (12, 8),
        Transport::Dongle => (6, 5),
    };

    for (i, stage) in stages.iter().enumerate() {
        let at = start + stride * i;
        data[at..at + 2].copy_from_slice(&(stage.dpi.value() / 50).to_le_bytes());
        data[at + 2..at + 5].copy_from_slice(&stage.color.bytes());
    }

    let header = [REPORT_ID, CMD_PERFORMANCE, target(transport)];

    match transport {
        Transport::USB => {
            let mut packet = [0u8; PACKET_LEN];

            packet[..3].copy_from_slice(&header);
            packet[3] = slot.get();
            packet[4..64].copy_from_slice(&data[..60]);

            vec![packet]
        }
        // the first chunk carries 11 bytes, the rest 10
        Transport::Dongle => [0..11, 11..21, 21..31, 31..41]
            .into_iter()
            .enumerate()
            .map(|(chunk, range)| {
                let mut packet = [0u8; PACKET_LEN];
                packet[..3].copy_from_slice(&header);
                packet[3..5].copy_from_slice(&[chunk as u8, slot.get()]);
                packet[5..5 + range.len()].copy_from_slice(&data[range]);
                packet
            })
            .collect(),
    }
}

pub fn sleep_packet(transport: Transport, sleep: SleepTimer) -> Packet {
    let minutes = match sleep.get() {
        0 => 0xFF,
        minutes => minutes,
    };

    let mut packet = [0u8; PACKET_LEN];
    packet[..4].copy_from_slice(&[REPORT_ID, CMD_SLEEP, target(transport), minutes]);
    packet
}

pub fn parse_event(report: &[u8]) -> Option<Event> {
    let [INPUT_REPORT_ID, kind, first, rest @ ..] = report else {
        return None;
    };

    let second = rest.first().copied().unwrap_or(0);

    Some(match (*kind, *first) {
        (0xF6, slot) => Event::ProfileChanged(slot),
        (0xFB, percent @ 0..=100) => Event::Battery(Battery {
            percent,
            charging: second != 0,
        }),
        (0xF9, 0x80..) => Event::ShortcutButton(second),
        _ => Event::Unknown(report.to_vec()),
    })
}

const fn target(transport: Transport) -> u8 {
    match transport {
        Transport::USB => 0xFA,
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
const fn scale_speed(speed: Percent) -> u8 {
    match speed.get() {
        0..=4 => 1,
        percent => percent / 5,
    }
}

const fn scale_brightness(brightness: Percent) -> u8 {
    match brightness.get() {
        0 => 0,
        1..=4 => 1,
        percent => percent / 5,
    }
}

fn send_lighting(out: &Out, slot: ProfileSlot, lighting: &Lighting) -> Result<()> {
    let delay = match out.transport() {
        Transport::USB => 100,
        Transport::Dongle => 50,
    };
    out.send("lighting", &lighting_packets(out.transport(), slot, lighting), delay)
}

fn send_performance(out: &Out, slot: ProfileSlot, performance: &Performance) -> Result<()> {
    let transport = out.transport();
    out.send("performance", &performance_packets(transport, slot, performance), 150)?;
    out.send("sleep", &[sleep_packet(transport, performance.sleep_minutes)], 150)
}

fn watch(out: &Out, seconds: Option<u64>) -> Result<()> {
    let link = out.link().context("watch needs the mouse, not --dry-run")?;
    let reader = link.reader()?;
    println!("Listening on {} (Ctrl+C to stop)...", link.transport);

    let deadline = seconds.map(|seconds| Instant::now() + Duration::from_secs(seconds));
    let mut buf = [0u8; 65];

    while deadline.is_none_or(|deadline| Instant::now() < deadline) {
        let len = reader.read_timeout(&mut buf, 500)?;
        if len == 0 {
            continue;
        }

        match parse_event(&buf[..len]) {
            Some(Event::Battery(battery)) => println!("{battery}"),
            Some(Event::ProfileChanged(slot)) => println!("profile changed (raw slot byte {slot})"),
            Some(Event::ShortcutButton(button)) => println!("shortcut button {button} pressed"),
            Some(Event::Unknown(report)) => println!("other report: {}", hid::hex(&report)),
            None => println!("unrecognized: {}", hid::hex(&buf[..len])),
        }
    }

    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_o2_wireless.rs"]
mod tests;
