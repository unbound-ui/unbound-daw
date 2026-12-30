use std::f64::consts::PI;

pub const BANDLIMITED_MIP_LEVELS: usize = 10;
pub const BANDLIMITED_TABLE_SIZE: usize = 1024;

const MIP_MAX_HARMONICS: [usize; BANDLIMITED_MIP_LEVELS] = [511, 256, 128, 64, 32, 16, 8, 4, 2, 1];

#[derive(Clone, Debug)]
pub struct BandlimitedWavetableSet {
    pub sine_table: [f32; BANDLIMITED_TABLE_SIZE],
    pub saw_mips: [[f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS],
    pub square_mips: [[f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS],
    pub triangle_mips: [[f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS],
}

pub const fn mip_max_harmonic(mip_level: usize) -> usize {
    if mip_level >= BANDLIMITED_MIP_LEVELS {
        MIP_MAX_HARMONICS[BANDLIMITED_MIP_LEVELS - 1]
    } else {
        MIP_MAX_HARMONICS[mip_level]
    }
}

pub fn select_mip_level(freq_hz: f32, sample_rate: u32) -> usize {
    if !freq_hz.is_finite() || freq_hz <= 0.0 || sample_rate == 0 {
        return 0;
    }
    let nyquist = (sample_rate as f64) * 0.45;
    let max_allowed = (nyquist / (freq_hz as f64)).floor().max(1.0) as usize;
    for (level, &limit) in MIP_MAX_HARMONICS.iter().enumerate() {
        if limit <= max_allowed {
            return level;
        }
    }
    BANDLIMITED_MIP_LEVELS - 1
}

pub fn build_bandlimited_tables() -> BandlimitedWavetableSet {
    let mut sine_table = [0.0_f32; BANDLIMITED_TABLE_SIZE];
    let inv_n = 1.0_f64 / (BANDLIMITED_TABLE_SIZE as f64);
    for (idx, slot) in sine_table.iter_mut().enumerate() {
        let phase = 2.0 * PI * (idx as f64) * inv_n;
        *slot = phase.sin() as f32;
    }

    let mut saw_mips = [[0.0_f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS];
    let mut square_mips = [[0.0_f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS];
    let mut triangle_mips = [[0.0_f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS];

    for level in 0..BANDLIMITED_MIP_LEVELS {
        let max_h = MIP_MAX_HARMONICS[level];
        saw_mips[level] = synthesize_mip_waveform(max_h, WaveformSeries::Saw);
        square_mips[level] = synthesize_mip_waveform(max_h, WaveformSeries::Square);
        triangle_mips[level] = synthesize_mip_waveform(max_h, WaveformSeries::Triangle);
    }

    BandlimitedWavetableSet {
        sine_table,
        saw_mips,
        square_mips,
        triangle_mips,
    }
}

#[derive(Clone, Copy)]
enum WaveformSeries {
    Saw,
    Square,
    Triangle,
}

fn lanczos_sigma(harmonic: usize, max_harmonic: usize) -> f64 {
    let denom = (max_harmonic + 1) as f64;
    let x = PI * (harmonic as f64) / denom;
    if x.abs() < 1e-12 { 1.0 } else { x.sin() / x }
}

fn synthesize_mip_waveform(
    max_harmonic: usize,
    series: WaveformSeries,
) -> [f32; BANDLIMITED_TABLE_SIZE] {
    let mut accum = [0.0_f64; BANDLIMITED_TABLE_SIZE];
    let inv_n = 1.0_f64 / (BANDLIMITED_TABLE_SIZE as f64);
    let nyquist_cap = (BANDLIMITED_TABLE_SIZE / 2).saturating_sub(1);
    let limit = max_harmonic.min(nyquist_cap).max(1);

    for k in 1..=limit {
        let weight = match series {
            WaveformSeries::Saw => {
                let sign = if k % 2 == 1 { 1.0 } else { -1.0 };
                sign / (k as f64)
            }
            WaveformSeries::Square => {
                if k % 2 == 0 {
                    continue;
                }
                1.0 / (k as f64)
            }
            WaveformSeries::Triangle => {
                if k % 2 == 0 {
                    continue;
                }
                let sign = if ((k - 1) / 2) % 2 == 0 { 1.0 } else { -1.0 };
                sign / ((k as f64) * (k as f64))
            }
        };

        let sigma = lanczos_sigma(k, limit);
        let coeff = weight * sigma;
        let omega = 2.0 * PI * (k as f64) * inv_n;

        for (idx, sample) in accum.iter_mut().enumerate() {
            *sample += coeff * (omega * (idx as f64)).sin();
        }
    }

    let mut peak = 0.0_f64;
    for &v in &accum {
        let a = v.abs();
        if a > peak {
            peak = a;
        }
    }

    let mut out = [0.0_f32; BANDLIMITED_TABLE_SIZE];
    if peak > 1e-12 {
        let scale = 1.0 / peak;
        for (dst, &src) in out.iter_mut().zip(accum.iter()) {
            *dst = (src * scale) as f32;
        }
    }
    out
}
