use super::*;
use crate::support::golden;
use crate::support::hexes;
use crate::types::RGB;
use crate::types::dpi::DPI;
use crate::types::dpi::DPIStage;

// glorious core's defaults: 400 / 800 / 1600 / 3200 with 1600 active
const CORE_STAGES: [(u32, &str); 4] = [(400, "FFA40D"), (800, "26B4FF"), (1600, "FF2626"), (3200, "18B30A")];

const TRANSPORTS: [(Transport, &str); 2] = [(Transport::USB, "usb"), (Transport::Dongle, "dongle")];

fn fixture() -> std::collections::BTreeMap<String, Vec<String>> {
    golden(include_str!("golden/model_o2_wireless.json"))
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

fn stages(list: &[(u32, &str)], active: u8) -> Stages {
    let stages = list
        .iter()
        .map(|(dpi, color)| DPIStage {
            dpi: DPI::try_from(*dpi).unwrap(),
            color: color.parse().unwrap(),
        })
        .collect();
    Stages::new(stages, active).unwrap()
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
    assert!(matches!(parse_event(&[6, 0xFB, 101, 0]), Some(Event::Unknown(_))));
}

#[test]
fn other_report_ids_and_short_reports_are_ignored() {
    assert_eq!(parse_event(&[3, 0xFB, 87]), None);
    assert_eq!(parse_event(&[6, 0xFB]), None);
}
