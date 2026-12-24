use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::fmt::Write;
use std::rc::Rc;

use anyhow::Result;
use anyhow::bail;
use clap::Parser;
use hidapi::HidDevice;

use crate::cli::CLI;
use crate::cli::Command;
use crate::cli::MouseCommand;
use crate::hid::Link;
use crate::types::DPIStages;
use crate::types::LEDColors;
use crate::types::Percent;
use crate::types::ProfileSlot;
use crate::types::dpi::DPI;
use crate::types::dpi::DPIStage;

// packets built by core's own js, see tools/golden_*.ts
pub fn golden(json: &str) -> BTreeMap<String, Vec<String>> {
    serde_json::from_str(json).expect("fixture parses")
}

pub fn hexes<P: AsRef<[u8]>>(packets: &[P]) -> Vec<String> {
    packets
        .iter()
        .map(|packet| {
            packet.as_ref().iter().fold(String::new(), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");
                text
            })
        })
        .collect()
}

pub fn slot(number: u8) -> ProfileSlot {
    ProfileSlot::try_from(number).unwrap()
}

pub fn percent(number: u8) -> Percent {
    Percent::try_from(number).unwrap()
}

pub fn colors(list: &[&str]) -> LEDColors {
    let colors: Vec<_> = list.iter().map(|color| color.parse().unwrap()).collect();
    LEDColors::try_from(colors).unwrap()
}

pub fn stages<const MAX: u32>(list: &[(u32, &str)], active: u8) -> DPIStages<MAX> {
    let stages = list
        .iter()
        .map(|(dpi, color)| DPIStage {
            dpi: DPI::try_from(*dpi).unwrap(),
            color: color.parse().unwrap(),
        })
        .collect();

    DPIStages::new(stages, active).unwrap()
}

// e.g. "dpi --active 2"
pub fn command(text: &str) -> MouseCommand {
    let words = std::iter::once("gloriousctl").chain(text.split(' '));
    match CLI::try_parse_from(words).map(|cli| cli.command) {
        Ok(Command::Mouse(cmd)) => cmd,
        Ok(_) => panic!("{text} is not for a mouse"),
        Err(e) => panic!("{e}"),
    }
}

type Reply = [u8; 65];

#[derive(Default)]
struct Log {
    sent: Vec<(Vec<u8>, u64)>,
    replies: VecDeque<Reply>,
}

// gives the scripted replies first, then accepts everything
#[derive(Clone, Default)]
pub struct FakeMouse(Rc<RefCell<Log>>);

impl FakeMouse {
    pub fn replying(replies: &[Reply]) -> Self {
        let mouse = Self::default();
        mouse.0.borrow_mut().replies.extend(replies);
        mouse
    }

    // packets and the wait after each
    pub fn sent(&self) -> Vec<(Vec<u8>, u64)> {
        self.0.borrow().sent.clone()
    }
}

impl Link for FakeMouse {
    fn revision(&self) -> u16 {
        0x0265
    }

    fn send(&self, packet: &[u8], delay_ms: u64) -> Result<()> {
        self.0.borrow_mut().sent.push((packet.to_vec(), delay_ms));
        Ok(())
    }

    fn read_reply(&self, report_id: u8) -> Result<Reply> {
        let mut log = self.0.borrow_mut();
        let (last, _) = log.sent.last().expect("a reply needs a command first");
        assert_eq!(report_id, last[0]);

        let mut accepted = [0u8; 65];
        accepted.copy_from_slice(last);
        accepted[1] = 0xA1;
        Ok(log.replies.pop_front().unwrap_or(accepted))
    }

    fn reader(&self) -> Result<&HidDevice> {
        bail!("a fake mouse sends nothing on its own")
    }
}
