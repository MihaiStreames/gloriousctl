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

const CORE_STAGES: [(u32, &str); 4] = [(400, "FFA40D"), (800, "26B4FF"), (1600, "FF2626"), (3200, "18B30A")];
const TRANSPORTS: [(Transport, &str); 2] = [(Transport::USB, "usb"), (Transport::Dongle, "dongle")];

fn fixture() -> std::collections::BTreeMap<String, Vec<String>> {
    golden(include_str!("golden/model_o2_wireless.json"))
}

#[test]
fn lighting_matches_glorious_core() {
    let cases = [
        (
            "breathing3",
            1,
            Lighting {
                effect: Effect::Breathing,
                colors: colors(&["ff0000", "00ff00", "0000ff"]),
                speed: percent(63),
                brightness: percent(3),
                wireless_brightness: Some(percent(100)),
            },
        ),
        (
            "glorious",
            2,
            Lighting {
                effect: Effect::Glorious,
                colors: colors(&["ff0000"]),
                speed: percent(50),
                brightness: percent(60),
                wireless_brightness: None,
            },
        ),
        (
            "solid6",
            3,
            Lighting {
                effect: Effect::Solid,
                colors: colors(&["010203", "040506", "070809", "0a0b0c", "0d0e0f", "101112"]),
                speed: percent(0),
                brightness: percent(0),
                wireless_brightness: Some(percent(47)),
            },
        ),
        (
            "dim1",
            1,
            Lighting {
                effect: Effect::Solid,
                colors: colors(&["ff0000"]),
                speed: percent(4),
                brightness: percent(1),
                wireless_brightness: Some(percent(4)),
            },
        ),
        (
            "dim5",
            1,
            Lighting {
                effect: Effect::Solid,
                colors: colors(&["ff0000"]),
                speed: percent(5),
                brightness: percent(5),
                wireless_brightness: Some(percent(0)),
            },
        ),
        (
            "off",
            1,
            Lighting {
                effect: Effect::Off,
                colors: colors(&[]),
                speed: percent(100),
                brightness: percent(100),
                wireless_brightness: None,
            },
        ),
    ];

    let golden = fixture();

    for (name, profile, lighting) in cases {
        for (transport, transport_name) in TRANSPORTS {
            let key = format!("lighting_{name}_{transport_name}");
            assert_eq!(
                hexes(&lighting_packets(transport, slot(profile), &lighting)),
                golden[&key],
                "{key}"
            );
        }
    }
}

#[test]
fn performance_matches_glorious_core() {
    let cases = [
        (
            "default",
            1,
            Performance {
                dpi: stages(&CORE_STAGES, 3),
                polling_rate: PollingRate::Hz1000,
                lift_off_mm: LiftOff::Mm1,
                debounce_ms: Debounce::try_from(2).unwrap(),
                motion_sync: false,
                sleep_minutes: SleepTimer::try_from(7).unwrap(),
            },
        ),
        (
            "six",
            2,
            Performance {
                dpi: stages(
                    &[
                        (100, "010203"),
                        (850, "040506"),
                        (12800, "070809"),
                        (19950, "0A0B0C"),
                        (26000, "0D0E0F"),
                        (5000, "101112"),
                    ],
                    5,
                ),
                polling_rate: PollingRate::Hz500,
                lift_off_mm: LiftOff::Mm2,
                debounce_ms: Debounce::try_from(16).unwrap(),
                motion_sync: true,
                sleep_minutes: SleepTimer::try_from(0).unwrap(),
            },
        ),
        (
            "polling250",
            1,
            Performance {
                dpi: stages(&[(1600, "FFFFFF")], 1),
                polling_rate: PollingRate::Hz250,
                lift_off_mm: LiftOff::Mm1,
                debounce_ms: Debounce::try_from(2).unwrap(),
                motion_sync: false,
                sleep_minutes: SleepTimer::try_from(0).unwrap(),
            },
        ),
        (
            "one",
            3,
            Performance {
                dpi: stages(&[(1600, "FFFFFF")], 1),
                polling_rate: PollingRate::Hz125,
                lift_off_mm: LiftOff::Mm1,
                debounce_ms: Debounce::try_from(0).unwrap(),
                motion_sync: false,
                sleep_minutes: SleepTimer::try_from(0).unwrap(),
            },
        ),
    ];

    let golden = fixture();

    for (name, profile, performance) in cases {
        for (transport, transport_name) in TRANSPORTS {
            let key = format!("perf_{name}_{transport_name}");
            assert_eq!(
                hexes(&performance_packets(transport, slot(profile), &performance)),
                golden[&key],
                "{key}"
            );
        }
    }
}

