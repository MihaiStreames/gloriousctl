pub mod model_o2_wireless;
pub mod model_o_wireless;
pub mod mouse;

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::bail;
use clap::ValueEnum;
use hidapi::HidApi;

use crate::cli::MouseCommand;
use crate::config::Config;
use crate::hid;
use crate::hid::HIDLink;
use crate::hid::IDs;
use crate::hid::Link;
use crate::hid::Transport;
use crate::types::ProfileSlot;

// core has one class for the O 2, O 2 Mini and D 2
// and another for the rest with the same class
#[expect(clippy::enum_variant_names, reason = "these are the full product names")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Model {
    #[value(name = "o2-wireless", alias = "o2")]
    ModelO2Wireless,
    #[value(name = "o2-mini-wireless", alias = "o2-mini")]
    ModelO2MiniWireless,
    #[value(name = "d2-wireless", alias = "d2")]
    ModelD2Wireless,
    #[value(name = "o-wireless", alias = "o")]
    ModelOWireless,
    #[value(name = "o-minus-wireless", alias = "o-minus")]
    ModelOMinusWireless,
    #[value(name = "o-pro-wireless", alias = "o-pro")]
    ModelOProWireless,
    #[value(name = "d-wireless", alias = "d")]
    ModelDWireless,
    #[value(name = "d-minus-wireless", alias = "d-minus")]
    ModelDMinusWireless,
    #[value(name = "d-pro-wireless", alias = "d-pro")]
    ModelDProWireless,
    #[value(name = "series-one-pro-wireless", alias = "series-one-pro")]
    SeriesOneProWireless,
}

impl Model {
    pub fn all() -> &'static [Self] {
        Self::value_variants()
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::ModelO2Wireless => "Model O 2 Wireless",
            Self::ModelO2MiniWireless => "Model O 2 Mini Wireless",
            Self::ModelD2Wireless => "Model D 2 Wireless",
            Self::ModelOWireless => "Model O Wireless",
            Self::ModelOMinusWireless => "Model O Minus Wireless",
            Self::ModelOProWireless => "Model O Pro Wireless",
            Self::ModelDWireless => "Model D Wireless",
            Self::ModelDMinusWireless => "Model D Minus Wireless",
            Self::ModelDProWireless => "Model D Pro Wireless",
            Self::SeriesOneProWireless => "Series One Pro Wireless",
        }
    }

    pub const fn ids(self) -> IDs {
        match self {
            Self::ModelO2Wireless => model_o2_wireless::ids(0x822A, 0x822D),
            Self::ModelO2MiniWireless => model_o2_wireless::ids(0x826A, 0x826D),
            Self::ModelD2Wireless => model_o2_wireless::ids(0x824A, 0x824D),
            Self::ModelOWireless => model_o_wireless::ids(0x2011, 0x2022),
            Self::ModelOMinusWireless => model_o_wireless::ids(0x2013, 0x2024),
            Self::ModelOProWireless => model_o_wireless::ids(0x2015, 0x2027),
            Self::ModelDWireless => model_o_wireless::ids(0x2012, 0x2023),
            Self::ModelDMinusWireless => model_o_wireless::ids(0x2014, 0x2025),
            Self::ModelDProWireless => model_o_wireless::ids(0x2017, 0x2029),
            Self::SeriesOneProWireless => model_o_wireless::ids(0x2018, 0x2031),
        }
    }

    // on a real one
    pub const fn tested(self) -> bool {
        matches!(self, Self::ModelO2Wireless | Self::ModelOWireless)
    }

    // e.g. ModelO2Wireless
    pub fn core_id(self) -> String {
        self.name().replace(' ', "")
    }
}

// no link means a dry run
pub struct Out {
    pub model: Model,
    pub transport: Transport,
    link: Option<Box<dyn Link>>,
}

impl Out {
    pub fn open(api: &HidApi, model: Model, transport: Transport) -> Result<Self> {
        let link =
            HIDLink::open(api, &model.ids(), transport).with_context(|| format!("opening the {}", model.name()))?;

        Ok(Self {
            model,
            transport,
            link: Some(Box::new(link)),
        })
    }

    pub const fn dry_run(model: Model, transport: Transport) -> Self {
        Self {
            model,
            transport,
            link: None,
        }
    }

    pub fn link(&self) -> Option<&dyn Link> {
        self.link.as_deref()
    }

    pub fn send<P: AsRef<[u8]>>(&self, label: &str, packets: &[P], delay_ms: u64) -> Result<()> {
        for packet in packets {
            match &self.link {
                Some(link) => link
                    .send(packet.as_ref(), delay_ms)
                    .with_context(|| format!("setting {label}"))?,
                None => println!("{label:>11}: {}", hid::hex(packet.as_ref())),
            }
        }

        Ok(())
    }

    pub fn unsupported(&self, what: &str) -> anyhow::Error {
        anyhow!("the {} has no {what}", self.model.name())
    }
}

pub fn connected(api: &HidApi) -> Vec<(Model, Transport)> {
    Model::all()
        .iter()
        .flat_map(|model| [Transport::USB, Transport::Dongle].map(|transport| (*model, transport)))
        .filter(|(model, transport)| model.ids().present(api, *transport))
        .collect()
}

// usb comes first so the cable wins
pub fn choose(
    connected: Vec<(Model, Transport)>,
    model: Option<Model>,
    via: Option<Transport>,
) -> Result<(Model, Transport)> {
    let found: Vec<(Model, Transport)> = connected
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
        let mut names: Vec<&str> = found.iter().map(|(found_model, _)| found_model.name()).collect();
        names.dedup(); // usb and dongle
        bail!(
            "several mice are connected ({}), pick one with --model",
            names.join(", ")
        );
    }

    Ok(first)
}

pub fn run(cmd: &MouseCommand, cfg: &mut Config, out: &Out, profile: Option<ProfileSlot>) -> Result<()> {
    match out.model {
        Model::ModelO2Wireless => mouse::run(cfg.model_o2_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelO2MiniWireless => mouse::run(cfg.model_o2_mini_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelD2Wireless => mouse::run(cfg.model_d2_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelOWireless => mouse::run(cfg.model_o_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelOMinusWireless => mouse::run(cfg.model_o_minus_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelOProWireless => mouse::run(cfg.model_o_pro_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelDWireless => mouse::run(cfg.model_d_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelDMinusWireless => mouse::run(cfg.model_d_minus_wireless.get_or_insert_default(), cmd, out, profile),
        Model::ModelDProWireless => mouse::run(cfg.model_d_pro_wireless.get_or_insert_default(), cmd, out, profile),
        Model::SeriesOneProWireless => mouse::run(
            cfg.model_series_one_pro_wireless.get_or_insert_default(),
            cmd,
            out,
            profile,
        ),
    }
}

#[cfg(test)]
#[path = "../../tests/devices.rs"]
mod tests;
