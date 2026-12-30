use crate::binaural_hrtf_dsp::error::{BinauralHrtfError, sanitize_sample};
use crate::smoother::flush_denormal;

pub const CHANNELS_STEREO_20: usize = 2;
pub const CHANNELS_SURROUND_51: usize = 6;
pub const CHANNELS_ATMOS_714: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLayoutKind {
    Stereo20,
    Surround51,
    Atmos714,
}

impl ChannelLayoutKind {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => CHANNELS_STEREO_20,
            Self::Surround51 => CHANNELS_SURROUND_51,
            Self::Atmos714 => CHANNELS_ATMOS_714,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownmixMode {
    Bypass,
    Atmos714To51,
    Atmos714To20,
    Surround51To20,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DownmixConfig {
    pub mode: DownmixMode,
    pub include_lfe: bool,
    pub lfe_downmix_gain_db: f64,
    pub center_gain_db: f64,
    pub surround_gain_db: f64,
    pub height_gain_db: f64,
    pub safe_normalize: bool,
}

impl Default for DownmixConfig {
    fn default() -> Self {
        Self {
            mode: DownmixMode::Atmos714To20,
            include_lfe: false,
            lfe_downmix_gain_db: -3.0,
            center_gain_db: -3.0,
            surround_gain_db: -3.0,
            height_gain_db: -3.0,
            safe_normalize: true,
        }
    }
}

impl DownmixConfig {
    pub fn validate(&self) -> Result<(), BinauralHrtfError> {
        for value in [
            self.lfe_downmix_gain_db,
            self.center_gain_db,
            self.surround_gain_db,
            self.height_gain_db,
        ] {
            if !value.is_finite() || !(-24.0..=6.0).contains(&value) {
                return Err(BinauralHrtfError::InvalidDownmixGainDb { value });
            }
        }
        Ok(())
    }

    #[inline]
    fn db_to_linear(db: f64) -> f64 {
        10.0_f64.powf(db * 0.05)
    }

    #[inline]
    fn center_gain(&self) -> f64 {
        Self::db_to_linear(self.center_gain_db)
    }

    #[inline]
    fn surround_gain(&self) -> f64 {
        Self::db_to_linear(self.surround_gain_db)
    }

    #[inline]
    fn height_gain(&self) -> f64 {
        Self::db_to_linear(self.height_gain_db)
    }

    #[inline]
    fn lfe_gain(&self) -> f64 {
        if self.include_lfe {
            Self::db_to_linear(self.lfe_downmix_gain_db)
        } else {
            0.0
        }
    }
}

#[inline]
pub fn downmix_714_to_51(
    input: &[f64; CHANNELS_ATMOS_714],
    config: &DownmixConfig,
) -> [f64; CHANNELS_SURROUND_51] {
    let l = sanitize_sample(input[0]);
    let r = sanitize_sample(input[1]);
    let c = sanitize_sample(input[2]);
    let lfe = sanitize_sample(input[3]);
    let lss = sanitize_sample(input[4]);
    let rss = sanitize_sample(input[5]);
    let lrs = sanitize_sample(input[6]);
    let rrs = sanitize_sample(input[7]);
    let ltf = sanitize_sample(input[8]);
    let rtf = sanitize_sample(input[9]);
    let ltr = sanitize_sample(input[10]);
    let rtr = sanitize_sample(input[11]);

    let h = config.height_gain();
    let rear_w = std::f64::consts::FRAC_1_SQRT_2;

    let front_scale = if config.safe_normalize {
        1.0 / (1.0 + h).max(1.0)
    } else {
        1.0
    };
    let surround_scale = if config.safe_normalize {
        1.0 / (1.0 + rear_w + h).max(1.0)
    } else {
        1.0
    };

    let out_l = (l + h * ltf) * front_scale;
    let out_r = (r + h * rtf) * front_scale;
    let out_ls = (lss + rear_w * lrs + h * ltr) * surround_scale;
    let out_rs = (rss + rear_w * rrs + h * rtr) * surround_scale;

    [
        flush_denormal(out_l),
        flush_denormal(out_r),
        flush_denormal(c),
        flush_denormal(lfe),
        flush_denormal(out_ls),
        flush_denormal(out_rs),
    ]
}

#[inline]
pub fn downmix_51_to_20(
    input: &[f64; CHANNELS_SURROUND_51],
    config: &DownmixConfig,
) -> [f64; CHANNELS_STEREO_20] {
    let l = sanitize_sample(input[0]);
    let r = sanitize_sample(input[1]);
    let c = sanitize_sample(input[2]);
    let lfe = sanitize_sample(input[3]);
    let ls = sanitize_sample(input[4]);
    let rs = sanitize_sample(input[5]);

    let cg = config.center_gain();
    let sg = config.surround_gain();
    let lg = config.lfe_gain();

    let norm = if config.safe_normalize {
        1.0 / (1.0 + cg + sg + lg).max(1.0)
    } else {
        1.0
    };

    let out_l = (l + cg * c + sg * ls + lg * lfe) * norm;
    let out_r = (r + cg * c + sg * rs + lg * lfe) * norm;

    [flush_denormal(out_l), flush_denormal(out_r)]
}

#[inline]
pub fn downmix_714_to_20(
    input: &[f64; CHANNELS_ATMOS_714],
    config: &DownmixConfig,
) -> [f64; CHANNELS_STEREO_20] {
    let mid_51 = downmix_714_to_51(input, config);
    downmix_51_to_20(&mid_51, config)
}

pub fn downmix_714_block_to_20(
    input: &[[f64; CHANNELS_ATMOS_714]],
    config: &DownmixConfig,
    out_left: &mut [f64],
    out_right: &mut [f64],
) -> Result<(), BinauralHrtfError> {
    config.validate()?;
    if out_left.len() != input.len() {
        return Err(BinauralHrtfError::InvalidBufferLength {
            expected: input.len(),
            actual: out_left.len(),
        });
    }
    if out_right.len() != input.len() {
        return Err(BinauralHrtfError::InvalidBufferLength {
            expected: input.len(),
            actual: out_right.len(),
        });
    }

    for (idx, frame) in input.iter().enumerate() {
        let [l, r] = downmix_714_to_20(frame, config);
        out_left[idx] = l;
        out_right[idx] = r;
    }
    Ok(())
}
