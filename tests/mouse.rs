use super::*;
use crate::cli::OnOff;
use crate::devices::Model;
use crate::devices::model_o_wireless;
use crate::devices::model_o2_wireless;
use crate::hid::Transport;
use crate::support::command;
use crate::support::percent;
use crate::support::slot;
use crate::support::stages;

fn perf_args() -> PerfArgs {
    PerfArgs {
        polling: None,
        debounce: None,
        lod: None,
        motion_sync: None,
        sleep: None,
    }
}

fn perf_with(edit: impl FnOnce(&mut PerfArgs)) -> PerfArgs {
    let mut args = perf_args();
    edit(&mut args);
    args
}

fn led_args() -> LEDArgs {
    LEDArgs {
        effect: None,
        colors: None,
        speed: None,
        brightness: None,
        wireless_brightness: None,
        same_brightness: false,
    }
}

// a dry run only prints so the commands can run here without a mouse
fn run_on<M: Mouse>(mouse: &mut M, cmd: &MouseCommand, profile: u8) -> Result<()> {
    let out = Out::dry_run(Model::ModelOWireless, Transport::USB);
    run(mouse, cmd, &out, Some(slot(profile)))
}

#[test]
fn settings_kept_for_the_whole_mouse_change_for_every_profile() {
    let mut o1 = model_o_wireless::Settings::default();
    let polling = MouseCommand::Perf(PerfArgs {
        polling: Some(PollingRate::Hz250),
        ..perf_args()
    });
    run_on(&mut o1, &polling, 2).unwrap();
    assert_eq!(*o1.profile_mut(slot(3)).polling_rate, PollingRate::Hz250);

    let mut o2 = model_o2_wireless::Settings::default();
    run_on(&mut o2, &polling, 2).unwrap();
    assert_eq!(*o2.profile_mut(slot(2)).polling_rate, PollingRate::Hz250);
    assert_eq!(*o2.profile_mut(slot(3)).polling_rate, PollingRate::Hz1000);
}

#[test]
fn settings_a_mouse_does_not_have_are_refused_by_name() {
    let mut o1 = model_o_wireless::Settings::default();

    let refused = [
        (perf_with(|args| args.lod = Some(LiftOff::Mm2)), "lift-off"),
        (perf_with(|args| args.motion_sync = Some(OnOff::On)), "motion sync"),
        (
            perf_with(|args| args.sleep = Some(SleepTimer::try_from(5).unwrap())),
            "sleep timer",
        ),
    ];

    for (args, what) in refused {
        let err = run_on(&mut o1, &MouseCommand::Perf(args), 1).unwrap_err().to_string();
        assert!(err.contains("Model O Wireless") && err.contains(what), "{err}");
    }

    let mut o2 = model_o2_wireless::Settings::default();
    run_on(
        &mut o2,
        &MouseCommand::Perf(perf_with(|args| args.lod = Some(LiftOff::Mm2))),
        1,
    )
    .unwrap();
    assert_eq!(o2.profile_mut(slot(1)).lift_off.as_deref(), Some(&LiftOff::Mm2));
}

#[test]
fn brightness_is_only_sent_when_asked_for() {
    let mut o1 = model_o_wireless::Settings::default();
    let mut profile = o1.profile_mut(slot(1));

    let speed = LEDArgs {
        speed: Some(percent(10)),
        ..led_args()
    };
    assert_eq!(edit_led(&mut profile, &speed).unwrap(), [Part::Lighting]);

    let same = LEDArgs {
        same_brightness: true,
        ..led_args()
    };
    assert_eq!(
        edit_led(&mut profile, &same).unwrap(),
        [Part::Lighting, Part::Brightness]
    );
}

#[test]
fn brightness_edits_follow_the_flags() {
    let mut o2 = model_o2_wireless::Settings::default();

    let both = LEDArgs {
        brightness: Some(percent(40)),
        wireless_brightness: Some(percent(5)),
        ..led_args()
    };
    run_on(&mut o2, &MouseCommand::LED(both), 1).unwrap();
    assert_eq!(o2.profiles[0].lighting.wireless_brightness, Some(percent(5)));

    let wired_only = LEDArgs {
        brightness: Some(percent(70)),
        ..led_args()
    };
    run_on(&mut o2, &MouseCommand::LED(wired_only), 1).unwrap();
    assert_eq!(o2.profiles[0].lighting.brightness, percent(70));
    assert_eq!(o2.profiles[0].lighting.wireless_brightness, Some(percent(5)));

    let same = LEDArgs {
        same_brightness: true,
        ..led_args()
    };
    run_on(&mut o2, &MouseCommand::LED(same), 1).unwrap();
    assert_eq!(o2.profiles[0].lighting.wireless_brightness, None);
}

#[test]
fn switching_profiles_remembers_the_new_one() {
    let mut o1 = model_o_wireless::Settings::default();
    run_on(&mut o1, &MouseCommand::Switch { slot: slot(3) }, 1).unwrap();
    assert_eq!(o1.active_profile(), slot(3));
}

#[test]
fn dpi_edits_reach_the_chosen_profile_or_change_nothing() {
    let mut o1 = model_o_wireless::Settings::default();
    let before = o1.clone();

    for bad in [
        "dpi --stages 26000",
        "dpi --active 2",
        "dpi --stages 400,800 --colors ff0000",
    ] {
        assert!(run_on(&mut o1, &command(bad), 2).is_err(), "{bad}");
        assert_eq!(o1, before, "{bad}");
    }

    let edit = command("dpi --stages 400,800 --colors ff0000,00ff00 --active 2");
    run_on(&mut o1, &edit, 2).unwrap();

    let dpi = &o1.profiles[1].performance.dpi;
    assert_eq!(*dpi, stages(&[(400, "ff0000"), (800, "00ff00")], 2));
    assert_eq!(o1.profiles[0], before.profiles[0]);
}
