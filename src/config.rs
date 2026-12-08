use std::fs;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use serde::Deserialize;
use serde::Serialize;

use crate::devices::model_o_wireless;
use crate::devices::model_o2_wireless;

// one section per mouse, created the first time that mouse is configured
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_o2_wireless: Option<model_o2_wireless::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_o_wireless: Option<model_o_wireless::Settings>,
}

pub fn default_path() -> Result<PathBuf> {
    let dir = dirs::config_dir().context("no config directory on this system")?;
    Ok(dir.join("gloriousctl").join("config.toml"))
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
        let mut table: toml::Table = toml::from_str(text)?;
        // files from before gloriousctl knew more than one mouse hold the model o 2's settings at the top
        if table.contains_key("profiles") {
            let o2 = ["active_profile", "profiles"]
                .into_iter()
                .filter_map(|k| table.remove_entry(k))
                .collect::<toml::Table>();
            table.insert("model_o2_wireless".into(), o2.into());
        }

        Ok(table.try_into()?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }

        let text = toml::to_string_pretty(self)?;
        fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }
}

#[cfg(test)]
#[path = "../tests/config.rs"]
mod tests;