#[test]
fn sleep_and_profile_match_glorious_core() {
    let golden = fixture();

    for (transport, transport_name) in TRANSPORTS {
        for minutes in [0, 1, 7, 15] {
            let key = format!("sleep_{minutes}_{transport_name}");
            let sleep = SleepTimer::try_from(minutes).unwrap();
            assert_eq!(hexes(&[sleep_packet(transport, sleep)]), golden[&key], "{key}");
        }

        for profile in [1, 3] {
            let key = format!("profile_{}_{transport_name}", profile - 1);
            assert_eq!(
                hexes(&[profile_packet(transport, slot(profile))]),
                golden[&key],
                "{key}"
            );
        }
    }
}

#[test]
fn battery_out_of_range_is_not_a_battery_event() {
    assert_eq!(
        parse_event(&[6, 0xFB, 87, 1]),
        Some(Event::Battery(Battery {
            percent: 87,
            charging: true
        }))
    );
    assert!(matches!(parse_event(&[6, 0xFB, 0]), Some(Event::Battery(_))));
    assert!(matches!(parse_event(&[6, 0xFB, 100]), Some(Event::Battery(_))));
    assert!(matches!(parse_event(&[6, 0xFB, 101, 0]), Some(Event::Unknown(_))));
}

#[test]
fn profile_and_button_events_parse() {
    assert_eq!(parse_event(&[6, 0xF6, 2]), Some(Event::ProfileChanged(2)));
    assert_eq!(parse_event(&[6, 0xF9, 0x80, 3]), Some(Event::ShortcutButton(3)));
    assert!(matches!(parse_event(&[6, 0xF9, 0x7F, 3]), Some(Event::Unknown(_))));
}

#[test]
fn other_report_ids_and_short_reports_are_ignored() {
    assert_eq!(parse_event(&[3, 0xFB, 87]), None);
    assert_eq!(parse_event(&[6, 0xFB]), None);
}

fn out(mouse: &FakeMouse, transport: Transport) -> Out {
    Out {
        model: Model::ModelO2Wireless,
        transport,
        link: Some(Box::new(mouse.clone())),
    }
}

#[test]
fn the_firmware_version_is_the_usb_revision_in_hex() {
    let out = out(&FakeMouse::default(), Transport::USB);
    let version = Settings::default().firmware(&out).unwrap();
    assert_eq!(version.as_deref(), Some("265"));
}

// command and the wait after it
#[test]
fn commands_send_the_right_packets_in_order() {
    let usb = (
        vec![(CMD_PERFORMANCE, 150), (CMD_SLEEP, 150)],
        vec![(CMD_LIGHTING, 100)],
    );
    let dongle = (
        vec![
            (CMD_PERFORMANCE, 150),
            (CMD_PERFORMANCE, 150),
            (CMD_PERFORMANCE, 150),
            (CMD_PERFORMANCE, 150),
            (CMD_SLEEP, 150),
        ],
        vec![(CMD_LIGHTING, 50); 3],
    );
    let switch = vec![(CMD_PROFILE, 550)];

    for (transport, (performance, lighting)) in [(Transport::USB, usb), (Transport::Dongle, dongle)] {
        let profile = [&performance[..], &lighting].concat();

        for (text, want) in [
            ("dpi --stages 400,800 --active 2", performance.clone()),
            ("perf --sleep 5", performance.clone()),
            ("led --speed 10", lighting.clone()),
            ("led --brightness 10", lighting.clone()),
            ("switch 2", switch.clone()),
            ("apply", [&profile.repeat(3)[..], &switch].concat()),
        ] {
            let mouse = FakeMouse::default();
            mouse::run(&mut Settings::default(), &command(text), &out(&mouse, transport), None).unwrap();

            let sent = mouse.sent();
            let sent: Vec<_> = sent.iter().map(|(packet, delay)| (packet[1], *delay)).collect();
            assert_eq!(sent, want, "{text} over {transport}");
        }
    }
}
