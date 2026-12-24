use std::fs;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use serde::Deserialize;
use serde::Serialize;

use crate::devices::model_o_wireless;
use crate::devices::model_o2_wireless;

// one section per mouse, added on first use
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(clippy::struct_field_names, reason = "these are the section names in the file")]
pub struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_o2_wireless: Option<model_o2_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_o2_mini_wireless: Option<model_o2_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_d2_wireless: Option<model_o2_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_o_wireless: Option<model_o_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_o_minus_wireless: Option<model_o_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_o_pro_wireless: Option<model_o_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_d_wireless: Option<model_o_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_d_minus_wireless: Option<model_o_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_d_pro_wireless: Option<model_o_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_series_one_pro_wireless: Option<model_o_wireless::Settings>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }

        let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("invalid settings in {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }

        // follow a symlink instead of replacing it
        let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let new = target.with_extension("toml.new");

        // swapped in at the end so a failed save keeps the old file
        let text = toml::to_string_pretty(self)?;
        fs::write(&new, text)
            .and_then(|()| fs::rename(&new, &target))
            .with_context(|| format!("writing {}", path.display()))
    }
}

pub fn default_path() -> Result<PathBuf> {
    let dir = dirs::config_dir().context("no config directory on this system")?;
    Ok(dir.join("gloriousctl").join("config.toml"))
}

#[cfg(test)]
#[path = "../tests/config.rs"]
mod tests;
