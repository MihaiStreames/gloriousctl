use std::fmt;
use std::str::FromStr;

use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const RED: Self = Self::new(255, 0, 0);
    pub const WHITE: Self = Self::new(255, 255, 255);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn bytes(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }
}

impl FromStr for Rgb {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let hex = s.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("invalid color '{s}', expected RRGGBB hex"));
        }

        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or_default();

        Ok(Self::new(byte(0), byte(2), byte(4)))
    }
}

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl From<Rgb> for String {
    fn from(c: Rgb) -> Self {
        c.to_string()
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Rgb>", into = "Vec<Rgb>")]
pub struct LedColors(Vec<Rgb>);

impl LedColors {
    pub const MAX: usize = 6;

    pub fn one(c: Rgb) -> Self {
        Self(vec![c])
    }

    pub fn as_slice(&self) -> &[Rgb] {
        &self.0
    }
}

impl TryFrom<Vec<Rgb>> for LedColors {
    type Error = String;

    fn try_from(v: Vec<Rgb>) -> Result<Self, String> {
        if v.len() > Self::MAX {
            return Err(format!("at most {} LED colors, got {}", Self::MAX, v.len()));
        }

        Ok(Self(v))
    }
}

impl From<LedColors> for Vec<Rgb> {
    fn from(v: LedColors) -> Self {
        v.0
    }
}
