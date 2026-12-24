use anyhow::Result;

use super::Out;
use crate::cli::DPIArgs;
use crate::cli::LEDArgs;
use crate::cli::MouseCommand;
use crate::cli::PerfArgs;
use crate::firmware;
use crate::types::Debounce;
use crate::types::EditStages;
use crate::types::Effect;
use crate::types::LEDColors;
use crate::types::LiftOff;
use crate::types::Percent;
use crate::types::PollingRate;
use crate::types::ProfileSlot;
use crate::types::SleepTimer;

// points at wherever the mouse keeps each setting
// None means it doesn't have it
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

// what a command changed
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Performance,
    Lighting,
    Brightness,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Performance, Self::Lighting, Self::Brightness];
}

// what each protocol has to provide
pub trait Mouse {
    fn active_profile(&self) -> ProfileSlot;
    fn set_active_profile(&mut self, slot: ProfileSlot);
    fn profile_mut(&mut self, slot: ProfileSlot) -> ProfileMut<'_>;

    fn send(&self, out: &Out, slot: ProfileSlot, parts: &[Part]) -> Result<()>;
    fn switch(&self, out: &Out, slot: ProfileSlot) -> Result<()>;

    // ends on the active profile
    fn apply(&self, out: &Out, slots: &[ProfileSlot]) -> Result<()> {
        for &slot in slots {
            self.send(out, slot, &Part::ALL)?;
        }

        self.switch(out, self.active_profile())
    }

    // of the mouse over usb, of the dongle otherwise
    fn firmware(&self, out: &Out) -> Result<Option<String>>;
    fn status(&self, out: &Out) -> Result<()>;
    fn watch(&self, out: &Out, seconds: Option<u64>) -> Result<()>;
}

// edit the saved settings, then send what changed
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
            edit_perf(&mut mouse.profile_mut(slot), args, out)?;
            mouse.send(out, slot, &[Part::Performance])
        }
        MouseCommand::LED(args) => {
            let parts = edit_led(&mut mouse.profile_mut(slot), args)?;
            mouse.send(out, slot, parts)
        }
        MouseCommand::Firmware => firmware::check(out, mouse.firmware(out)?.as_deref()),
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

// nothing is sent or saved after an error
fn edit_perf(profile: &mut ProfileMut<'_>, args: &PerfArgs, out: &Out) -> Result<()> {
    set(profile.polling_rate, args.polling);
    set(profile.debounce, args.debounce);

    let motion_sync = args.motion_sync.map(bool::from);
    set_optional(profile.lift_off.as_deref_mut(), args.lod, "lift-off setting", out)?;
    set_optional(profile.motion_sync.as_deref_mut(), motion_sync, "motion sync", out)?;
    set_optional(
        profile.sleep_timer.as_deref_mut(),
        args.sleep,
        "sleep timer setting",
        out,
    )
}

// brightness is only sent when asked for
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

fn set_optional<T>(field: Option<&mut T>, value: Option<T>, what: &str, out: &Out) -> Result<()> {
    match (field, value) {
        (_, None) => Ok(()),
        (Some(field), Some(value)) => {
            *field = value;
            Ok(())
        }
        (None, Some(_)) => Err(out.unsupported(what)),
    }
}

#[cfg(test)]
#[path = "../../tests/mouse.rs"]
mod tests;
