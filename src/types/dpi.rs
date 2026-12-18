use serde::Deserialize;
use serde::Serialize;

use super::RGB;

// MAX is the sensor's limit, so each mouse gets its own dpi type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct DPI<const MAX: u32>(u16);

impl<const MAX: u32> DPI<MAX> {
    pub const MIN: u32 = 100;
    pub const STEP: u32 = 50;

    pub const fn value(self) -> u16 {
        self.0
    }
}

impl<const MAX: u32> TryFrom<u32> for DPI<MAX> {
    type Error = String;

    fn try_from(value: u32) -> Result<Self, String> {
        if (Self::MIN..=MAX).contains(&value) && value.is_multiple_of(Self::STEP) {
            Ok(Self(value as u16))
        } else {
            Err(format!(
                "DPI must be {}-{MAX} in steps of {}, got {value}",
                Self::MIN,
                Self::STEP
            ))
        }
    }
}

impl<const MAX: u32> From<DPI<MAX>> for u32 {
    fn from(dpi: DPI<MAX>) -> Self {
        Self::from(dpi.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DPIStage<const MAX: u32> {
    pub dpi: DPI<MAX>,
    pub color: RGB,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawDPIStages<MAX>", into = "RawDPIStages<MAX>")]
pub struct DPIStages<const MAX: u32> {
    stages: Vec<DPIStage<MAX>>,
    active: usize,
}

impl<const MAX: u32> DPIStages<MAX> {
    pub const MAX_STAGES: usize = 6;

    pub fn new(stages: Vec<DPIStage<MAX>>, active_stage: u8) -> Result<Self, String> {
        let count = stages.len();
        if count == 0 || count > Self::MAX_STAGES {
            return Err(format!("need 1-{} DPI stages, got {count}", Self::MAX_STAGES));
        }

        if active_stage == 0 || usize::from(active_stage) > count {
            return Err(format!("active stage must be 1-{count}, got {active_stage}"));
        }

        Ok(Self {
            stages,
            active: usize::from(active_stage) - 1,
        })
    }

    pub fn stages(&self) -> &[DPIStage<MAX>] {
        &self.stages
    }

    pub const fn active_index(&self) -> usize {
        self.active
    }

    pub const fn active_stage(&self) -> u8 {
        self.active as u8 + 1
    }

    // plain numbers from the command line become this mouse's dpi type here
    pub fn edited(&self, values: Option<&[u32]>, colors: Option<&[RGB]>, active: Option<u8>) -> Result<Self, String> {
        let mut stages: Vec<DPIStage<MAX>> = match values {
            Some(values) => values
                .iter()
                .enumerate()
                .map(|(i, value)| {
                    Ok(DPIStage {
                        dpi: DPI::try_from(*value)?,
                        color: self.stages.get(i).map_or(RGB::WHITE, |stage| stage.color),
                    })
                })
                .collect::<Result<_, String>>()?,
            None => self.stages.clone(),
        };

        if let Some(colors) = colors {
            if colors.len() != stages.len() {
                return Err(format!("got {} colors for {} DPI stages", colors.len(), stages.len()));
            }

            for (stage, color) in stages.iter_mut().zip(colors) {
                stage.color = *color;
            }
        }

        // keep the active stage valid when stages are removed
        let active = active.unwrap_or_else(|| self.active_stage().min(stages.len() as u8));
        Self::new(stages, active)
    }
}

impl<const MAX: u32> TryFrom<RawDPIStages<MAX>> for DPIStages<MAX> {
    type Error = String;

    fn try_from(raw: RawDPIStages<MAX>) -> Result<Self, String> {
        Self::new(raw.dpi_stages, raw.active_stage)
    }
}

// lets the commands edit a mouse's stages without knowing its dpi limit
pub trait EditStages {
    fn edit(&mut self, values: Option<&[u32]>, colors: Option<&[RGB]>, active: Option<u8>) -> Result<(), String>;
}

impl<const MAX: u32> EditStages for DPIStages<MAX> {
    fn edit(&mut self, values: Option<&[u32]>, colors: Option<&[RGB]>, active: Option<u8>) -> Result<(), String> {
        *self = self.edited(values, colors, active)?;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct RawDPIStages<const MAX: u32> {
    active_stage: u8,
    dpi_stages: Vec<DPIStage<MAX>>,
}

impl<const MAX: u32> From<DPIStages<MAX>> for RawDPIStages<MAX> {
    fn from(dpi_stages: DPIStages<MAX>) -> Self {
        Self {
            active_stage: dpi_stages.active_stage(),
            dpi_stages: dpi_stages.stages,
        }
    }
}
