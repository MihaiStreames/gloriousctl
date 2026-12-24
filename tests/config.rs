use std::env;
use std::process;

use super::*;
use crate::devices::model_o_wireless;
use crate::devices::model_o2_wireless;
use crate::support::percent;
use crate::support::slot;

fn both() -> Config {
    let mut o2 = model_o2_wireless::Settings {
        active_profile: slot(2),
        ..Default::default()
    };

    o2.profiles[1].lighting.wireless_brightness = Some(percent(20));

    Config {
        model_o2_wireless: Some(o2),
        model_o_wireless: Some(model_o_wireless::Settings::default()),
        ..Default::default()
    }
}

#[test]
fn a_missing_settings_group_is_an_error_not_a_reset() {
    let text = toml::to_string_pretty(&both()).unwrap();
    let cut = text.replacen(
        "[model_o2_wireless.profiles.lighting]",
        "[model_o2_wireless.profiles.ignored]",
        1,
    );
    assert_ne!(cut, text);
    assert!(Config::parse(&cut).is_err());
}

#[test]
fn saved_config_loads_back_unchanged() {
    let cfg = both();
    let text = toml::to_string_pretty(&cfg).unwrap();
    assert_eq!(Config::parse(&text).unwrap(), cfg);
}

#[test]
fn each_mouse_gets_its_own_section_with_the_flat_dpi_layout() {
    let text = toml::to_string_pretty(&both()).unwrap();

    for want in [
        "[[model_o2_wireless.profiles.performance.dpi_stages]]",
        "[[model_o_wireless.profiles.dpi_stages]]",
        "active_stage = 1",
        "dpi = 1000",
        "wireless_brightness = 0",
    ] {
        assert!(text.contains(want), "{want} missing from\n{text}");
    }

    assert_eq!(toml::to_string_pretty(&Config::default()).unwrap(), "");
}

#[test]
fn invalid_files_are_rejected_on_load() {
    let good = toml::to_string_pretty(&both()).unwrap();

    let edits = [
        ("two profiles", "[[model_o_wireless.profiles]]", "[[ignored]]"),
        ("dpi", "dpi = 1000", "dpi = 1025"),
        ("o1 dpi limit", "dpi = 1000", "dpi = 26000"),
        ("active stage", "active_stage = 1", "active_stage = 9"),
        ("slot", "active_profile = 2", "active_profile = 4"),
        ("unknown mouse", "[model_o_wireless]", "[model_x]"),
    ];

    for (name, from, to) in edits {
        // the o1 section comes last, so the dpi limit edit lands there
        let text = if name == "o1 dpi limit" {
            let at = good.rfind(from).unwrap();
            format!("{}{to}{}", &good[..at], &good[at + from.len()..])
        } else {
            good.replacen(from, to, 1)
        };

        assert_ne!(text, good, "{name} edit did not apply");
        assert!(Config::parse(&text).is_err(), "{name}");
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!("gloriousctl-{name}-{}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_config_is_created_replaced_and_read_back() {
    let dir = temp_dir("save");
    let path = dir.join("new").join("config.toml");
    assert_eq!(Config::load(&path).unwrap(), Config::default());

    for cfg in [Config::default(), both()] {
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), cfg);
    }

    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_save_that_fails_keeps_the_old_settings() {
    let dir = temp_dir("failed-save");
    let path = dir.join("config.toml");
    both().save(&path).unwrap();

    // a folder in the way of the new file
    fs::create_dir(dir.join("config.toml.new")).unwrap();
    assert!(Config::default().save(&path).is_err());
    assert_eq!(Config::load(&path).unwrap(), both());
    fs::remove_dir_all(dir).unwrap();
}
