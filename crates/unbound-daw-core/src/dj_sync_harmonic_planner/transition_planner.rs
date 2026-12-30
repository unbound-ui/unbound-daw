use serde::{Deserialize, Serialize};

use crate::dj_sync_harmonic_planner::DjPlannerError;

const SECONDS_PER_MINUTE: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TransitionStyle {
    BassSwap,
    EchoOut,
    StemAcapellaDrop,
    FilterSweep,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StemGains {
    pub drums: f32,
    pub bass: f32,
    pub vocals: f32,
    pub other: f32,
}

impl StemGains {
    #[must_use]
    pub fn unity() -> Self {
        Self {
            drums: 1.0,
            bass: 1.0,
            vocals: 1.0,
            other: 1.0,
        }
    }

    fn clamped(self) -> Self {
        Self {
            drums: self.drums.clamp(0.0, 1.0),
            bass: self.bass.clamp(0.0, 1.0),
            vocals: self.vocals.clamp(0.0, 1.0),
            other: self.other.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EqBands {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

impl EqBands {
    #[must_use]
    pub fn unity() -> Self {
        Self {
            low: 1.0,
            mid: 1.0,
            high: 1.0,
        }
    }

    fn clamped(self) -> Self {
        Self {
            low: self.low.clamp(0.0, 1.0),
            mid: self.mid.clamp(0.0, 1.0),
            high: self.high.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DeckAutomationState {
    pub eq: EqBands,
    pub color_filter: f32,
    pub stems: StemGains,
    pub beat_fx_wet: f32,
}

impl DeckAutomationState {
    fn clamped(self) -> Self {
        Self {
            eq: self.eq.clamped(),
            color_filter: self.color_filter.clamp(-1.0, 1.0),
            stems: self.stems.clamped(),
            beat_fx_wet: self.beat_fx_wet.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransitionKeyframe {
    pub sample_offset: u64,
    pub beat_offset: f64,
    pub crossfader: f32,
    pub outgoing: DeckAutomationState,
    pub incoming: DeckAutomationState,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransitionPlanRequest {
    pub style: TransitionStyle,
    pub sample_rate: u32,
    pub bpm: f64,
    pub duration_beats: u32,
    pub start_sample: u64,
    pub steps_per_beat: u32,
}

impl TransitionPlanRequest {
    #[must_use]
    pub fn new(
        style: TransitionStyle,
        sample_rate: u32,
        bpm: f64,
        duration_beats: u32,
        start_sample: u64,
    ) -> Self {
        Self {
            style,
            sample_rate,
            bpm,
            duration_beats,
            start_sample,
            steps_per_beat: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionAutomationPlan {
    pub style: TransitionStyle,
    pub sample_rate: u32,
    pub bpm: f64,
    pub duration_beats: u32,
    pub start_sample: u64,
    pub end_sample: u64,
    pub keyframes: Vec<TransitionKeyframe>,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn evaluate_bass_swap(t: f32) -> (f32, DeckAutomationState, DeckAutomationState) {
    let crossfader = smoothstep(t);
    let out_low = if t < 0.5 { 1.0 } else { 0.0 };
    let in_low = if t < 0.5 { 0.0 } else { 1.0 };

    let outgoing = DeckAutomationState {
        eq: EqBands {
            low: out_low,
            mid: lerp(1.0, 0.35, t),
            high: lerp(1.0, 0.5, t),
        },
        color_filter: 0.0,
        stems: StemGains::unity(),
        beat_fx_wet: 0.0,
    };
    let incoming = DeckAutomationState {
        eq: EqBands {
            low: in_low,
            mid: lerp(0.35, 1.0, t),
            high: lerp(0.5, 1.0, t),
        },
        color_filter: 0.0,
        stems: StemGains::unity(),
        beat_fx_wet: 0.0,
    };
    (crossfader, outgoing, incoming)
}

fn evaluate_echo_out(t: f32) -> (f32, DeckAutomationState, DeckAutomationState) {
    let crossfader = if t < 0.5 {
        smoothstep(t * 2.0) * 0.4
    } else {
        lerp(0.4, 1.0, smoothstep((t - 0.5) * 2.0))
    };
    let out_fx = if t < 0.6 {
        (t / 0.6).clamp(0.0, 1.0)
    } else {
        lerp(1.0, 0.65, (t - 0.6) / 0.4)
    };
    let out_gain = if t < 0.7 {
        1.0
    } else {
        lerp(1.0, 0.0, (t - 0.7) / 0.3)
    };

    let outgoing = DeckAutomationState {
        eq: EqBands {
            low: lerp(1.0, 0.25, t),
            mid: out_gain,
            high: out_gain,
        },
        color_filter: lerp(0.0, 0.35, t),
        stems: StemGains::unity(),
        beat_fx_wet: out_fx,
    };
    let incoming = DeckAutomationState {
        eq: EqBands {
            low: if t < 0.5 {
                lerp(0.2, 0.7, t * 2.0)
            } else {
                1.0
            },
            mid: lerp(0.75, 1.0, t),
            high: lerp(0.8, 1.0, t),
        },
        color_filter: 0.0,
        stems: StemGains::unity(),
        beat_fx_wet: 0.0,
    };
    (crossfader, outgoing, incoming)
}

fn evaluate_stem_acapella_drop(t: f32) -> (f32, DeckAutomationState, DeckAutomationState) {
    let crossfader = smoothstep(t);
    let inst_duck = if t < 0.35 {
        lerp(1.0, 0.0, t / 0.35)
    } else {
        0.0
    };
    let vocal_tail = if t < 0.75 {
        1.0
    } else {
        lerp(1.0, 0.0, (t - 0.75) / 0.25)
    };
    let in_drop = if t < 0.75 {
        lerp(0.25, 0.55, t / 0.75)
    } else {
        lerp(0.55, 1.0, (t - 0.75) / 0.25)
    };

    let outgoing = DeckAutomationState {
        eq: EqBands::unity(),
        color_filter: 0.0,
        stems: StemGains {
            drums: inst_duck,
            bass: inst_duck,
            vocals: vocal_tail,
            other: inst_duck,
        },
        beat_fx_wet: if t >= 0.75 {
            lerp(0.25, 0.6, (t - 0.75) / 0.25)
        } else {
            0.0
        },
    };
    let incoming = DeckAutomationState {
        eq: EqBands::unity(),
        color_filter: if t < 0.75 {
            lerp(-0.4, 0.0, t / 0.75)
        } else {
            0.0
        },
        stems: StemGains {
            drums: in_drop,
            bass: if t < 0.75 { 0.0 } else { 1.0 },
            vocals: if t < 0.75 {
                0.0
            } else {
                lerp(0.0, 1.0, (t - 0.75) / 0.25)
            },
            other: in_drop,
        },
        beat_fx_wet: 0.0,
    };
    (crossfader, outgoing, incoming)
}

fn evaluate_filter_sweep(t: f32) -> (f32, DeckAutomationState, DeckAutomationState) {
    let crossfader = smoothstep(t);
    let outgoing = DeckAutomationState {
        eq: EqBands {
            low: lerp(1.0, 0.15, t),
            mid: lerp(1.0, 0.6, t),
            high: lerp(1.0, 0.8, t),
        },
        color_filter: lerp(0.0, 0.85, t),
        stems: StemGains::unity(),
        beat_fx_wet: lerp(0.0, 0.35, t),
    };
    let incoming = DeckAutomationState {
        eq: EqBands {
            low: lerp(0.15, 1.0, t),
            mid: lerp(0.6, 1.0, t),
            high: lerp(0.8, 1.0, t),
        },
        color_filter: lerp(-0.85, 0.0, t),
        stems: StemGains::unity(),
        beat_fx_wet: 0.0,
    };
    (crossfader, outgoing, incoming)
}

pub fn build_transition_automation_plan(
    req: &TransitionPlanRequest,
) -> Result<TransitionAutomationPlan, DjPlannerError> {
    if req.sample_rate == 0 {
        return Err(DjPlannerError::InvalidSampleRate(req.sample_rate));
    }
    if !req.bpm.is_finite() || req.bpm <= 0.0 {
        return Err(DjPlannerError::InvalidBpm {
            field: "bpm",
            value: req.bpm.to_string(),
        });
    }
    if req.duration_beats == 0 {
        return Err(DjPlannerError::InvalidTransitionDuration {
            beats: req.duration_beats,
        });
    }
    if req.steps_per_beat == 0 {
        return Err(DjPlannerError::InvalidParameter {
            field: "steps_per_beat",
            reason: "must be at least 1",
        });
    }

    let total_steps = req.duration_beats.saturating_mul(req.steps_per_beat);
    let samples_per_beat = f64::from(req.sample_rate) * SECONDS_PER_MINUTE / req.bpm;
    let total_samples = (f64::from(req.duration_beats) * samples_per_beat).round() as u64;
    let end_sample = req.start_sample.saturating_add(total_samples);

    let mut keyframes = Vec::with_capacity((total_steps as usize).saturating_add(1));
    let mut last_sample_offset = 0_u64;

    for step in 0..=total_steps {
        let frac = f64::from(step) / f64::from(total_steps);
        let beat_offset = f64::from(step) / f64::from(req.steps_per_beat);
        let mut sample_offset = (beat_offset * samples_per_beat).round() as u64;
        if step > 0 && sample_offset <= last_sample_offset {
            sample_offset = last_sample_offset.saturating_add(1);
        }
        last_sample_offset = sample_offset;

        let t = frac as f32;
        let (crossfader, outgoing, incoming) = match req.style {
            TransitionStyle::BassSwap => evaluate_bass_swap(t),
            TransitionStyle::EchoOut => evaluate_echo_out(t),
            TransitionStyle::StemAcapellaDrop => evaluate_stem_acapella_drop(t),
            TransitionStyle::FilterSweep => evaluate_filter_sweep(t),
        };

        keyframes.push(TransitionKeyframe {
            sample_offset: req.start_sample.saturating_add(sample_offset),
            beat_offset,
            crossfader: crossfader.clamp(0.0, 1.0),
            outgoing: outgoing.clamped(),
            incoming: incoming.clamped(),
        });
    }

    Ok(TransitionAutomationPlan {
        style: req.style,
        sample_rate: req.sample_rate,
        bpm: req.bpm,
        duration_beats: req.duration_beats,
        start_sample: req.start_sample,
        end_sample: end_sample.max(last_sample_offset.saturating_add(req.start_sample)),
        keyframes,
    })
}

pub fn plan_to_json(plan: &TransitionAutomationPlan) -> Result<String, DjPlannerError> {
    serde_json::to_string_pretty(plan)
        .map_err(|err| DjPlannerError::SerializationFailed(err.to_string()))
}
