mod cli;
mod config;
mod devices;
mod firmware;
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

    match &cli.command {
        Command::List => list(),
        Command::Show => show(&path, &Config::load(&path)?),
        Command::Mouse(cmd) => {
            let mut cfg = Config::load(&path)?;
            let out = open(&cli)?;
            devices::run(cmd, &mut cfg, &out, cli.profile)?;

            if cmd.changes_settings() && !cli.dry_run {
                cfg.save(&path)?;
            }

            Ok(())
        }
    }
}

fn open(cli: &CLI) -> Result<Out> {
    // a dry run can't look for a mouse
    if cli.dry_run {
        let model = cli.model.unwrap_or(Model::ModelO2Wireless);
        return Ok(Out::dry_run(model, cli.via.unwrap_or(Transport::USB)));
    }

    let api = HidApi::new()?;
    let (model, transport) = devices::choose(devices::connected(&api), cli.model, cli.via)?;

    if !model.tested() {
        eprintln!(
            "warning: the {} is untested: its packets match Glorious CORE's, but nobody has tried them on a real one",
            model.name()
        );
    }

    Out::open(&api, model, transport)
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

    for model in Model::all() {
        for info in api.device_list() {
            let Some(transport) = model.ids().transport_of(info) else {
                continue;
            };
            any = true;

            let tag = if model.tested() { "" } else { "  (untested)" };
            println!(
                "{:<23} {transport:<6} {:04x}:{:04x} interface {} usage {:04x}:{:04x}  {}{tag}",
                model.name(),
                info.vendor_id(),
                info.product_id(),
                info.interface_number(),
                info.usage_page(),
                info.usage(),
                info.path().to_string_lossy()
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
