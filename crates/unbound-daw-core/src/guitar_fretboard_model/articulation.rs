use serde::{Deserialize, Serialize};

use super::{GuitarModelError, MAX_GUITAR_FRETS};

pub const MIN_BEND_SEMITONES: f32 = -4.0;
pub const MAX_BEND_SEMITONES: f32 = 4.0;
pub const MAX_VIBRATO_DEPTH_CENTS: f32 = 200.0;
pub const MIN_VIBRATO_RATE_HZ: f32 = 0.1;
pub const MAX_VIBRATO_RATE_HZ: f32 = 20.0;
pub const NATURAL_HARMONIC_FRETS: [u8; 9] = [3, 4, 5, 7, 9, 12, 16, 19, 24];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HarmonicKind {
    Natural,
    Artificial,
    Pinch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SlideKind {
    LegatoUp,
    LegatoDown,
    ShiftUp,
    ShiftDown,
    IntoFromBelow,
    OutDownward,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BendPoint {
    pub normalized_time: f32,
    pub semitone_offset: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GuitarTechnique {
    HammerOn,
    PullOff,
    Slide(SlideKind),
    Bend {
        points: Vec<BendPoint>,
        pre_bend: bool,
    },
    Vibrato {
        depth_cents: f32,
        rate_hz: f32,
    },
    PalmMute {
        depth: f32,
    },
    Harmonic {
        kind: HarmonicKind,
        touch_fret: u8,
    },
    Tap,
    LetRing,
}

impl GuitarTechnique {
    pub const fn technique_name_zh(&self) -> &'static str {
        match self {
            Self::HammerOn => "击弦",
            Self::PullOff => "勾弦",
            Self::Slide(_) => "滑音",
            Self::Bend { .. } => "推弦",
            Self::Vibrato { .. } => "揉弦",
            Self::PalmMute { .. } => "护弦闷音",
            Self::Harmonic { .. } => "泛音",
            Self::Tap => "点弦",
            Self::LetRing => "延音",
        }
    }

    pub fn validate(&self) -> Result<(), GuitarModelError> {
        match self {
            Self::HammerOn | Self::PullOff | Self::Slide(_) | Self::Tap | Self::LetRing => Ok(()),
            Self::Bend { points, .. } => {
                if points.is_empty() {
                    return Err(GuitarModelError::EmptyBendPoints);
                }
                let mut prev_time: Option<f32> = None;
                for (index, pt) in points.iter().enumerate() {
                    if !pt.normalized_time.is_finite() || !pt.semitone_offset.is_finite() {
                        return Err(GuitarModelError::NonFiniteBendValue { index });
                    }
                    if !(0.0..=1.0).contains(&pt.normalized_time) {
                        return Err(GuitarModelError::InvalidBendTime { index });
                    }
                    if let Some(prev) = prev_time
                        && pt.normalized_time <= prev
                    {
                        return Err(GuitarModelError::NonMonotonicBendTime { index });
                    }
                    if !(MIN_BEND_SEMITONES..=MAX_BEND_SEMITONES).contains(&pt.semitone_offset) {
                        return Err(GuitarModelError::BendSemitoneOutOfRange { index });
                    }
                    prev_time = Some(pt.normalized_time);
                }
                Ok(())
            }
            Self::Vibrato {
                depth_cents,
                rate_hz,
            } => {
                if !depth_cents.is_finite() || !rate_hz.is_finite() {
                    return Err(GuitarModelError::NonFiniteVibrato);
                }
                if !(0.0..=MAX_VIBRATO_DEPTH_CENTS).contains(depth_cents) {
                    return Err(GuitarModelError::VibratoDepthOutOfRange);
                }
                if !(MIN_VIBRATO_RATE_HZ..=MAX_VIBRATO_RATE_HZ).contains(rate_hz) {
                    return Err(GuitarModelError::VibratoRateOutOfRange);
                }
                Ok(())
            }
            Self::PalmMute { depth } => {
                if !depth.is_finite() {
                    return Err(GuitarModelError::NonFinitePalmMute);
                }
                if !(0.0..=1.0).contains(depth) {
                    return Err(GuitarModelError::PalmMuteDepthOutOfRange);
                }
                Ok(())
            }
            Self::Harmonic { kind, touch_fret } => match kind {
                HarmonicKind::Natural => {
                    if NATURAL_HARMONIC_FRETS.contains(touch_fret) {
                        Ok(())
                    } else {
                        Err(GuitarModelError::InvalidHarmonicTouchFret {
                            touch_fret: *touch_fret,
                            max: MAX_GUITAR_FRETS,
                        })
                    }
                }
                HarmonicKind::Artificial | HarmonicKind::Pinch => {
                    if *touch_fret == 0 || *touch_fret > MAX_GUITAR_FRETS {
                        Err(GuitarModelError::InvalidHarmonicTouchFret {
                            touch_fret: *touch_fret,
                            max: MAX_GUITAR_FRETS,
                        })
                    } else {
                        Ok(())
                    }
                }
            },
        }
    }

    pub fn normalized(&self) -> Result<Self, GuitarModelError> {
        match self {
            Self::PalmMute { depth } => {
                if !depth.is_finite() {
                    return Err(GuitarModelError::NonFinitePalmMute);
                }
                Ok(Self::PalmMute {
                    depth: depth.clamp(0.0, 1.0),
                })
            }
            _ => {
                self.validate()?;
                Ok(self.clone())
            }
        }
    }
}

pub fn evaluate_bend_semitones(points: &[BendPoint], normalized_time: f32) -> Option<f32> {
    if points.is_empty() || !normalized_time.is_finite() {
        return None;
    }
    let t = normalized_time.clamp(0.0, 1.0);
    let first = points.first()?;
    if t <= first.normalized_time {
        return Some(first.semitone_offset);
    }
    let last = points.last()?;
    if t >= last.normalized_time {
        return Some(last.semitone_offset);
    }
    for window in points.windows(2) {
        let a = window[0];
        let b = window[1];
        if t >= a.normalized_time && t <= b.normalized_time {
            let span = b.normalized_time - a.normalized_time;
            if span <= f32::EPSILON {
                return Some(b.semitone_offset);
            }
            let alpha = (t - a.normalized_time) / span;
            return Some(a.semitone_offset + (b.semitone_offset - a.semitone_offset) * alpha);
        }
    }
    Some(last.semitone_offset)
}
