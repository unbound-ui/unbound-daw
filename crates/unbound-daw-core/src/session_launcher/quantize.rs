use crate::tempo_map::TempoMap;
use crate::timebase::{BarBeatTick, Tick};

use super::error::SessionLauncherError;
use super::types::LaunchQuantize;

pub fn resolve_launch_quantize(
    slot_quantize: LaunchQuantize,
    global_quantize: LaunchQuantize,
) -> Result<LaunchQuantize, SessionLauncherError> {
    if global_quantize == LaunchQuantize::Global {
        return Err(SessionLauncherError::InvalidGlobalQuantize);
    }
    match slot_quantize {
        LaunchQuantize::Global => Ok(global_quantize),
        concrete => Ok(concrete),
    }
}

pub fn next_quantize_boundary_tick(
    current_tick: Tick,
    quantize: LaunchQuantize,
    global_quantize: LaunchQuantize,
    tempo_map: &TempoMap,
) -> Result<Tick, SessionLauncherError> {
    let effective = resolve_launch_quantize(quantize, global_quantize)?;
    if effective == LaunchQuantize::None {
        return Ok(current_tick);
    }

    let bbt = tempo_map.tick_to_bar_beat_tick(current_tick);
    match effective {
        LaunchQuantize::None | LaunchQuantize::Global => Ok(current_tick),
        LaunchQuantize::Beat1 => {
            if bbt.tick == 0 {
                return Ok(current_tick);
            }
            let ts = tempo_map.time_signature_at(current_tick);
            let next_pos = if bbt.beat < ts.numerator() {
                BarBeatTick {
                    bar: bbt.bar,
                    beat: bbt.beat + 1,
                    tick: 0,
                }
            } else {
                let next_bar = bbt
                    .bar
                    .checked_add(1)
                    .ok_or(SessionLauncherError::TickOverflow)?;
                BarBeatTick {
                    bar: next_bar,
                    beat: 1,
                    tick: 0,
                }
            };
            tempo_map
                .bar_beat_tick_to_tick(next_pos)
                .map_err(SessionLauncherError::from)
        }
        LaunchQuantize::Bar1 => next_n_bar_boundary_tick(current_tick, bbt, 1, tempo_map),
        LaunchQuantize::Bar2 => next_n_bar_boundary_tick(current_tick, bbt, 2, tempo_map),
        LaunchQuantize::Bar4 => next_n_bar_boundary_tick(current_tick, bbt, 4, tempo_map),
    }
}

pub fn strictly_next_quantize_boundary_tick(
    current_tick: Tick,
    quantize: LaunchQuantize,
    global_quantize: LaunchQuantize,
    tempo_map: &TempoMap,
) -> Result<Tick, SessionLauncherError> {
    let effective = resolve_launch_quantize(quantize, global_quantize)?;
    if effective == LaunchQuantize::None {
        return Ok(current_tick);
    }
    let next_tick = current_tick
        .get()
        .checked_add(1)
        .ok_or(SessionLauncherError::TickOverflow)?;
    next_quantize_boundary_tick(Tick::new(next_tick), effective, global_quantize, tempo_map)
}

fn next_n_bar_boundary_tick(
    current_tick: Tick,
    bbt: BarBeatTick,
    bar_multiple: u64,
    tempo_map: &TempoMap,
) -> Result<Tick, SessionLauncherError> {
    let zero_based_bar = bbt.bar.saturating_sub(1);
    if bbt.beat == 1 && bbt.tick == 0 && zero_based_bar.is_multiple_of(bar_multiple) {
        return Ok(current_tick);
    }
    let next_zero_based = ((zero_based_bar / bar_multiple) + 1)
        .checked_mul(bar_multiple)
        .ok_or(SessionLauncherError::TickOverflow)?;
    let target_bar = next_zero_based
        .checked_add(1)
        .ok_or(SessionLauncherError::TickOverflow)?;
    tempo_map
        .bar_beat_tick_to_tick(BarBeatTick {
            bar: target_bar,
            beat: 1,
            tick: 0,
        })
        .map_err(SessionLauncherError::from)
}
