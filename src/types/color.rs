use std::fmt;
use std::str::FromStr;

use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RGB {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RGB {
    pub const RED: Self = Self::new(255, 0, 0);
    pub const WHITE: Self = Self::new(255, 255, 255);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn bytes(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }
}

impl FromStr for RGB {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let hex = text.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.chars().all(|digit| digit.is_ascii_hexdigit()) {
            return Err(format!("invalid color '{text}', expected RRGGBB hex"));
        }

        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or_default();

        Ok(Self::new(byte(0), byte(2), byte(4)))
    }
}

impl TryFrom<String> for RGB {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.parse()
    }
}

impl From<RGB> for String {
    fn from(color: RGB) -> Self {
        color.to_string()
    }
}

impl fmt::Display for RGB {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<RGB>", into = "Vec<RGB>")]
pub struct LEDColors(Vec<RGB>);

impl LEDColors {
    pub const MAX: usize = 6;

    pub fn one(color: RGB) -> Self {
        Self(vec![color])
    }

    pub fn as_slice(&self) -> &[RGB] {
        &self.0
    }
}

impl TryFrom<Vec<RGB>> for LEDColors {
    type Error = String;

    fn try_from(colors: Vec<RGB>) -> Result<Self, String> {
        if colors.len() > Self::MAX {
            return Err(format!("at most {} LED colors, got {}", Self::MAX, colors.len()));
        }

        Ok(Self(colors))
    }
}

impl From<LEDColors> for Vec<RGB> {
    fn from(colors: LEDColors) -> Self {
        colors.0
    }
}
