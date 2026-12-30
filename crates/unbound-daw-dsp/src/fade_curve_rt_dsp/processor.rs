use super::crossfade::{CrossfadeParams, eval_crossfade_pair_unchecked, validate_crossfade_params};
use super::curve::FadeDspError;

pub fn render_crossfade_into(
    outgoing: &[f32],
    incoming: &[f32],
    out: &mut [f32],
    params: CrossfadeParams,
) -> Result<(), FadeDspError> {
    validate_crossfade_params(&params)?;
    let len = outgoing.len();
    if len == 0 {
        return Err(FadeDspError::ZeroLength);
    }
    if incoming.len() != len || out.len() != len {
        return Err(FadeDspError::BufferLengthMismatch);
    }

    if len == 1 {
        let (out_gain, in_gain) = eval_crossfade_pair_unchecked(params, 0.5);
        for ((dst, &s_out), &s_in) in out.iter_mut().zip(outgoing.iter()).zip(incoming.iter()) {
            *dst = s_out * out_gain + s_in * in_gain;
        }
        return Ok(());
    }

    let inv_last = 1.0_f32 / (len - 1) as f32;
    for (idx, ((dst, &s_out), &s_in)) in out
        .iter_mut()
        .zip(outgoing.iter())
        .zip(incoming.iter())
        .enumerate()
    {
        let progress = idx as f32 * inv_last;
        let (out_gain, in_gain) = eval_crossfade_pair_unchecked(params, progress);
        *dst = s_out * out_gain + s_in * in_gain;
    }

    Ok(())
}

pub fn render_crossfade_stereo_into(
    outgoing_l: &[f32],
    outgoing_r: &[f32],
    incoming_l: &[f32],
    incoming_r: &[f32],
    out_l: &mut [f32],
    out_r: &mut [f32],
    params: CrossfadeParams,
) -> Result<(), FadeDspError> {
    validate_crossfade_params(&params)?;
    let len = outgoing_l.len();
    if len == 0 {
        return Err(FadeDspError::ZeroLength);
    }
    if outgoing_r.len() != len
        || incoming_l.len() != len
        || incoming_r.len() != len
        || out_l.len() != len
        || out_r.len() != len
    {
        return Err(FadeDspError::BufferLengthMismatch);
    }

    if len == 1 {
        let (out_gain, in_gain) = eval_crossfade_pair_unchecked(params, 0.5);
        for (((dst_l, dst_r), (&s_out_l, &s_out_r)), (&s_in_l, &s_in_r)) in out_l
            .iter_mut()
            .zip(out_r.iter_mut())
            .zip(outgoing_l.iter().zip(outgoing_r.iter()))
            .zip(incoming_l.iter().zip(incoming_r.iter()))
        {
            *dst_l = s_out_l * out_gain + s_in_l * in_gain;
            *dst_r = s_out_r * out_gain + s_in_r * in_gain;
        }
        return Ok(());
    }

    let inv_last = 1.0_f32 / (len - 1) as f32;
    for (idx, (((dst_l, dst_r), (&s_out_l, &s_out_r)), (&s_in_l, &s_in_r))) in out_l
        .iter_mut()
        .zip(out_r.iter_mut())
        .zip(outgoing_l.iter().zip(outgoing_r.iter()))
        .zip(incoming_l.iter().zip(incoming_r.iter()))
        .enumerate()
    {
        let progress = idx as f32 * inv_last;
        let (out_gain, in_gain) = eval_crossfade_pair_unchecked(params, progress);
        *dst_l = s_out_l * out_gain + s_in_l * in_gain;
        *dst_r = s_out_r * out_gain + s_in_r * in_gain;
    }

    Ok(())
}
