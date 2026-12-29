use std::f64::consts::PI;

use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WavetableFilterMode {
    Bypass,
    Lp12,
    Lp24,
    Hp12,
    Bp12,
    Notch,
}

impl WavetableFilterMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bypass => "bypass",
            Self::Lp12 => "lp12",
            Self::Lp24 => "lp24",
            Self::Hp12 => "hp12",
            Self::Bp12 => "bp12",
            Self::Notch => "notch",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "bypass" => Some(Self::Bypass),
            "lp12" => Some(Self::Lp12),
            "lp24" => Some(Self::Lp24),
            "hp12" => Some(Self::Hp12),
            "bp12" => Some(Self::Bp12),
            "notch" => Some(Self::Notch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterRouting {
    Serial,
    Parallel,
}

impl FilterRouting {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Serial => "serial",
            Self::Parallel => "parallel",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "serial" => Some(Self::Serial),
            "parallel" => Some(Self::Parallel),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ZdfSvfUnit {
    ic1eq_a: f64,
    ic2eq_a: f64,
    ic1eq_b: f64,
    ic2eq_b: f64,
}

impl ZdfSvfUnit {
    pub const fn new() -> Self {
        Self {
            ic1eq_a: 0.0,
            ic2eq_a: 0.0,
            ic1eq_b: 0.0,
            ic2eq_b: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.ic1eq_a = 0.0;
        self.ic2eq_a = 0.0;
        self.ic1eq_b = 0.0;
        self.ic2eq_b = 0.0;
    }

    #[inline]
    pub fn process(
        &mut self,
        input: f64,
        mode: WavetableFilterMode,
        cutoff_hz: f64,
        resonance: f64,
        drive: f64,
        sample_rate_hz: f64,
    ) -> f64 {
        if mode == WavetableFilterMode::Bypass {
            return input;
        }
        let max_cutoff = (sample_rate_hz * 0.44).max(200.0);
        let safe_cutoff = cutoff_hz.clamp(20.0, max_cutoff);
        let safe_q = resonance.clamp(0.5, 10.0);
        let safe_drive = drive.clamp(1.0, 8.0);

        let driven = if safe_drive > 1.001 {
            (input * safe_drive).tanh() / safe_drive.tanh()
        } else {
            input
        };

        let g = (PI * safe_cutoff / sample_rate_hz).tan();
        let k = 1.0 / safe_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = driven - self.ic2eq_a;
        let v1 = a1 * self.ic1eq_a + a2 * v3;
        let v2 = self.ic2eq_a + a2 * self.ic1eq_a + a3 * v3;
        self.ic1eq_a = flush_denormal(2.0 * v1 - self.ic1eq_a);
        self.ic2eq_a = flush_denormal(2.0 * v2 - self.ic2eq_a);

        match mode {
            WavetableFilterMode::Bypass => input,
            WavetableFilterMode::Lp12 => v2,
            WavetableFilterMode::Bp12 => v1,
            WavetableFilterMode::Hp12 => driven - k * v1 - v2,
            WavetableFilterMode::Notch => driven - k * v1,
            WavetableFilterMode::Lp24 => {
                let k2 = 1.0 / safe_q.sqrt().max(0.5);
                let b1 = 1.0 / (1.0 + g * (g + k2));
                let b2 = g * b1;
                let b3 = g * b2;
                let u3 = v2 - self.ic2eq_b;
                let u1 = b1 * self.ic1eq_b + b2 * u3;
                let u2 = self.ic2eq_b + b2 * self.ic1eq_b + b3 * u3;
                self.ic1eq_b = flush_denormal(2.0 * u1 - self.ic1eq_b);
                self.ic2eq_b = flush_denormal(2.0 * u2 - self.ic2eq_b);
                u2
            }
        }
    }
}

impl Default for ZdfSvfUnit {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DualStereoFilter {
    f1_l: ZdfSvfUnit,
    f1_r: ZdfSvfUnit,
    f2_l: ZdfSvfUnit,
    f2_r: ZdfSvfUnit,
}

#[derive(Debug, Clone, Copy)]
pub struct DualFilterStep {
    pub routing: FilterRouting,
    pub mode1: WavetableFilterMode,
    pub cutoff1_hz: f64,
    pub resonance1: f64,
    pub drive1: f64,
    pub mode2: WavetableFilterMode,
    pub cutoff2_hz: f64,
    pub resonance2: f64,
    pub drive2: f64,
    pub parallel_mix: f64,
    pub sample_rate_hz: f64,
}

impl DualStereoFilter {
    pub const fn new() -> Self {
        Self {
            f1_l: ZdfSvfUnit::new(),
            f1_r: ZdfSvfUnit::new(),
            f2_l: ZdfSvfUnit::new(),
            f2_r: ZdfSvfUnit::new(),
        }
    }

    pub fn reset(&mut self) {
        self.f1_l.reset();
        self.f1_r.reset();
        self.f2_l.reset();
        self.f2_r.reset();
    }

    #[inline]
    pub fn process_stereo(&mut self, in_l: f64, in_r: f64, step: DualFilterStep) -> (f64, f64) {
        let out1_l = self.f1_l.process(
            in_l,
            step.mode1,
            step.cutoff1_hz,
            step.resonance1,
            step.drive1,
            step.sample_rate_hz,
        );
        let out1_r = self.f1_r.process(
            in_r,
            step.mode1,
            step.cutoff1_hz,
            step.resonance1,
            step.drive1,
            step.sample_rate_hz,
        );
        match step.routing {
            FilterRouting::Serial => {
                let out2_l = self.f2_l.process(
                    out1_l,
                    step.mode2,
                    step.cutoff2_hz,
                    step.resonance2,
                    step.drive2,
                    step.sample_rate_hz,
                );
                let out2_r = self.f2_r.process(
                    out1_r,
                    step.mode2,
                    step.cutoff2_hz,
                    step.resonance2,
                    step.drive2,
                    step.sample_rate_hz,
                );
                (out2_l, out2_r)
            }
            FilterRouting::Parallel => {
                let out2_l = self.f2_l.process(
                    in_l,
                    step.mode2,
                    step.cutoff2_hz,
                    step.resonance2,
                    step.drive2,
                    step.sample_rate_hz,
                );
                let out2_r = self.f2_r.process(
                    in_r,
                    step.mode2,
                    step.cutoff2_hz,
                    step.resonance2,
                    step.drive2,
                    step.sample_rate_hz,
                );
                let mix = step.parallel_mix.clamp(0.0, 1.0);
                (
                    out1_l * (1.0 - mix) + out2_l * mix,
                    out1_r * (1.0 - mix) + out2_r * mix,
                )
            }
        }
    }
}

impl Default for DualStereoFilter {
    fn default() -> Self {
        Self::new()
    }
}
