use super::*;
use crate::devices::Model;
use crate::devices::mouse;
use crate::support::FakeMouse;
use crate::support::colors;
use crate::support::command;
use crate::support::golden;
use crate::support::hexes;
use crate::support::percent;
use crate::support::slot;
use crate::support::stages;
use crate::types::dpi::DPI;

fn fixture() -> std::collections::BTreeMap<String, Vec<String>> {
    golden(include_str!("golden/model_o_wireless.json"))
}

fn performance(list: &[(u32, &str)], active: u8, debounce: u8) -> Performance {
    Performance {
        dpi: stages(list, active),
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

// from the real mouse over the dongle
const BATTERY: [u8; 9] = [0x00, 0xA1, 0x00, 0x02, 0x02, 0x00, 0x83, 0x00, 0x64];
const FIRMWARE: [u8; 13] = [
    0x00, 0xA1, 0x00, 0x00, 0x04, 0x00, 0x81, 0x00, 0x03, 0x08, 0x01, 0x20, 0x22,
];

fn out(mouse: &FakeMouse) -> Out {
    Out {
        model: Model::ModelOWireless,
        transport: Transport::Dongle,
        link: Some(Box::new(mouse.clone())),
    }
}

#[test]
fn replies_from_the_real_mouse_parse() {
    assert_eq!(
        parse_battery(&reply(&BATTERY)),
        Some(Battery {
            percent: 100,
            charging: false
        })
    );

    assert_eq!(parse_firmware(&reply(&FIRMWARE)).as_deref(), Some("0.3.8.1"));
}

#[test]
fn replies_that_are_not_ok_or_answer_something_else_are_not_read() {
    let busy = reply(&[0x00, 0xA0, 0x00, 0x02, 0x02, 0x00, 0x83, 0x00, 0x64]);
    assert_eq!(status(&busy), Status::Busy);
    assert_eq!(parse_battery(&busy), None);

    let firmware = reply(&[0x00, 0xA1, 0x00, 0x00, 0x04, 0x00, 0x81, 0x00, 0x03]);
    assert_eq!(parse_battery(&firmware), None);
    assert_eq!(
        parse_firmware(&reply(&[0x00, 0xA0, 0x00, 0x00, 0x04, 0x00, 0x81])),
        None
    );
    assert_eq!(status(&reply(&[0x00, 0xA4])), Status::MouseUnreachable);
}

#[test]
fn dpi_above_the_sensor_limit_is_rejected() {
    assert!(DPI::<19_000>::try_from(19_050).is_err());
    let stages = &Settings::default().profiles[0].performance.dpi;
    assert!(stages.edited(Some(&[400, 26_000]), None, None).is_err());
}

// the real dongle does this now and then
#[test]
fn a_dropped_command_is_sent_again() {
    let mouse = FakeMouse::replying(&[reply(&BATTERY), reply(&FIRMWARE)]);
    let version = Settings::default().firmware(&out(&mouse)).unwrap();
    assert_eq!(version.as_deref(), Some("0.3.8.1"));

    let query = (firmware_query(Transport::Dongle).to_vec(), 60);
    assert_eq!(mouse.sent(), [query.clone(), query]);
}

// wired and wireless only differ in their data
#[test]
fn a_dropped_wireless_brightness_is_sent_again() {
    let [mut wired, wireless] = brightness_packets(percent(100), Some(percent(50)));
    wired[1] = 0xA1;

    let mouse = FakeMouse::replying(&[wired, wired]);
    let settings = Settings {
        brightness: percent(100),
        wireless_brightness: Some(percent(50)),
        ..Default::default()
    };
    send_brightness(&out(&mouse), &settings).unwrap();

    let sent = mouse.sent();
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[1..], [(wireless.to_vec(), 30), (wireless.to_vec(), 30)]);
}

#[test]
fn a_busy_mouse_is_waited_for_and_a_refused_command_is_sent_again() {
    let busy = reply(&[0x00, 0xA0, 0x00, 0x00, 0x01, 0x00, 0x05]);
    let refused = reply(&[0x00, 0xA2, 0x00, 0x00, 0x01, 0x00, 0x05]);

    for (replies, sent) in [
        (vec![busy, busy], 1),
        (vec![refused], 2),
        (vec![busy, refused, refused], 3),
    ] {
        let mouse = FakeMouse::replying(&replies);
        send(&out(&mouse), "profile", &profile_packet(slot(1)), 50).unwrap();
        assert_eq!(mouse.sent().len(), sent, "{replies:02x?}");
    }
}

#[test]
fn a_setting_the_mouse_never_takes_is_an_error() {
    for (answer, want) in [
        (reply(&[0x00, 0xA4]), "cannot reach the mouse"),
        (
            reply(&[0x00, 0xA2, 0x00, 0x00, 0x01, 0x00, 0x05]),
            "did not accept the profile command",
        ),
        (reply(&BATTERY), "did not answer the profile command"),
    ] {
        let mouse = FakeMouse::replying(&[answer; 11]);
        let err = send(&out(&mouse), "profile", &profile_packet(slot(1)), 50).unwrap_err();
        assert!(err.to_string().contains(want), "{err}");
    }
}

// the real mouse answers motion sync with a3
#[test]
fn an_unsupported_setting_does_not_stop_the_rest() {
    let mouse = FakeMouse::replying(&[reply(&[0x00, 0xA3, 0x00, 0x02, 0x02, 0x01, 0x09, 0xFF, 0x00])]);
    let motion_sync = packet(TO_MOUSE, 2, 1, 0x09, &[0xFF, 0]);
    send(&out(&mouse), "performance", &motion_sync, 50).unwrap();
    assert_eq!(mouse.sent().len(), 1);
}

// class, command and the wait after it
#[test]
fn commands_send_the_right_packets_in_order() {
    let performance = [
        (1, 0x01, 30),
        (2, 0x01, 30),
        (1, 0x08, 30),
        (1, 0x02, 120),
        (1, 0x00, 30),
        (0, 0x08, 50),
        (1, 0x09, 50),
    ];
    let lighting = [(2, 0x00, 30)];
    let brightness = [(2, 0x02, 30); 2];
    let switch = [(0, 0x05, 50), (2, 0x00, 30)];
    let profile = [&performance[..], &lighting].concat();

    for (text, want) in [
        ("dpi --stages 400,800 --active 2", performance.to_vec()),
        ("perf --polling 500", performance.to_vec()),
        ("led --speed 10", lighting.to_vec()),
        ("led --brightness 10", [&lighting[..], &brightness].concat()),
        ("switch 2", switch.to_vec()),
        ("apply", [&profile.repeat(3)[..], &brightness, &switch].concat()),
    ] {
        let mouse = FakeMouse::default();
        mouse::run(&mut Settings::default(), &command(text), &out(&mouse), None).unwrap();

        let sent = mouse.sent();
        let sent: Vec<_> = sent
            .iter()
            .map(|(packet, delay)| (packet[5], packet[6], *delay))
            .collect();
        assert_eq!(sent, want, "{text}");
    }
}
