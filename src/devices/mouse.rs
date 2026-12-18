use anyhow::Result;

use super::Out;
use crate::cli::DPIArgs;
use crate::cli::LEDArgs;
use crate::cli::MouseCommand;
use crate::cli::PerfArgs;
use crate::hid::IDs;
use crate::types::Debounce;
use crate::types::EditStages;
use crate::types::Effect;
use crate::types::LEDColors;
use crate::types::LiftOff;
use crate::types::Percent;
use crate::types::PollingRate;
use crate::types::ProfileSlot;
use crate::types::SleepTimer;

// one profile's settings as the commands see them. each mouse points these at wherever it keeps them: a setting can
// live in the profile or once for the whole mouse, and None means the mouse has no such setting
pub struct ProfileMut<'a> {
    pub dpi: &'a mut dyn EditStages,
    pub polling_rate: &'a mut PollingRate,
    pub debounce: &'a mut Debounce,
    pub lift_off: Option<&'a mut LiftOff>,
    pub motion_sync: Option<&'a mut bool>,
    pub sleep_timer: Option<&'a mut SleepTimer>,
    pub effect: &'a mut Effect,
    pub colors: &'a mut LEDColors,
    pub speed: &'a mut Percent,
    pub brightness: &'a mut Percent,
    pub wireless_brightness: &'a mut Option<Percent>,
}

// what a command changed, so the mouse can send it; a mouse may cover several parts with one packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    // dpi stages and the sensor settings
    Performance,
    Lighting,
    Brightness,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Performance, Self::Lighting, Self::Brightness];
}

// a supported mouse: its saved settings, and how they reach it
pub trait Mouse: Default {
    const NAME: &'static str;
    const IDS: IDs;

    fn active_profile(&self) -> ProfileSlot;
    fn set_active_profile(&mut self, slot: ProfileSlot);
    fn profile_mut(&mut self, slot: ProfileSlot) -> ProfileMut<'_>;

    // sends the saved settings behind these parts of one profile
    fn send(&self, out: &Out, slot: ProfileSlot, parts: &[Part]) -> Result<()>;

    // makes a profile the active one
    fn switch(&self, out: &Out, slot: ProfileSlot) -> Result<()>;

    // sends every part of these profiles, then switches back to the active one
    fn apply(&self, out: &Out, slots: &[ProfileSlot]) -> Result<()> {
        for &slot in slots {
            self.send(out, slot, &Part::ALL)?;
        }

        self.switch(out, self.active_profile())
    }

    // asks the mouse for its battery level and the like
    fn status(&self, _out: &Out) -> Result<()> {
        Err(unsupported::<Self>("status query"))
    }

    // prints what the mouse sends on its own
    fn watch(&self, _out: &Out, _seconds: Option<u64>) -> Result<()> {
        Err(unsupported::<Self>("messages of its own to watch"))
    }
}

pub fn unsupported<M: Mouse>(what: &str) -> anyhow::Error {
    anyhow::anyhow!("the {} has no {what}", M::NAME)
}

// every command, the same for every mouse: edit the saved settings, then send what changed
pub fn run<M: Mouse>(mouse: &mut M, cmd: &MouseCommand, out: &Out, profile: Option<ProfileSlot>) -> Result<()> {
    let slot = profile.unwrap_or_else(|| mouse.active_profile());

    match cmd {
        MouseCommand::Apply => {
            let slots: Vec<ProfileSlot> = profile.map_or_else(|| ProfileSlot::all().collect(), |slot| vec![slot]);
            mouse.apply(out, &slots)
        }
        MouseCommand::Switch { slot } => {
            mouse.switch(out, *slot)?;
            mouse.set_active_profile(*slot);
            Ok(())
        }
        MouseCommand::DPI(args) => {
            edit_dpi(&mut mouse.profile_mut(slot), args)?;
            mouse.send(out, slot, &[Part::Performance])
        }
        MouseCommand::Perf(args) => {
            edit_perf::<M>(&mut mouse.profile_mut(slot), args)?;
            mouse.send(out, slot, &[Part::Performance])
        }
        MouseCommand::LED(args) => {
            let parts = edit_led(&mut mouse.profile_mut(slot), args)?;
            mouse.send(out, slot, parts)
        }
        MouseCommand::Status => mouse.status(out),
        MouseCommand::Watch { seconds } => mouse.watch(out, *seconds),
    }
}

fn edit_dpi(profile: &mut ProfileMut<'_>, args: &DPIArgs) -> Result<()> {
    profile
        .dpi
        .edit(args.stages.as_deref(), args.colors.as_deref(), args.active)
        .map_err(anyhow::Error::msg)
}

// nothing is sent or saved after an error, so an edit that fails halfway leaves no trace
fn edit_perf<M: Mouse>(profile: &mut ProfileMut<'_>, args: &PerfArgs) -> Result<()> {
    set(profile.polling_rate, args.polling);
    set(profile.debounce, args.debounce);
    set_optional::<M, _>(profile.lift_off.as_deref_mut(), args.lod, "lift-off setting")?;
    set_optional::<M, _>(
        profile.motion_sync.as_deref_mut(),
        args.motion_sync.map(bool::from),
        "motion sync",
    )?;
    set_optional::<M, _>(profile.sleep_timer.as_deref_mut(), args.sleep, "sleep timer setting")?;
    Ok(())
}

// the lighting is always sent, the brightness only when asked for
fn edit_led(profile: &mut ProfileMut<'_>, args: &LEDArgs) -> Result<&'static [Part]> {
    if let Some(colors) = &args.colors {
        *profile.colors = LEDColors::try_from(colors.clone()).map_err(anyhow::Error::msg)?;
    }

    set(profile.effect, args.effect);
    set(profile.speed, args.speed);

    if args.brightness.is_none() && args.wireless_brightness.is_none() && !args.same_brightness {
        return Ok(&[Part::Lighting]);
    }

    set(profile.brightness, args.brightness);
    *profile.wireless_brightness = args.wireless_change(*profile.wireless_brightness);

    Ok(&[Part::Lighting, Part::Brightness])
}

fn set<T>(field: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *field = value;
    }
}

fn set_optional<M: Mouse, T>(field: Option<&mut T>, value: Option<T>, what: &str) -> Result<()> {
    match (field, value) {
        (_, None) => Ok(()),
        (Some(field), Some(value)) => {
            *field = value;
            Ok(())
        }
        (None, Some(_)) => Err(unsupported::<M>(what)),
    }
}

#[cfg(test)]
#[path = "../../tests/mouse.rs"]
mod tests;
