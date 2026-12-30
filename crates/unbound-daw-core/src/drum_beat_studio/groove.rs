use crate::drum_beat_studio::{
    BeatGrooveTemplate, DrumBeatStudioError, GrooveId, MAX_PROBABILITY_BP, MAX_STEP_COUNT,
    ScheduledDrumHit,
};
use crate::timebase::Tick;

const MIN_VELOCITY_SCALE_BP: u16 = 1_000;
const MAX_VELOCITY_SCALE_BP: u16 = 20_000;

pub fn extract_groove_from_hits(
    name: String,
    hits: &[ScheduledDrumHit],
    grid_steps: u8,
    step_ticks: i64,
) -> Result<BeatGrooveTemplate, DrumBeatStudioError> {
    if name.trim().is_empty() {
        return Err(DrumBeatStudioError::EmptyGrooveName);
    }
    if grid_steps == 0 || grid_steps > MAX_STEP_COUNT {
        return Err(DrumBeatStudioError::InvalidGrooveGridSteps(grid_steps));
    }
    if step_ticks <= 0 {
        return Err(DrumBeatStudioError::InvalidStepTicks(step_ticks));
    }

    let slots = usize::from(grid_steps);
    let mut offset_sums = vec![0_i128; slots];
    let mut vel_sums = vec![0_u64; slots];
    let mut counts = vec![0_u64; slots];
    let mut total_vel: u64 = 0;

    let step_i128 = i128::from(step_ticks);
    let half_step = step_i128 / 2;

    for hit in hits {
        let tick_i128 = i128::from(hit.tick.get());
        let nearest_step = (tick_i128 + half_step) / step_i128;
        let grid_tick = nearest_step * step_i128;
        let raw_offset = (tick_i128 - grid_tick).clamp(-half_step, half_step);
        let slot = usize::try_from(nearest_step.rem_euclid(i128::from(grid_steps))).unwrap_or(0);
        if let (Some(o_sum), Some(v_sum), Some(cnt)) = (
            offset_sums.get_mut(slot),
            vel_sums.get_mut(slot),
            counts.get_mut(slot),
        ) {
            *o_sum += raw_offset;
            *v_sum += u64::from(hit.velocity.get());
            *cnt += 1;
            total_vel += u64::from(hit.velocity.get());
        }
    }

    let avg_vel = if hits.is_empty() {
        100_u64
    } else {
        (total_vel / (hits.len() as u64)).max(1)
    };

    let mut timing_offsets_ticks = Vec::with_capacity(slots);
    let mut velocity_scales_bp = Vec::with_capacity(slots);

    for slot in 0..slots {
        let cnt = counts.get(slot).copied().unwrap_or(0);
        if cnt == 0 {
            timing_offsets_ticks.push(0);
            velocity_scales_bp.push(MAX_PROBABILITY_BP);
        } else {
            let sum_o = offset_sums.get(slot).copied().unwrap_or(0);
            let cnt_i128 = i128::from(cnt);
            let avg_o = if sum_o >= 0 {
                (sum_o + cnt_i128 / 2) / cnt_i128
            } else {
                (sum_o - cnt_i128 / 2) / cnt_i128
            };
            let clamped_o = i32::try_from(avg_o).unwrap_or(0);
            timing_offsets_ticks.push(clamped_o);

            let sum_v = vel_sums.get(slot).copied().unwrap_or(0);
            let slot_avg_vel = (sum_v + cnt / 2) / cnt;
            let scale_u64 = (slot_avg_vel.saturating_mul(u64::from(MAX_PROBABILITY_BP))
                + avg_vel / 2)
                / avg_vel;
            let scale = u16::try_from(scale_u64)
                .unwrap_or(MAX_VELOCITY_SCALE_BP)
                .clamp(MIN_VELOCITY_SCALE_BP, MAX_VELOCITY_SCALE_BP);
            velocity_scales_bp.push(scale);
        }
    }

    Ok(BeatGrooveTemplate {
        id: GrooveId(0),
        name,
        grid_steps,
        timing_offsets_ticks,
        velocity_scales_bp,
        timing_amount_bp: MAX_PROBABILITY_BP,
        velocity_amount_bp: MAX_PROBABILITY_BP,
    })
}

pub fn apply_groove_to_hit(
    base_tick: Tick,
    base_velocity: u8,
    step_index: usize,
    groove: &BeatGrooveTemplate,
) -> (Tick, u8) {
    let clamped_vel = base_velocity.clamp(1, 127);
    if groove.grid_steps == 0
        || groove.timing_offsets_ticks.is_empty()
        || groove.velocity_scales_bp.is_empty()
    {
        return (base_tick, clamped_vel);
    }

    let slot = step_index % usize::from(groove.grid_steps);
    let raw_offset = groove.timing_offsets_ticks.get(slot).copied().unwrap_or(0);
    let timing_amt = i64::from(groove.timing_amount_bp.min(MAX_PROBABILITY_BP));
    let scaled_num = i64::from(raw_offset) * timing_amt;
    let scaled_offset = if scaled_num >= 0 {
        (scaled_num + 5_000) / 10_000
    } else {
        (scaled_num - 5_000) / 10_000
    };

    let adjusted_tick_i128 = (i128::from(base_tick.get()) + i128::from(scaled_offset)).max(0);
    let adjusted_tick = u64::try_from(adjusted_tick_i128).unwrap_or(u64::MAX);

    let raw_scale = groove
        .velocity_scales_bp
        .get(slot)
        .copied()
        .unwrap_or(MAX_PROBABILITY_BP);
    let vel_amt = i64::from(groove.velocity_amount_bp.min(MAX_PROBABILITY_BP));
    let delta_scale = i64::from(raw_scale) - i64::from(MAX_PROBABILITY_BP);
    let effective_scale = i64::from(MAX_PROBABILITY_BP) + (delta_scale * vel_amt) / 10_000;
    let adjusted_vel_i64 = ((i64::from(clamped_vel) * effective_scale) + 5_000) / 10_000;
    let adjusted_vel = u8::try_from(adjusted_vel_i64.clamp(1, 127)).unwrap_or(clamped_vel);

    (Tick::new(adjusted_tick), adjusted_vel)
}
