use super::*;
use crate::support::golden;
use crate::support::hexes;
use crate::types::dpi::DPI;
use crate::types::dpi::DPIStage;

fn fixture() -> std::collections::BTreeMap<String, Vec<String>> {
    golden(include_str!("golden/model_o_wireless.json"))
}

fn slot(number: u8) -> ProfileSlot {
    ProfileSlot::try_from(number).unwrap()
}

fn percent(number: u8) -> Percent {
    Percent::try_from(number).unwrap()
}

fn colors(list: &[&str]) -> LEDColors {
    LEDColors::try_from(list.iter().map(|color| color.parse().unwrap()).collect::<Vec<RGB>>()).unwrap()
}

fn performance(list: &[(u32, &str)], active: u8, debounce: u8) -> Performance {
    let stages = list
        .iter()
        .map(|(dpi, color)| DPIStage {
            dpi: DPI::try_from(*dpi).unwrap(),
            color: color.parse().unwrap(),
        })
        .collect();

    Performance {
        dpi: Stages::new(stages, active).unwrap(),
        debounce_ms: Debounce::try_from(debounce).unwrap(),
    }
}

#[test]
fn lighting_matches_glorious_core() {
    let cases = [
        (
            "breathing3",
            1,
            Effect::Breathing,
            &["ff0000", "00ff00", "0000ff"][..],
            63,
            3,
            Some(100),
        ),
        ("seamless", 2, Effect::SeamlessBreathing, &["00ff00"], 50, 60, None),
        ("rave", 3, Effect::Rave, &[], 100, 60, None),
        ("wave", 1, Effect::Wave, &["123456"], 0, 100, Some(0)),
        (
            "solid6",
            3,
            Effect::Solid,
            &["010203", "040506", "070809", "0a0b0c", "0d0e0f", "101112"],
            0,
            0,
            Some(47),
        ),
        ("off", 1, Effect::Off, &[], 100, 100, None),
    ];

    let golden = fixture();

    for (name, profile, effect, list, speed, brightness, wireless) in cases {
        let lighting = Lighting {
            effect,
            colors: colors(list),
            speed: percent(speed),
        };

        let mut packets = vec![effect_packet(slot(profile), &lighting)];
        packets.extend(brightness_packets(percent(brightness), wireless.map(percent)));

        let key = format!("lighting_{name}");
        assert_eq!(hexes(&packets), golden[&key], "{key}");
    }
}

#[test]
fn performance_matches_glorious_core() {
    let defaults = performance(
        &[(400, "FFA40D"), (800, "26B4FF"), (1600, "FF2626"), (3200, "18B30A")],
        3,
        2,
    );

    let six = performance(
        &[
            (100, "010203"),
            (850, "040506"),
            (12800, "070809"),
            (19000, "0A0B0C"),
            (5000, "0D0E0F"),
            (1650, "101112"),
        ],
        5,
        16,
    );

    let two = performance(&[(400, "FFFFFF"), (19000, "000000")], 2, 8);
    let one = performance(&[(1600, "FFFFFF")], 1, 0);

    let cases = [
        ("default", 1, &defaults, PollingRate::Hz1000),
        ("six", 2, &six, PollingRate::Hz500),
        ("two", 3, &two, PollingRate::Hz250),
        ("one", 3, &one, PollingRate::Hz125),
    ];

    let golden = fixture();

    for (name, profile, performance, polling_rate) in cases {
        let key = format!("perf_{name}");
        assert_eq!(
            hexes(&performance_packets(slot(profile), performance, polling_rate)),
            golden[&key],
            "{key}"
        );
    }
}

#[test]
fn profile_and_queries_match_glorious_core() {
    let golden = fixture();
    assert_eq!(hexes(&[profile_packet(slot(1))]), golden["profile_0"]);
    assert_eq!(hexes(&[profile_packet(slot(3))]), golden["profile_2"]);
    assert_eq!(hexes(&[battery_query()]), golden["battery_query"]);
    assert_eq!(hexes(&[firmware_query(Transport::USB)]), golden["firmware_query_usb"]);
    assert_eq!(
        hexes(&[firmware_query(Transport::Dongle)]),
        golden["firmware_query_dongle"]
    );
}

fn reply(bytes: &[u8]) -> Packet {
    let mut packet = [0u8; PACKET_LEN];
    packet[..bytes.len()].copy_from_slice(bytes);
    packet
}

// both replies as the mouse sent them over the dongle
#[test]
fn replies_from_the_real_mouse_parse() {
    let battery = reply(&[0x00, 0xA1, 0x00, 0x02, 0x02, 0x00, 0x83, 0x00, 0x64]);
    assert_eq!(
        parse_battery(&battery),
        Some(Battery {
            percent: 100,
            charging: false
        })
    );

    let firmware = reply(&[
        0x00, 0xA1, 0x00, 0x00, 0x04, 0x00, 0x81, 0x00, 0x03, 0x08, 0x01, 0x20, 0x22,
    ]);
    assert_eq!(parse_firmware(&firmware).as_deref(), Some("0.3.8.1"));
}

#[test]
fn replies_that_are_not_ok_or_answer_something_else_are_not_read() {
    let busy = reply(&[0x00, 0xA0, 0x00, 0x02, 0x02, 0x00, 0x83, 0x00, 0x64]);
    assert_eq!(status(&busy), Status::Busy);
    assert_eq!(parse_battery(&busy), None);

    let firmware = reply(&[0x00, 0xA1, 0x00, 0x00, 0x04, 0x00, 0x81, 0x00, 0x03]);
    assert_eq!(parse_battery(&firmware), None);
    assert_eq!(status(&reply(&[0x00, 0xA4])), Status::MouseUnreachable);
}

#[test]
fn dpi_above_the_sensor_limit_is_rejected() {
    assert!(DPI::<19_000>::try_from(19_050).is_err());
    let stages = &Settings::default().profiles[0].performance.dpi;
    assert!(stages.edited(Some(&[400, 26_000]), None, None).is_err());
}
