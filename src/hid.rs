use std::fmt;
use std::thread::sleep;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use hidapi::DeviceInfo;
use hidapi::HidApi;
use hidapi::HidDevice;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Transport {
    USB,
    Dongle,
}

impl Transport {
    // the dongle has its own firmware
    pub const fn endpoint(self) -> &'static str {
        match self {
            Self::USB => "mouse",
            Self::Dongle => "dongle",
        }
    }
}

impl fmt::Display for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(match self {
            Self::USB => "usb",
            Self::Dongle => "dongle",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub page: u16,
    pub id: u16,
}

// one product id per transport and the collections to talk to
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IDs {
    pub vid: u16,
    pub usb: u16,
    pub dongle: u16,
    pub write: Usage,
    pub read: Usage,
    // for hidapi backends that don't report usages
    pub vendor_interface: i32,
}

impl IDs {
    pub const fn pid(&self, transport: Transport) -> u16 {
        match transport {
            Transport::USB => self.usb,
            Transport::Dongle => self.dongle,
        }
    }

    pub fn transport_of(&self, device: &DeviceInfo) -> Option<Transport> {
        if device.vendor_id() != self.vid {
            return None;
        }

        [Transport::USB, Transport::Dongle]
            .into_iter()
            .find(|transport| self.pid(*transport) == device.product_id())
    }

    fn collection<'a>(&self, api: &'a HidApi, transport: Transport, usage: Usage) -> Option<&'a DeviceInfo> {
        let candidates: Vec<&DeviceInfo> = api
            .device_list()
            .filter(|device| self.transport_of(device) == Some(transport))
            .collect();
        candidates
            .iter()
            .find(|device| device.usage_page() == usage.page && device.usage() == usage.id)
            .or_else(|| {
                candidates
                    .iter()
                    .find(|device| device.usage_page() == 0 && device.interface_number() == self.vendor_interface)
            })
            .copied()
    }

    pub fn present(&self, api: &HidApi, transport: Transport) -> bool {
        self.collection(api, transport, self.write).is_some()
    }
}

// a trait so the tests can use a fake mouse
pub trait Link {
    // the usb descriptor's bcdDevice
    fn revision(&self) -> u16;
    fn send(&self, packet: &[u8], delay_ms: u64) -> Result<()>;

    // the status or answer a command leaves behind
    fn read_reply(&self, report_id: u8) -> Result<[u8; 65]>;
    fn reader(&self) -> Result<&HidDevice>;
}

pub struct HIDLink {
    revision: u16,
    write: HidDevice,
    reader: Option<HidDevice>,
}

impl HIDLink {
    pub fn open(api: &HidApi, ids: &IDs, transport: Transport) -> Result<Self> {
        let info = ids
            .collection(api, transport, ids.write)
            .with_context(|| format!("nothing found over {transport}"))?;

        let write = info.open_device(api).with_context(|| {
            let hint = if cfg!(target_os = "linux") {
                " (is the udev rule installed? see the readme)"
            } else {
                ""
            };
            format!("found the mouse over {transport} but could not open it{hint}")
        })?;

        let reader = ids
            .collection(api, transport, ids.read)
            .and_then(|device| device.open_device(api).ok());

        Ok(Self {
            revision: info.release_number(),
            write,
            reader,
        })
    }
}

impl Link for HIDLink {
    fn revision(&self) -> u16 {
        self.revision
    }

    fn send(&self, packet: &[u8], delay_ms: u64) -> Result<()> {
        self.write
            .send_feature_report(packet)
            .map_err(|e| anyhow!("sending {}: {e}", hex(packet)))?;

        sleep(Duration::from_millis(delay_ms));
        Ok(())
    }

    fn read_reply(&self, report_id: u8) -> Result<[u8; 65]> {
        let mut buf = [0u8; 65];
        buf[0] = report_id;

        self.write
            .get_feature_report(&mut buf)
            .map_err(|e| anyhow!("reading the reply: {e}"))?;

        Ok(buf)
    }

    fn reader(&self) -> Result<&HidDevice> {
        self.reader
            .as_ref()
            .context("could not open the collection the mouse reports on")
    }
}

pub fn hex(bytes: &[u8]) -> String {
    let end = bytes.iter().rposition(|byte| *byte != 0).map_or(1, |i| i + 1);
    let mut parts: Vec<String> = bytes[..end].iter().map(|byte| format!("{byte:02x}")).collect();

    if end < bytes.len() {
        parts.push(format!("(+{} zero bytes)", bytes.len() - end));
    }

    parts.join(" ")
}

#[cfg(test)]
#[path = "../tests/hid.rs"]
mod tests;
