use crate::polyrhythm_midi_gen_dsp::PolyrhythmDspError;
use crate::polyrhythm_midi_gen_dsp::telemetry::{
    clamp_midi_u8, sanitize_bpm, sanitize_gate_ratio, sanitize_microtiming_ms, sanitize_swing,
    sanitize_unit_f32,
};

pub const MAX_LANES: usize = 8;
pub const MAX_STEPS: usize = 64;
pub const MAX_LSYSTEM_SYMBOLS: usize = 2048;
pub const MAX_MARKOV_STATES: usize = 16;
pub const MAX_RATCHET_SUBDIV: u8 = 4;
pub const MAX_EVENTS_PER_BLOCK: usize = 512;
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 300.0;
pub const DEFAULT_BPM: f64 = 120.0;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const MAX_MICROTIMING_MS: f32 = 35.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolymeterRatio {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for PolymeterRatio {
    fn default() -> Self {
        Self {
            numerator: 1,
            denominator: 4,
        }
    }
}

impl PolymeterRatio {
    pub const fn new(numerator: u8, denominator: u8) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.numerator >= 1
            && self.numerator <= 32
            && self.denominator >= 1
            && self.denominator <= 32
    }

    pub const fn sanitized(self) -> Self {
        let num = if self.numerator < 1 {
            1
        } else if self.numerator > 32 {
            32
        } else {
            self.numerator
        };
        let den = if self.denominator < 1 {
            1
        } else if self.denominator > 32 {
            32
        } else {
            self.denominator
        };
        Self {
            numerator: num,
            denominator: den,
        }
    }

    pub fn step_duration_beats(self) -> f64 {
        let safe = self.sanitized();
        (safe.numerator as f64) / (safe.denominator as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledStep {
    pub active: bool,
    pub pitch: u8,
    pub velocity: u8,
    pub probability: f32,
    pub gate_ratio: f32,
    pub microtiming_ms: f32,
    pub ratchet_count: u8,
    pub markov_pitch_enabled: bool,
    pub lsystem_mod_enabled: bool,
}

impl Default for CompiledStep {
    fn default() -> Self {
        Self {
            active: false,
            pitch: 60,
            velocity: 100,
            probability: 1.0,
            gate_ratio: 0.5,
            microtiming_ms: 0.0,
            ratchet_count: 1,
            markov_pitch_enabled: false,
            lsystem_mod_enabled: false,
        }
    }
}

impl CompiledStep {
    pub fn sanitized(self) -> Self {
        Self {
            active: self.active,
            pitch: self.pitch.min(127),
            velocity: self.velocity.min(127),
            probability: sanitize_unit_f32(self.probability),
            gate_ratio: sanitize_gate_ratio(self.gate_ratio),
            microtiming_ms: sanitize_microtiming_ms(self.microtiming_ms),
            ratchet_count: self.ratchet_count.clamp(1, MAX_RATCHET_SUBDIV),
            markov_pitch_enabled: self.markov_pitch_enabled,
            lsystem_mod_enabled: self.lsystem_mod_enabled,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LSystemSymbol {
    Trigger,
    Rest,
    PitchUp,
    PitchDown,
    Accent,
    Push,
    Pop,
    GateDouble,
    GateHalf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledLSystemBuffer {
    pub symbols: [LSystemSymbol; MAX_LSYSTEM_SYMBOLS],
    pub len: u16,
    pub semitone_step: i8,
    pub accent_boost: u8,
}

impl Default for CompiledLSystemBuffer {
    fn default() -> Self {
        Self {
            symbols: [LSystemSymbol::Trigger; MAX_LSYSTEM_SYMBOLS],
            len: 0,
            semitone_step: 2,
            accent_boost: 16,
        }
    }
}

impl CompiledLSystemBuffer {
    pub fn from_slice(symbols: &[LSystemSymbol], semitone_step: i8, accent_boost: u8) -> Self {
        let mut buf = Self {
            semitone_step: semitone_step.clamp(-12, 12),
            accent_boost: accent_boost.min(64),
            ..Self::default()
        };
        let count = symbols.len().min(MAX_LSYSTEM_SYMBOLS);
        buf.symbols[..count].copy_from_slice(&symbols[..count]);
        buf.len = count as u16;
        buf
    }

    pub fn sanitized(mut self) -> Self {
        self.len = self.len.min(MAX_LSYSTEM_SYMBOLS as u16);
        self.semitone_step = self.semitone_step.clamp(-12, 12);
        self.accent_boost = self.accent_boost.min(64);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledMarkovTable {
    pub state_count: u8,
    pub state_pitch_offsets: [i8; MAX_MARKOV_STATES],
    pub cdf_rows: [[f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES],
}

impl Default for CompiledMarkovTable {
    fn default() -> Self {
        let mut cdf_rows = [[1.0_f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES];
        let mut row = 0_usize;
        while row < MAX_MARKOV_STATES {
            let mut col = 0_usize;
            while col < MAX_MARKOV_STATES {
                cdf_rows[row][col] = ((col + 1) as f32) / (MAX_MARKOV_STATES as f32);
                col += 1;
            }
            cdf_rows[row][MAX_MARKOV_STATES - 1] = 1.0;
            row += 1;
        }
        Self {
            state_count: 4,
            state_pitch_offsets: [0, 2, 4, 7, 9, 12, -2, -5, 0, 3, 5, 7, 10, 12, -3, -7],
            cdf_rows,
        }
    }
}

impl CompiledMarkovTable {
    pub fn from_weights(
        state_count: u8,
        state_pitch_offsets: [i8; MAX_MARKOV_STATES],
        weights: [[f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES],
    ) -> Self {
        let count = state_count.clamp(1, MAX_MARKOV_STATES as u8) as usize;
        let mut cdf_rows = [[1.0_f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES];
        let mut safe_offsets = state_pitch_offsets;
        for offset in &mut safe_offsets {
            *offset = (*offset).clamp(-24, 24);
        }

        for r in 0..count {
            let mut row_sum = 0.0_f64;
            let mut clean = [0.0_f64; MAX_MARKOV_STATES];
            for c in 0..count {
                let w = weights[r][c];
                let safe = if w.is_finite() && w > 0.0 {
                    w as f64
                } else {
                    0.0
                };
                clean[c] = safe;
                row_sum += safe;
            }
            if row_sum <= 1e-15 {
                let uniform = 1.0 / (count as f64);
                let mut acc = 0.0_f64;
                for cell in cdf_rows[r].iter_mut().take(count) {
                    acc += uniform;
                    *cell = sanitize_unit_f32(acc as f32);
                }
            } else {
                let inv = 1.0 / row_sum;
                let mut acc = 0.0_f64;
                for (cell, clean_val) in cdf_rows[r].iter_mut().zip(clean.iter()).take(count) {
                    acc += (*clean_val) * inv;
                    *cell = sanitize_unit_f32(acc as f32);
                }
            }
            cdf_rows[r][count - 1] = 1.0;
        }

        Self {
            state_count: count as u8,
            state_pitch_offsets: safe_offsets,
            cdf_rows,
        }
    }

    pub fn sanitized(mut self) -> Self {
        let count = self.state_count.clamp(1, MAX_MARKOV_STATES as u8) as usize;
        self.state_count = count as u8;
        for offset in &mut self.state_pitch_offsets {
            *offset = (*offset).clamp(-24, 24);
        }
        for row in self.cdf_rows.iter_mut().take(count) {
            let mut prev = 0.0_f32;
            for cell in row.iter_mut().take(count) {
                let val = sanitize_unit_f32(*cell).max(prev);
                *cell = val;
                prev = val;
            }
            row[count - 1] = 1.0;
        }
        self
    }

    pub fn sample_next(&self, current_state: u8, unit_rand: f64) -> u8 {
        let count = self.state_count.clamp(1, MAX_MARKOV_STATES as u8) as usize;
        let row = (current_state as usize) % count;
        let target = if unit_rand.is_finite() {
            unit_rand.clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        for (c, &threshold) in self.cdf_rows[row].iter().enumerate().take(count) {
            if target <= threshold {
                return c as u8;
            }
        }
        (count - 1) as u8
    }

    pub fn pitch_offset(&self, state: u8) -> i8 {
        let count = self.state_count.clamp(1, MAX_MARKOV_STATES as u8) as usize;
        self.state_pitch_offsets[(state as usize) % count]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledLane {
    pub enabled: bool,
    pub muted: bool,
    pub mono_legato: bool,
    pub step_count: u8,
    pub rotation: u8,
    pub ratio: PolymeterRatio,
    pub base_pitch: u8,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub swing: f32,
    pub steps: [CompiledStep; MAX_STEPS],
}

impl Default for CompiledLane {
    fn default() -> Self {
        Self {
            enabled: false,
            muted: false,
            mono_legato: false,
            step_count: 16,
            rotation: 0,
            ratio: PolymeterRatio::default(),
            base_pitch: 60,
            min_pitch: 24,
            max_pitch: 108,
            swing: 0.0,
            steps: [CompiledStep::default(); MAX_STEPS],
        }
    }
}

impl CompiledLane {
    pub fn sanitized(mut self) -> Self {
        self.step_count = self.step_count.clamp(1, MAX_STEPS as u8);
        self.rotation %= self.step_count;
        self.ratio = self.ratio.sanitized();
        self.base_pitch = self.base_pitch.min(127);
        let lo = self.min_pitch.min(127);
        let hi = self.max_pitch.min(127);
        if lo <= hi {
            self.min_pitch = lo;
            self.max_pitch = hi;
        } else {
            self.min_pitch = hi;
            self.max_pitch = lo;
        }
        self.swing = sanitize_swing(self.swing);
        for step in &mut self.steps {
            *step = step.sanitized();
        }
        self
    }

    pub fn step_at(&self, raw_step_index: u64) -> CompiledStep {
        let count = self.step_count.clamp(1, MAX_STEPS as u8) as u64;
        let rot = (self.rotation as u64) % count;
        let idx = ((raw_step_index % count) + rot) % count;
        self.steps[idx as usize]
    }

    pub fn clamp_pitch_to_range(&self, raw_pitch: i32) -> u8 {
        let clamped_midi = clamp_midi_u8(raw_pitch);
        clamped_midi.clamp(self.min_pitch, self.max_pitch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledStudioSnapshot {
    pub revision: u64,
    pub bpm: f64,
    pub lanes: [CompiledLane; MAX_LANES],
    pub markov: CompiledMarkovTable,
    pub lsystem: CompiledLSystemBuffer,
}

impl Default for CompiledStudioSnapshot {
    fn default() -> Self {
        Self {
            revision: 0,
            bpm: DEFAULT_BPM,
            lanes: [CompiledLane::default(); MAX_LANES],
            markov: CompiledMarkovTable::default(),
            lsystem: CompiledLSystemBuffer::default(),
        }
    }
}

impl CompiledStudioSnapshot {
    pub fn validate(&self) -> Result<(), PolyrhythmDspError> {
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(PolyrhythmDspError::InvalidBpm(self.bpm));
        }
        if self.markov.state_count < 1 || (self.markov.state_count as usize) > MAX_MARKOV_STATES {
            return Err(PolyrhythmDspError::InvalidMarkovStateCount(
                self.markov.state_count,
            ));
        }
        if (self.lsystem.len as usize) > MAX_LSYSTEM_SYMBOLS {
            return Err(PolyrhythmDspError::InvalidLSystemLength(self.lsystem.len));
        }
        for (idx, lane) in self.lanes.iter().enumerate() {
            if lane.step_count < 1 || (lane.step_count as usize) > MAX_STEPS {
                return Err(PolyrhythmDspError::InvalidStepCount {
                    lane: idx,
                    step_count: lane.step_count,
                });
            }
            if !lane.ratio.is_valid() {
                return Err(PolyrhythmDspError::InvalidPolymeterRatio {
                    lane: idx,
                    numerator: lane.ratio.numerator,
                    denominator: lane.ratio.denominator,
                });
            }
        }
        Ok(())
    }

    pub fn sanitized(mut self) -> Self {
        self.bpm = sanitize_bpm(self.bpm);
        for lane in &mut self.lanes {
            *lane = lane.sanitized();
        }
        self.markov = self.markov.sanitized();
        self.lsystem = self.lsystem.sanitized();
        self
    }
}

pub fn build_euclidean_steps(
    step_count: u8,
    pulses: u8,
    rotation: u8,
    pitch: u8,
    velocity: u8,
) -> [CompiledStep; MAX_STEPS] {
    let mut out = [CompiledStep::default(); MAX_STEPS];
    let n = step_count.clamp(1, MAX_STEPS as u8) as usize;
    let k = (pulses as usize).min(n);
    let rot = (rotation as usize) % n;
    let safe_pitch = pitch.min(127);
    let safe_vel = velocity.min(127);

    for i in 0..n {
        let hit = if k == 0 {
            false
        } else if k == n {
            true
        } else {
            ((i * k) % n) < k
        };
        let target = (i + rot) % n;
        out[target] = CompiledStep {
            active: hit,
            pitch: safe_pitch,
            velocity: safe_vel,
            probability: 1.0,
            gate_ratio: 0.5,
            microtiming_ms: 0.0,
            ratchet_count: 1,
            markov_pitch_enabled: false,
            lsystem_mod_enabled: false,
        };
    }
    out
}
