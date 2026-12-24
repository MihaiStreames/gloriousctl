use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

impl fmt::Display for Battery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let charging = if self.charging { " (charging)" } else { "" };
        write!(f, "battery {}%{charging}", self.percent)
    }
}
