use serde::{Deserialize, Serialize};

use crate::timebase::{PPQ, Tick, TimeSignature};

use super::error::SessionLauncherModelError;

pub const DEFAULT_LEGATO_CROSSFADE_SAMPLES: u32 = 240;
pub const MIN_LEGATO_CROSSFADE_SAMPLES: u32 = 64;
pub const MAX_LEGATO_CROSSFADE_SAMPLES: u32 = 2400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchQuantizeGrid {
    None,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
    Global,
}

impl LaunchQuantizeGrid {
    pub const ALL: [Self; 10] = [
        Self::None,
        Self::Sixteenth,
        Self::Eighth,
        Self::Quarter,
        Self::Half,
        Self::Bar1,
        Self::Bar2,
        Self::Bar4,
        Self::Bar8,
        Self::Global,
    ];

    pub fn resolve(self, global: Self) -> Result<Self, SessionLauncherModelError> {
        if global == Self::Global {
            return Err(SessionLauncherModelError::InvalidGlobalQuantize);
        }
        match self {
            Self::Global => Ok(global),
            other => Ok(other),
        }
    }

    pub fn step_ticks(
        self,
        time_signature: TimeSignature,
        global: Self,
    ) -> Result<u64, SessionLauncherModelError> {
        let effective = self.resolve(global)?;
        let ticks_per_bar = time_signature.ticks_per_bar();
        let ticks = match effective {
            Self::None => 0,
            Self::Sixteenth => PPQ / 4,
            Self::Eighth => PPQ / 2,
            Self::Quarter => PPQ,
            Self::Half => PPQ
                .checked_mul(2)
                .ok_or(SessionLauncherModelError::TickOverflow)?,
            Self::Bar1 => ticks_per_bar,
            Self::Bar2 => ticks_per_bar
                .checked_mul(2)
                .ok_or(SessionLauncherModelError::TickOverflow)?,
            Self::Bar4 => ticks_per_bar
                .checked_mul(4)
                .ok_or(SessionLauncherModelError::TickOverflow)?,
            Self::Bar8 => ticks_per_bar
                .checked_mul(8)
                .ok_or(SessionLauncherModelError::TickOverflow)?,
            Self::Global => return Err(SessionLauncherModelError::InvalidGlobalQuantize),
        };
        Ok(ticks)
    }

    pub fn next_launch_tick(
        self,
        now_tick: Tick,
        time_signature: TimeSignature,
        global: Self,
    ) -> Result<Tick, SessionLauncherModelError> {
        let step = self.step_ticks(time_signature, global)?;
        next_quantized_tick(now_tick, step)
    }
}

pub fn next_quantized_tick(
    now_tick: Tick,
    quantize_ticks: u64,
) -> Result<Tick, SessionLauncherModelError> {
    let Some(bucket) = now_tick.get().checked_div(quantize_ticks) else {
        return Ok(now_tick);
    };
    let next_bucket = bucket
        .checked_add(1)
        .ok_or(SessionLauncherModelError::TickOverflow)?;
    let target = next_bucket
        .checked_mul(quantize_ticks)
        .ok_or(SessionLauncherModelError::TickOverflow)?;
    Ok(Tick::new(target))
}

pub fn quantize_countdown_ticks(now_tick: Tick, launch_tick: Tick) -> u64 {
    launch_tick.get().saturating_sub(now_tick.get())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegatoPolicy {
    pub enabled: bool,
    pub crossfade_samples: u32,
}

impl Default for LegatoPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            crossfade_samples: DEFAULT_LEGATO_CROSSFADE_SAMPLES,
        }
    }
}

impl LegatoPolicy {
    pub const fn new(enabled: bool, crossfade_samples: u32) -> Self {
        Self {
            enabled,
            crossfade_samples,
        }
    }

    pub fn validate(&self) -> Result<(), SessionLauncherModelError> {
        if self.crossfade_samples < MIN_LEGATO_CROSSFADE_SAMPLES
            || self.crossfade_samples > MAX_LEGATO_CROSSFADE_SAMPLES
        {
            return Err(SessionLauncherModelError::InvalidLegatoCrossfadeSamples {
                samples: self.crossfade_samples,
                min: MIN_LEGATO_CROSSFADE_SAMPLES,
                max: MAX_LEGATO_CROSSFADE_SAMPLES,
            });
        }
        Ok(())
    }
}

pub fn compute_legato_phase_offset(
    source_offset: u64,
    source_loop_length: u64,
    target_loop_start: u64,
    target_loop_length: u64,
) -> Result<u64, SessionLauncherModelError> {
    if source_loop_length == 0 || target_loop_length == 0 {
        return Err(SessionLauncherModelError::ZeroLoopLength);
    }
    let aligned_delta = source_offset % target_loop_length;
    target_loop_start
        .checked_add(aligned_delta)
        .ok_or(SessionLauncherModelError::TickOverflow)
}
