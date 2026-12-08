use serde::Deserialize;
use serde::Serialize;

use super::Rgb;

// MAX is the sensor's limit, so each mouse gets its own dpi type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Dpi<const MAX: u32>(u16);

impl<const MAX: u32> Dpi<MAX> {
    pub const MIN: u32 = 100;
    pub const STEP: u32 = 50;

    pub const fn value(self) -> u16 {
        self.0
    }
}

impl<const MAX: u32> TryFrom<u32> for Dpi<MAX> {
    type Error = String;

    fn try_from(v: u32) -> Result<Self, String> {
        if (Self::MIN..=MAX).contains(&v) && v.is_multiple_of(Self::STEP) {
            Ok(Self(v as u16))
        } else {
            Err(format!(
                "DPI must be {}-{MAX} in steps of {}, got {v}",
                Self::MIN,
                Self::STEP
            ))
        }
    }
}

impl<const MAX: u32> From<Dpi<MAX>> for u32 {
    fn from(v: Dpi<MAX>) -> Self {
        Self::from(v.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiStage<const MAX: u32> {
    pub dpi: Dpi<MAX>,
    pub color: Rgb,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawDpiStages<MAX>", into = "RawDpiStages<MAX>")]
pub struct DpiStages<const MAX: u32> {
    stages: Vec<DpiStage<MAX>>,
    active: usize,
}

#[derive(Serialize, Deserialize)]
struct RawDpiStages<const MAX: u32> {
    active_stage: u8,
    dpi_stages: Vec<DpiStage<MAX>>,
}

impl<const MAX: u32> DpiStages<MAX> {
    pub const MAX_STAGES: usize = 6;

    pub fn new(stages: Vec<DpiStage<MAX>>, active_stage: u8) -> Result<Self, String> {
        let n = stages.len();
        if n == 0 || n > Self::MAX_STAGES {
            return Err(format!("need 1-{} DPI stages, got {n}", Self::MAX_STAGES));
        }

        if active_stage == 0 || usize::from(active_stage) > n {
            return Err(format!("active stage must be 1-{n}, got {active_stage}"));
        }

        Ok(Self {
            stages,
            active: usize::from(active_stage) - 1,
        })
    }

    pub fn stages(&self) -> &[DpiStage<MAX>] {
        &self.stages
    }

    pub const fn active_index(&self) -> usize {
        self.active
    }

    pub const fn active_stage(&self) -> u8 {
        self.active as u8 + 1
    }

    // plain numbers from the command line become this mouse's dpi type here
    pub fn edited(&self, values: Option<&[u32]>, colors: Option<&[Rgb]>, active: Option<u8>) -> Result<Self, String> {
        let mut stages: Vec<DpiStage<MAX>> = match values {
            Some(values) => values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    Ok(DpiStage {
                        dpi: Dpi::try_from(*v)?,
                        color: self.stages.get(i).map_or(Rgb::WHITE, |s| s.color),
                    })
                })
                .collect::<Result<_, String>>()?,
            None => self.stages.clone(),
        };

        if let Some(colors) = colors {
            if colors.len() != stages.len() {
                return Err(format!("got {} colors for {} DPI stages", colors.len(), stages.len()));
            }

            for (s, c) in stages.iter_mut().zip(colors) {
                s.color = *c;
            }
        }

        // keep the active stage valid when stages are removed
        let active = active.unwrap_or_else(|| self.active_stage().min(stages.len() as u8));
        Self::new(stages, active)
    }
}

impl<const MAX: u32> TryFrom<RawDpiStages<MAX>> for DpiStages<MAX> {
    type Error = String;

    fn try_from(raw: RawDpiStages<MAX>) -> Result<Self, String> {
        Self::new(raw.dpi_stages, raw.active_stage)
    }
}

impl<const MAX: u32> From<DpiStages<MAX>> for RawDpiStages<MAX> {
    fn from(v: DpiStages<MAX>) -> Self {
        Self {
            active_stage: v.active_stage(),
            dpi_stages: v.stages,
        }
    }
}
