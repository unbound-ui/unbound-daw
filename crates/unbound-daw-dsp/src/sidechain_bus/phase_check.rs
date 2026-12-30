use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseCoherenceStatus {
    Aligned,
    PartialCancellation,
    InvertedPhase,
}

impl PhaseCoherenceStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Aligned => "相位一致",
            Self::PartialCancellation => "存在部分抵消",
            Self::InvertedPhase => "相位反转告警",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelPhaseReport {
    pub correlation: f64,
    pub latency_delta_samples: isize,
    pub status: PhaseCoherenceStatus,
    pub recommend_phase_invert: bool,
}

pub fn check_parallel_phase_coherence(
    dry_l: &[f64],
    dry_r: &[f64],
    wet_l: &[f64],
    wet_r: &[f64],
    dry_latency_samples: usize,
    wet_latency_samples: usize,
) -> ParallelPhaseReport {
    let len = dry_l
        .len()
        .min(dry_r.len())
        .min(wet_l.len())
        .min(wet_r.len());
    let latency_delta_samples = wet_latency_samples as isize - dry_latency_samples as isize;

    if len == 0 {
        return ParallelPhaseReport {
            correlation: 1.0,
            latency_delta_samples,
            status: PhaseCoherenceStatus::Aligned,
            recommend_phase_invert: false,
        };
    }

    let mut dot = 0.0_f64;
    let mut dry_energy = 0.0_f64;
    let mut wet_energy = 0.0_f64;

    for i in 0..len {
        let dl = if dry_l[i].is_finite() { dry_l[i] } else { 0.0 };
        let dr = if dry_r[i].is_finite() { dry_r[i] } else { 0.0 };
        let wl = if wet_l[i].is_finite() { wet_l[i] } else { 0.0 };
        let wr = if wet_r[i].is_finite() { wet_r[i] } else { 0.0 };

        dot += dl * wl + dr * wr;
        dry_energy += dl * dl + dr * dr;
        wet_energy += wl * wl + wr * wr;
    }

    let denom = (dry_energy * wet_energy).sqrt();
    let correlation = if denom > 1e-12 {
        (dot / denom).clamp(-1.0, 1.0)
    } else {
        1.0
    };

    let status = if correlation < -0.35 {
        PhaseCoherenceStatus::InvertedPhase
    } else if correlation < 0.70 || latency_delta_samples != 0 {
        PhaseCoherenceStatus::PartialCancellation
    } else {
        PhaseCoherenceStatus::Aligned
    };

    ParallelPhaseReport {
        correlation,
        latency_delta_samples,
        status,
        recommend_phase_invert: correlation < -0.35,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelBusMixer {
    dry_wet: f64,
    phase_invert: bool,
    solo_safe: bool,
}

impl ParallelBusMixer {
    pub const fn new(dry_wet: f64, phase_invert: bool, solo_safe: bool) -> Self {
        Self {
            dry_wet,
            phase_invert,
            solo_safe,
        }
    }

    pub const fn dry_wet(&self) -> f64 {
        self.dry_wet
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) {
        if dry_wet.is_finite() {
            self.dry_wet = dry_wet.clamp(0.0, 1.0);
        }
    }

    pub const fn phase_invert(&self) -> bool {
        self.phase_invert
    }

    pub fn set_phase_invert(&mut self, invert: bool) {
        self.phase_invert = invert;
    }

    pub const fn solo_safe(&self) -> bool {
        self.solo_safe
    }

    pub fn set_solo_safe(&mut self, solo_safe: bool) {
        self.solo_safe = solo_safe;
    }

    #[inline]
    pub fn mix_block_rt(
        &self,
        dry_l: &[f64],
        dry_r: &[f64],
        wet_l: &[f64],
        wet_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let len = dry_l
            .len()
            .min(dry_r.len())
            .min(wet_l.len())
            .min(wet_r.len())
            .min(out_l.len())
            .min(out_r.len());
        let wet_mix = self.dry_wet.clamp(0.0, 1.0);
        let dry_mix = 1.0 - wet_mix;
        let polarity = if self.phase_invert { -1.0 } else { 1.0 };

        for i in 0..len {
            let dl = if dry_l[i].is_finite() { dry_l[i] } else { 0.0 };
            let dr = if dry_r[i].is_finite() { dry_r[i] } else { 0.0 };
            let wl = if wet_l[i].is_finite() { wet_l[i] } else { 0.0 };
            let wr = if wet_r[i].is_finite() { wet_r[i] } else { 0.0 };
            out_l[i] = flush_denormal(dl * dry_mix + wl * polarity * wet_mix);
            out_r[i] = flush_denormal(dr * dry_mix + wr * polarity * wet_mix);
        }
    }
}
