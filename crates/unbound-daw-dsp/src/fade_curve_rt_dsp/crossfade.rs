use super::curve::{FadeCurveSpec, FadeDspError, FadeEvaluator};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeParams {
    pub outgoing_curve: FadeCurveSpec,
    pub incoming_curve: FadeCurveSpec,
    pub symmetry: f32,
    pub gain_trim: f32,
}

impl CrossfadeParams {
    pub const fn new(
        outgoing_curve: FadeCurveSpec,
        incoming_curve: FadeCurveSpec,
        symmetry: f32,
        gain_trim: f32,
    ) -> Self {
        Self {
            outgoing_curve,
            incoming_curve,
            symmetry,
            gain_trim,
        }
    }

    pub const fn equal_power() -> Self {
        Self {
            outgoing_curve: FadeCurveSpec::equal_power(),
            incoming_curve: FadeCurveSpec::equal_power(),
            symmetry: 0.0,
            gain_trim: 1.0,
        }
    }
}

pub(crate) fn validate_crossfade_params(params: &CrossfadeParams) -> Result<(), FadeDspError> {
    if !params.symmetry.is_finite()
        || !params.gain_trim.is_finite()
        || !params.outgoing_curve.tension.is_finite()
        || !params.incoming_curve.tension.is_finite()
    {
        return Err(FadeDspError::NonFiniteParameter);
    }
    Ok(())
}

pub(crate) fn eval_crossfade_pair_unchecked(params: CrossfadeParams, progress: f32) -> (f32, f32) {
    let t = progress.clamp(0.0, 1.0);
    let warped_t = if params.symmetry == 0.0 {
        t
    } else if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        let s = params.symmetry.clamp(-1.0, 1.0);
        let exponent = 2.0_f32.powf(s);
        t.powf(exponent)
    };

    let out_eval = FadeEvaluator::new(params.outgoing_curve);
    let in_eval = FadeEvaluator::new(params.incoming_curve);
    let out_gain = out_eval.gain_at(1.0 - warped_t) * params.gain_trim;
    let in_gain = in_eval.gain_at(warped_t) * params.gain_trim;
    (out_gain, in_gain)
}

pub fn eval_crossfade_pair(
    params: CrossfadeParams,
    progress: f32,
) -> Result<(f32, f32), FadeDspError> {
    validate_crossfade_params(&params)?;
    if !progress.is_finite() {
        return Err(FadeDspError::NonFiniteParameter);
    }
    Ok(eval_crossfade_pair_unchecked(params, progress))
}

pub fn compute_equal_power_deviation_db(
    params: CrossfadeParams,
    steps: usize,
) -> Result<f32, FadeDspError> {
    validate_crossfade_params(&params)?;
    if steps == 0 {
        return Err(FadeDspError::ZeroLength);
    }

    let mut max_dev_db = 0.0_f32;
    let inv_steps = 1.0_f32 / steps as f32;

    for step in 0..=steps {
        let progress = if steps == 1 {
            0.5
        } else {
            step as f32 * inv_steps
        };
        let (out_gain, in_gain) = eval_crossfade_pair_unchecked(params, progress);
        let energy = out_gain * out_gain + in_gain * in_gain;
        let dev_db = if energy <= 1.0e-12_f32 {
            120.0_f32
        } else {
            (10.0_f32 * energy.log10()).abs()
        };
        if dev_db > max_dev_db {
            max_dev_db = dev_db;
        }
    }

    Ok(max_dev_db)
}
