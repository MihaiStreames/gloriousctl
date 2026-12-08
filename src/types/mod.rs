mod choice;
mod color;
pub mod dpi;
mod number;

pub use choice::Effect;
pub use choice::LiftOff;
pub use choice::PollingRate;
pub use color::LedColors;
pub use color::Rgb;
pub use dpi::DpiStages;
pub use number::Debounce;
pub use number::Percent;
pub use number::ProfileSlot;
pub use number::SleepTimer;

// clap parses through FromStr: read the number, then let the type check it
fn parse_number<N, T>(s: &str, what: &str) -> Result<T, String>
where
    N: std::str::FromStr,
    T: TryFrom<N, Error = String>,
{
    let n: N = s.parse().map_err(|_| format!("{what} must be a number, got '{s}'"))?;
    T::try_from(n)
}

#[cfg(test)]
#[path = "../../tests/types.rs"]
mod tests;
