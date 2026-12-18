mod battery;
mod choice;
mod color;
pub mod dpi;
mod number;

pub use battery::Battery;
pub use choice::Effect;
pub use choice::LiftOff;
pub use choice::PollingRate;
pub use color::LEDColors;
pub use color::RGB;
pub use dpi::DPIStages;
pub use dpi::EditStages;
pub use number::Debounce;
pub use number::Percent;
pub use number::ProfileSlot;
pub use number::SleepTimer;

// clap parses through FromStr: read the number, then let the type check it
fn parse_number<N, T>(text: &str, what: &str) -> Result<T, String>
where
    N: std::str::FromStr,
    T: TryFrom<N, Error = String>,
{
    let number: N = text
        .parse()
        .map_err(|_| format!("{what} must be a number, got '{text}'"))?;
    T::try_from(number)
}

#[cfg(test)]
#[path = "../../tests/types.rs"]
mod tests;
