use super::dpi::Dpi;
use super::dpi::DpiStage;
use super::*;

type Dpi26k = Dpi<26_000>;

#[test]
fn dpi_accepts_only_the_range_in_steps_of_50() {
    for ok in [100, 150, 26_000] {
        assert!(Dpi26k::try_from(ok).is_ok(), "{ok}");
    }
    for bad in [0, 50, 425, 26_050, 70_000] {
        assert!(Dpi26k::try_from(bad).is_err(), "{bad}");
    }
    assert_eq!(Dpi26k::try_from(26_000).unwrap().value(), 26_000);
}

#[test]
fn bounded_values_reject_out_of_range() {
    assert!(Percent::try_from(100).is_ok());
    assert!(Percent::try_from(101).is_err());
    assert!(Debounce::try_from(17).is_err());
    assert!(SleepTimer::try_from(16).is_err());
    assert!(ProfileSlot::try_from(0).is_err());
    assert!(ProfileSlot::try_from(4).is_err());
    assert!("abc".parse::<Percent>().is_err());
}

#[test]
fn polling_rate_and_lift_off_only_take_known_values() {
    assert!(PollingRate::try_from(2000).is_err());
    assert!(PollingRate::try_from(0).is_err());
    assert!(LiftOff::try_from(0).is_err());
    assert!(LiftOff::try_from(3).is_err());
}

#[test]
fn dpi_stages_need_one_to_six_and_a_real_active_stage() {
    let stage = DpiStage {
        dpi: Dpi26k::try_from(800).unwrap(),
        color: Rgb::WHITE,
    };

    assert!(DpiStages::<26_000>::new(vec![], 1).is_err());
    assert!(DpiStages::<26_000>::new(vec![stage; 7], 1).is_err());
    assert!(DpiStages::<26_000>::new(vec![stage; 3], 0).is_err());
    assert!(DpiStages::<26_000>::new(vec![stage; 3], 4).is_err());
    assert_eq!(DpiStages::<26_000>::new(vec![stage; 6], 6).unwrap().active_index(), 5);
}

#[test]
fn led_colors_hold_at_most_six() {
    assert!(LedColors::try_from(vec![Rgb::WHITE; 6]).is_ok());
    assert!(LedColors::try_from(vec![Rgb::WHITE; 7]).is_err());
}

#[test]
fn rgb_parses_with_or_without_hash_and_rejects_junk() {
    assert_eq!("#00ff7F".parse::<Rgb>().unwrap(), Rgb::new(0, 255, 127));
    assert_eq!("00ff7f".parse::<Rgb>().unwrap(), Rgb::new(0, 255, 127));

    for bad in ["", "fff", "00ff7", "00ff7fa", "gg0000"] {
        assert!(bad.parse::<Rgb>().is_err(), "{bad}");
    }
}

#[test]
fn editing_dpi_keeps_colors_and_a_valid_active_stage() {
    let stage = |dpi, color: &str| DpiStage {
        dpi: Dpi26k::try_from(dpi).unwrap(),
        color: color.parse().unwrap(),
    };

    let list = vec![
        stage(400, "FFA40D"),
        stage(800, "26B4FF"),
        stage(1600, "FF2626"),
        stage(3200, "18B30A"),
    ];

    let stages = DpiStages::new(list, 3).unwrap();

    let fewer = stages.edited(Some(&[400, 800]), None, None).unwrap();
    assert_eq!(fewer.active_stage(), 2);
    assert_eq!(fewer.stages()[1].color, stages.stages()[1].color);

    let more = stages.edited(Some(&[400, 800, 1600, 3200, 6400]), None, None).unwrap();
    assert_eq!(more.stages()[4].color, Rgb::WHITE);
    assert!(stages.edited(None, Some(&[Rgb::WHITE]), None).is_err());
    assert!(stages.edited(None, None, Some(5)).is_err());
}

#[test]
fn numbers_from_the_command_line_are_checked_by_the_type() {
    assert_eq!("500".parse::<PollingRate>().unwrap(), PollingRate::Hz500);
    assert!("2000".parse::<PollingRate>().is_err());
    assert!("fast".parse::<PollingRate>().is_err());
    assert_eq!("2".parse::<LiftOff>().unwrap(), LiftOff::Mm2);
}
