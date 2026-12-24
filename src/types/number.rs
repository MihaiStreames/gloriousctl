use std::str::FromStr;

use serde::Deserialize;
use serde::Serialize;

macro_rules! bounded_u8 {
    ($name:ident, $min:literal, $max:literal, $what:literal) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(try_from = "u8", into = "u8")]
        pub struct $name(u8);

        impl $name {
            pub const MAX: u8 = $max;
            pub const MIN: u8 = $min;

            pub const fn get(self) -> u8 {
                self.0
            }
        }

        impl TryFrom<u8> for $name {
            type Error = String;

            fn try_from(value: u8) -> Result<Self, String> {
                if (Self::MIN..=Self::MAX).contains(&value) {
                    Ok(Self(value))
                } else {
                    Err(format!(
                        "{} must be {}-{}, got {value}",
                        $what,
                        Self::MIN,
                        Self::MAX
                    ))
                }
            }
        }

        impl From<$name> for u8 {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl FromStr for $name {
            type Err = String;

            fn from_str(text: &str) -> Result<Self, String> {
                super::parse_number::<u8, _>(text, $what)
            }
        }
    };
}

bounded_u8!(Percent, 0, 100, "percentage");
bounded_u8!(Debounce, 0, 16, "debounce (ms)");
bounded_u8!(SleepTimer, 0, 15, "sleep timer (minutes, 0 = off)");
bounded_u8!(ProfileSlot, 1, 3, "profile");

impl ProfileSlot {
    pub const fn index(self) -> usize {
        self.0 as usize - 1
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (Self::MIN..=Self::MAX).map(Self)
    }
}

impl Default for ProfileSlot {
    fn default() -> Self {
        Self(Self::MIN)
    }
}
