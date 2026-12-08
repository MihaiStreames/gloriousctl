pub mod model_o2_wireless;
pub mod model_o_wireless;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use hidapi::HidApi;

use crate::cli::Command;
use crate::config::Config;
use crate::hid;
use crate::hid::Ids;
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
            Self::ModelO2Wireless => "Model O 2 Wireless",
            Self::ModelOWireless => "Model O Wireless",
        }
    }

    pub const fn ids(self) -> Ids {
        match self {
            Self::ModelO2Wireless => model_o2_wireless::IDS,
            Self::ModelOWireless => model_o_wireless::IDS,
        }
    }
}

pub fn connected(api: &HidApi) -> Vec<(Model, Transport)> {
    Model::ALL
        .into_iter()
        .flat_map(|m| [Transport::Usb, Transport::Dongle].map(|t| (m, t)))
        .filter(|(m, t)| m.ids().present(api, *t))
        .collect()
}

// the cable wins over the dongle: with both plugged in, the mouse talks over the cable
pub fn choose(api: &HidApi, model: Option<Model>, via: Option<Transport>) -> Result<(Model, Transport)> {
    let found: Vec<(Model, Transport)> = connected(api)
        .into_iter()
        .filter(|(m, t)| model.is_none_or(|x| x == *m) && via.is_none_or(|x| x == *t))
        .collect();

    let Some(&first) = found.first() else {
        let what = model.map_or("supported Glorious mouse", Model::name);
        let how = via.map_or_else(String::new, |t| format!(" over {t}"));
        bail!("no {what} found{how}");
    };

    if found.iter().any(|(m, _)| *m != first.0) {
        let names: Vec<&str> = found.iter().map(|(m, _)| m.name()).collect();
        bail!(
            "several mice are connected ({}), pick one with --model",
            names.join(", ")
        );
    }

    Ok(first)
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
            Self::DryRun(t) => *t,
        }
    }

    pub const fn link(&self) -> Option<&Link> {
        match self {
            Self::Live(link) => Some(link),
            Self::DryRun(_) => None,
        }
    }

    pub fn send<P: AsRef<[u8]>>(&self, label: &str, packets: &[P], delay_ms: u64) -> Result<()> {
        for p in packets {
            match self {
                Self::Live(link) => link
                    .send(p.as_ref(), delay_ms)
                    .with_context(|| format!("setting {label}"))?,
                Self::DryRun(_) => println!("{label:>11}: {}", hid::hex(p.as_ref())),
            }
        }

        Ok(())
    }
}

pub fn run(model: Model, cmd: &Command, cfg: &mut Config, out: &Out, profile: Option<ProfileSlot>) -> Result<()> {
    match model {
        Model::ModelO2Wireless => {
            model_o2_wireless::run(cmd, cfg.model_o2_wireless.get_or_insert_default(), out, profile)
        }
        Model::ModelOWireless => model_o_wireless::run(cmd, cfg.model_o_wireless.get_or_insert_default(), out, profile),
    }
}

pub fn unsupported(model: Model, what: &str) -> anyhow::Error {
    anyhow::anyhow!("the {} has no {what}", model.name())
}
