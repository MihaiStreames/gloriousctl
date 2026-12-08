use super::*;
use crate::types::Percent;
use crate::types::ProfileSlot;

fn both() -> Config {
    let mut o2 = model_o2_wireless::Settings {
        active_profile: ProfileSlot::try_from(2).unwrap(),
        ..Default::default()
    };

    o2.profiles[1].lighting.wireless_brightness = Some(Percent::try_from(20).unwrap());

    Config {
        model_o2_wireless: Some(o2),
        model_o_wireless: Some(model_o_wireless::Settings::default()),
    }
}

#[test]
fn the_built_in_defaults_are_valid() {
    let o2 = model_o2_wireless::Settings::default();
    let o1 = model_o_wireless::Settings::default();
    assert_eq!(o2.profiles[0], o2.profiles[2]);
    assert_eq!(o1.profiles[0], o1.profiles[2]);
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
fn files_from_before_several_mice_become_the_model_o2_section() {
    let o2 = both().model_o2_wireless.unwrap();
    let old = toml::to_string_pretty(&o2).unwrap();

    let cfg = Config::parse(&old).unwrap();
    assert_eq!(cfg.model_o2_wireless, Some(o2));
    assert_eq!(cfg.model_o_wireless, None);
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
