use std::str::FromStr;

use serde::Deserialize;
use serde::Serialize;

// an enum that is written as a plain number in the config and on the command line
macro_rules! numeric_enum {
    ($name:ident: $repr:ty, $what:literal, { $($variant:ident = $value:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl TryFrom<$repr> for $name {
            type Error = String;

            fn try_from(number: $repr) -> Result<Self, String> {
                match number {
                    $($value => Ok(Self::$variant),)+
                    _ => Err(format!(concat!($what, " must be one of ", $(stringify!($value), " "),+, "got {}"), number)),
                }
            }
        }

        impl From<$name> for $repr {
            fn from(choice: $name) -> Self {
                match choice {
                    $($name::$variant => $value),+
                }
            }
        }

        impl FromStr for $name {
            type Err = String;

            fn from_str(text: &str) -> Result<Self, String> {
                super::parse_number::<$repr, _>(text, $what)
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                <$repr>::from(*self).serialize(serializer)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Self::try_from(<$repr>::deserialize(deserializer)?).map_err(serde::de::Error::custom)
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Effect {
    Off,
    Glorious,
    SeamlessBreathing,
    Breathing,
    Solid,
    BreathingSingle,
    Tail,
    Rave,
    Wave,
}

impl Effect {
    // the same numbering on every glorious mouse so far
    pub const fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Glorious => 1,
            Self::SeamlessBreathing => 2,
            Self::Breathing => 3,
            Self::Solid => 4,
            Self::BreathingSingle => 5,
            Self::Tail => 6,
            Self::Rave => 7,
            Self::Wave => 8,
        }
    }
}

numeric_enum!(PollingRate: u16, "polling rate (Hz)", { Hz125 = 125, Hz250 = 250, Hz500 = 500, Hz1000 = 1000 });
numeric_enum!(LiftOff: u8, "lift-off distance (mm)", { Mm1 = 1, Mm2 = 2 });
