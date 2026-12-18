pub mod model_o2_wireless;
pub mod model_o_wireless;
pub mod mouse;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use hidapi::HidApi;

use self::mouse::Mouse;
use crate::cli::MouseCommand;
use crate::config::Config;
use crate::hid;
use crate::hid::IDs;
use crate::hid::Link;
use crate::hid::Transport;
use crate::types::ProfileSlot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Model {
    #[value(name = "o2-wireless", alias = "o2")]
    ModelO2Wireless,
    #[value(name = "o-wireless", alias = "o")]
    ModelOWireless,
}

impl Model {
    pub const ALL: [Self; 2] = [Self::ModelO2Wireless, Self::ModelOWireless];

    pub const fn name(self) -> &'static str {
        match self {
            Self::ModelO2Wireless => ModelO2Wireless::NAME,
            Self::ModelOWireless => ModelOWireless::NAME,
        }
    }

    pub const fn ids(self) -> IDs {
        match self {
            Self::ModelO2Wireless => ModelO2Wireless::IDS,
            Self::ModelOWireless => ModelOWireless::IDS,
        }
    }
}

pub enum Out {
    Live(Link),
    DryRun(Transport),
}

impl Out {
    pub fn open(api: &HidApi, model: Model, transport: Transport) -> Result<Self> {
        let link = Link::open(api, &model.ids(), transport).with_context(|| format!("opening the {}", model.name()))?;
        Ok(Self::Live(link))
    }

    pub const fn transport(&self) -> Transport {
        match self {
            Self::Live(link) => link.transport,
            Self::DryRun(transport) => *transport,
        }
    }

    pub const fn link(&self) -> Option<&Link> {
        match self {
            Self::Live(link) => Some(link),
            Self::DryRun(_) => None,
        }
    }

    pub fn send<P: AsRef<[u8]>>(&self, label: &str, packets: &[P], delay_ms: u64) -> Result<()> {
        for packet in packets {
            match self {
                Self::Live(link) => link
                    .send(packet.as_ref(), delay_ms)
                    .with_context(|| format!("setting {label}"))?,
                Self::DryRun(_) => println!("{label:>11}: {}", hid::hex(packet.as_ref())),
            }
        }

        Ok(())
    }
}

type ModelO2Wireless = model_o2_wireless::Settings;
type ModelOWireless = model_o_wireless::Settings;

pub fn connected(api: &HidApi) -> Vec<(Model, Transport)> {
    Model::ALL
        .into_iter()
        .flat_map(|model| [Transport::USB, Transport::Dongle].map(|transport| (model, transport)))
        .filter(|(model, transport)| model.ids().present(api, *transport))
        .collect()
}

// with both plugged in, the mouse talks over the cable
pub fn choose(api: &HidApi, model: Option<Model>, via: Option<Transport>) -> Result<(Model, Transport)> {
    let found: Vec<(Model, Transport)> = connected(api)
        .into_iter()
        .filter(|(found_model, found_transport)| {
            model.is_none_or(|wanted| wanted == *found_model) && via.is_none_or(|wanted| wanted == *found_transport)
        })
        .collect();

    let Some(&first) = found.first() else {
        let what = model.map_or("supported Glorious mouse", Model::name);
        let how = via.map_or_else(String::new, |transport| format!(" over {transport}"));
        bail!("no {what} found{how}");
    };

    if found.iter().any(|(found_model, _)| *found_model != first.0) {
        let names: Vec<&str> = found.iter().map(|(found_model, _)| found_model.name()).collect();
        bail!(
            "several mice are connected ({}), pick one with --model",
            names.join(", ")
        );
    }

    Ok(first)
}

// the only place that needs to know every mouse
// the rest goes through the Mouse trait
pub fn run(model: Model, cmd: &MouseCommand, cfg: &mut Config, out: &Out, profile: Option<ProfileSlot>) -> Result<()> {
    match model {
        Model::ModelO2Wireless => mouse::run(cfg.model_o2_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelOWireless => mouse::run(cfg.model_o_wireless.get_or_insert_default(), cmd, out, profile),
    }
}
