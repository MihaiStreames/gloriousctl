mod cli;
mod config;
mod devices;
mod hid;
mod types;

use std::path::Path;

use anyhow::Result;
use clap::Parser;
use cli::Cli;
use cli::Command;
use config::Config;
use devices::Model;
use devices::Out;
use hid::Transport;
use hidapi::HidApi;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let path = match &cli.config {
        Some(p) => p.clone(),
        None => config::default_path()?,
    };
    let mut cfg = Config::load(&path)?;

    let (model, out) = match cli.command {
        Command::List => return list(),
        Command::Show => return show(&path, &cfg),
        // a dry run needs no mouse, so it needs to be told which one
        _ if cli.dry_run => {
            let model = cli.model.unwrap_or(Model::ModelO2Wireless);
            (model, Out::DryRun(cli.via.unwrap_or(Transport::Usb)))
        }
        _ => {
            let api = HidApi::new()?;
            let (model, transport) = devices::choose(&api, cli.model, cli.via)?;
            (model, Out::open(&api, model, transport)?)
        }
    };

    devices::run(model, &cli.command, &mut cfg, &out, cli.profile)?;

    let changes_settings = !matches!(cli.command, Command::Status | Command::Watch { .. });
    if changes_settings && !cli.dry_run {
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

        for d in api.device_list() {
            let Some(t) = ids.transport_of(d) else { continue };
            any = true;

            println!(
                "{:<18} {t:<6} {:04x}:{:04x} interface {} usage {:04x}:{:04x}  {}",
                model.name(),
                d.vendor_id(),
                d.product_id(),
                d.interface_number(),
                d.usage_page(),
                d.usage(),
                d.path().to_string_lossy()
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
