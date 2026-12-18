mod cli;
mod config;
mod devices;
mod hid;
mod types;

use std::path::Path;

use anyhow::Result;
use clap::Parser;
use cli::CLI;
use cli::Command;
use config::Config;
use devices::Model;
use devices::Out;
use hid::Transport;
use hidapi::HidApi;

fn main() -> Result<()> {
    let cli = CLI::parse();
    let path = match &cli.config {
        Some(path) => path.clone(),
        None => config::default_path()?,
    };
    let mut cfg = Config::load(&path)?;

    let cmd = match cli.command {
        Command::List => return list(),
        Command::Show => return show(&path, &cfg),
        Command::Mouse(cmd) => cmd,
    };

    // a dry run needs no mouse, so it needs to be told which one
    let (model, out) = if cli.dry_run {
        let model = cli.model.unwrap_or(Model::ModelO2Wireless);
        (model, Out::DryRun(cli.via.unwrap_or(Transport::USB)))
    } else {
        let api = HidApi::new()?;
        let (model, transport) = devices::choose(&api, cli.model, cli.via)?;
        (model, Out::open(&api, model, transport)?)
    };

    devices::run(model, &cmd, &mut cfg, &out, cli.profile)?;

    if cmd.changes_settings() && !cli.dry_run {
        cfg.save(&path)?;
    }

    Ok(())
}

fn show(path: &Path, cfg: &Config) -> Result<()> {
    let note = if path.exists() { "" } else { " (not created yet)" };
    println!("# {}{note}", path.display());
    print!("{}", toml::to_string_pretty(cfg)?);
    Ok(())
}

fn list() -> Result<()> {
    let api = HidApi::new()?;
    let mut any = false;

    for model in Model::ALL {
        let ids = model.ids();

        for device in api.device_list() {
            let Some(transport) = ids.transport_of(device) else {
                continue;
            };
            any = true;

            println!(
                "{:<18} {transport:<6} {:04x}:{:04x} interface {} usage {:04x}:{:04x}  {}",
                model.name(),
                device.vendor_id(),
                device.product_id(),
                device.interface_number(),
                device.usage_page(),
                device.usage(),
                device.path().to_string_lossy()
            );
        }
    }

    if !any {
        println!("No supported Glorious mouse found.");
    }

    Ok(())
}

#[cfg(test)]
#[path = "../tests/support.rs"]
mod support;
