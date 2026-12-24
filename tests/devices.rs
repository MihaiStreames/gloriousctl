use std::collections::HashSet;

use super::*;
use crate::support::golden;

// the untested mice rest on this
// their ids and limits have to be the ones core uses
#[test]
fn every_mouse_matches_glorious_cores_definition() {
    let golden = golden(include_str!("golden/devices.json"));

    for model in Model::all() {
        let IDs {
            vid,
            usb,
            dongle,
            write,
            read,
            ..
        } = model.ids();

        let (handler, dpi_limit) = match vid {
            0x093A => ("MouseV2DeviceHandler", 26_000),
            _ => ("MouseV2ProDeviceHandler", 19_000),
        };
        let collections = format!(
            "write {:04x}:{:04x} read {:04x}:{:04x}",
            write.page, write.id, read.page, read.id
        );

        let ours = [
            handler.to_owned(),
            format!("dpi {dpi_limit}"),
            format!("usb {vid:04x}:{usb:04x} {collections}"),
            format!("dongle {vid:04x}:{dongle:04x} {collections}"),
        ];

        assert_eq!(ours[..], golden[&model.core_id()], "{}", model.name());
    }
}

#[test]
fn no_two_mice_share_an_id() {
    let mut seen = HashSet::new();

    for model in Model::all() {
        let ids = model.ids();
        assert!(seen.insert((ids.vid, ids.usb)), "{}", model.name());
        assert!(seen.insert((ids.vid, ids.dongle)), "{}", model.name());
    }
}

// saved files and scripts out there use these names
#[test]
fn every_mouse_has_its_own_section_named_after_its_id() {
    for model in Model::all() {
        let mut cfg = Config::default();
        let out = Out::dry_run(*model, Transport::USB);
        run(&MouseCommand::Apply, &mut cfg, &out, None).unwrap();

        let value = model.to_possible_value().unwrap();
        let section = format!("model_{}", value.get_name().replace('-', "_"));
        let text = toml::to_string(&cfg).unwrap();
        let saved: toml::Table = text.parse().unwrap();
        assert_eq!(saved.keys().collect::<Vec<_>>(), [&section]);
        assert_eq!(Config::parse(&text).unwrap(), cfg);
    }

    for (text, model) in [
        ("o2", Model::ModelO2Wireless),
        ("o2-wireless", Model::ModelO2Wireless),
        ("o", Model::ModelOWireless),
        ("o-wireless", Model::ModelOWireless),
    ] {
        assert_eq!(Model::from_str(text, false), Ok(model));
    }
}

// only used where hidapi reports no usages
#[test]
fn the_vendor_interface_is_the_one_the_mouse_listens_on() {
    for model in Model::all() {
        let IDs {
            vid, vendor_interface, ..
        } = model.ids();
        assert_eq!(vendor_interface, if vid == 0x093A { 1 } else { 2 }, "{}", model.name());
    }
}

const O2_USB: (Model, Transport) = (Model::ModelO2Wireless, Transport::USB);
const O2_DONGLE: (Model, Transport) = (Model::ModelO2Wireless, Transport::Dongle);
const O_USB: (Model, Transport) = (Model::ModelOWireless, Transport::USB);
const O_DONGLE: (Model, Transport) = (Model::ModelOWireless, Transport::Dongle);

#[test]
fn the_cable_wins_unless_told_otherwise() {
    let both = || vec![O_USB, O_DONGLE];
    assert_eq!(choose(both(), None, None).unwrap(), O_USB);
    assert_eq!(choose(both(), None, Some(Transport::Dongle)).unwrap(), O_DONGLE);

    let all = vec![O2_USB, O2_DONGLE, O_USB, O_DONGLE];
    assert_eq!(choose(all, Some(Model::ModelOWireless), None).unwrap(), O_USB);
}

#[test]
fn several_mice_are_an_error_that_names_each_once() {
    let err = choose(vec![O2_DONGLE, O_USB, O_DONGLE], None, None).unwrap_err();
    assert_eq!(
        err.to_string(),
        "several mice are connected (Model O 2 Wireless, Model O Wireless), pick one with --model"
    );
}

#[test]
fn a_mouse_that_is_not_there_is_an_error_that_says_which() {
    for (model, via, want) in [
        (None, None, "no supported Glorious mouse found"),
        (Some(Model::ModelO2Wireless), None, "no Model O 2 Wireless found"),
        (
            Some(Model::ModelOWireless),
            Some(Transport::Dongle),
            "no Model O Wireless found over dongle",
        ),
    ] {
        let connected = if model.is_none() { vec![] } else { vec![O_USB] };
        assert_eq!(choose(connected, model, via).unwrap_err().to_string(), want);
    }
}
