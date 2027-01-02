use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmfV2Error {
    UnsupportedVersion {
        major: u16,
        minor: u16,
    },
    InvalidEditRate {
        numerator: u64,
        denominator: u64,
    },
    InvalidSampleRate {
        hz: u32,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateMobId {
        mob_id: String,
    },
    DuplicateTrackIndex {
        track_index: u32,
    },
    DuplicateClipId {
        clip_id: String,
    },
    UnknownMobId {
        clip_id: String,
        mob_id: String,
    },
    UnknownClipFadeRef {
        track_index: u32,
        clip_id: String,
    },
    InvalidDescriptor {
        mob_id: String,
        reason: String,
    },
    InvalidClipDuration {
        clip_id: String,
    },
    InvalidGainValue {
        clip_id: String,
        gain_db_tenths: i32,
    },
    InvalidFadeTension {
        clip_id: String,
        tension_bp: u32,
    },
    InvalidFadeNormalizedPos {
        pos: String,
    },
    SourceOffsetOutOfBounds {
        clip_id: String,
        mob_id: String,
        required_end_samples: u64,
        available_samples: u64,
    },
    FadeExceedsClipLength {
        clip_id: String,
        fade_total_samples: u64,
        clip_length_samples: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    EmptyComposition,
}

impl fmt::Display for OmfV2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedVersion { major, minor } => {
                write!(f, "不支持的 OMF 版本 {major}.{minor}，仅支持主版本 2")
            }
            Self::InvalidEditRate {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的编辑帧率 {numerator}/{denominator}，分子与分母必须大于 0"
                )
            }
            Self::InvalidSampleRate { hz } => {
                write!(f, "无效的采样率 {hz} Hz，必须在 8000 到 384000 之间")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段不能为空：{field}")
            }
            Self::DuplicateMobId { mob_id } => {
                write!(f, "媒体描述符存在重复 Mob ID：{mob_id}")
            }
            Self::DuplicateTrackIndex { track_index } => {
                write!(f, "合成工程存在重复轨道编号：{track_index}")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "轨道素材存在重复片段 ID：{clip_id}")
            }
            Self::UnknownMobId { clip_id, mob_id } => {
                write!(
                    f,
                    "片段 {clip_id} 引用了不存在的媒体描述符 Mob ID：{mob_id}"
                )
            }
            Self::UnknownClipFadeRef {
                track_index,
                clip_id,
            } => {
                write!(
                    f,
                    "轨道 {track_index} 的淡变配置引用了不存在的片段 ID：{clip_id}"
                )
            }
            Self::InvalidDescriptor { mob_id, reason } => {
                write!(f, "媒体描述符 {mob_id} 校验失败：{reason}")
            }
            Self::InvalidClipDuration { clip_id } => {
                write!(f, "片段 {clip_id} 的时长必须大于 0")
            }
            Self::InvalidGainValue {
                clip_id,
                gain_db_tenths,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 的增益值 {gain_db_tenths} 超出允许范围（-960 到 240，单位 0.1 dB）"
                )
            }
            Self::InvalidFadeTension {
                clip_id,
                tension_bp,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 的淡变曲线张力 {tension_bp} 超出允许范围（0 到 10000 基点）"
                )
            }
            Self::InvalidFadeNormalizedPos { pos } => {
                write!(f, "无效的淡变归一化位置：{pos}")
            }
            Self::SourceOffsetOutOfBounds {
                clip_id,
                mob_id,
                required_end_samples,
                available_samples,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 引用媒体 {mob_id} 越界：结束采样点 {required_end_samples} 大于媒体总采样点 {available_samples}"
                )
            }
            Self::FadeExceedsClipLength {
                clip_id,
                fade_total_samples,
                clip_length_samples,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 的淡入与淡出总采样点 {fade_total_samples} 超过片段长度 {clip_length_samples}"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "时间换算发生整数溢出：{context}")
            }
            Self::EmptyComposition => {
                write!(f, "OMF 合成工程不包含任何轨道")
            }
        }
    }
}

impl core::error::Error for OmfV2Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoundingMode {
    Floor,
    Ceil,
    NearestHalfUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OmfEditRate {
    pub numerator: u64,
    pub denominator: u64,
}

impl OmfEditRate {
    pub fn validate(&self) -> Result<(), OmfV2Error> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(OmfV2Error::InvalidEditRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn units_to_samples(
        &self,
        units: u64,
        target_sample_rate_hz: u32,
        rounding: RoundingMode,
    ) -> Result<u64, OmfV2Error> {
        self.validate()?;
        if !(8_000..=384_000).contains(&target_sample_rate_hz) {
            return Err(OmfV2Error::InvalidSampleRate {
                hz: target_sample_rate_hz,
            });
        }
        let num = u128::from(units)
            .checked_mul(u128::from(target_sample_rate_hz))
            .and_then(|v| v.checked_mul(u128::from(self.denominator)))
            .ok_or(OmfV2Error::ArithmeticOverflow {
                context: "分子乘积溢出",
            })?;
        let den = u128::from(self.numerator);
        let q = num / den;
        let rem = num % den;
        let adjusted = match rounding {
            RoundingMode::Floor => q,
            RoundingMode::Ceil => {
                if rem > 0 {
                    q.checked_add(1).ok_or(OmfV2Error::ArithmeticOverflow {
                        context: "向上取整溢出",
                    })?
                } else {
                    q
                }
            }
            RoundingMode::NearestHalfUp => {
                if rem.saturating_mul(2) >= den {
                    q.checked_add(1).ok_or(OmfV2Error::ArithmeticOverflow {
                        context: "四舍五入溢出",
                    })?
                } else {
                    q
                }
            }
        };
        u64::try_from(adjusted).map_err(|_| OmfV2Error::ArithmeticOverflow {
            context: "采样点超出 u64 范围",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OmfMediaKind {
    Wav,
    Aiff,
    Sd2,
    RawPcm,
    ExternalReference,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmfMediaDescriptor {
    pub mob_id: String,
    pub media_kind: OmfMediaKind,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channels: u16,
    pub total_samples: u64,
    pub origin_timecode_units: u64,
    pub locator_hint: String,
    pub is_embedded: bool,
}

impl OmfMediaDescriptor {
    pub fn validate(&self) -> Result<(), OmfV2Error> {
        if self.mob_id.trim().is_empty() {
            return Err(OmfV2Error::EmptyIdentifier { field: "mob_id" });
        }
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(OmfV2Error::InvalidSampleRate {
                hz: self.sample_rate_hz,
            });
        }
        if !matches!(self.bit_depth, 8 | 16 | 24 | 32) {
            return Err(OmfV2Error::InvalidDescriptor {
                mob_id: self.mob_id.clone(),
                reason: format!("不支持的位深 {} bit，仅支持 8/16/24/32", self.bit_depth),
            });
        }
        if self.channels == 0 || self.channels > 64 {
            return Err(OmfV2Error::InvalidDescriptor {
                mob_id: self.mob_id.clone(),
                reason: format!("声道数 {} 超出允许范围 1..=64", self.channels),
            });
        }
        if self.total_samples == 0 {
            return Err(OmfV2Error::InvalidDescriptor {
                mob_id: self.mob_id.clone(),
                reason: "媒体总采样点必须大于 0".to_string(),
            });
        }
        if !self.is_embedded && self.locator_hint.trim().is_empty() {
            return Err(OmfV2Error::InvalidDescriptor {
                mob_id: self.mob_id.clone(),
                reason: "外链媒体必须提供 locator_hint 路径提示".to_string(),
            });
        }
        Ok(())
    }

    pub fn resampled_total_samples(
        &self,
        target_sample_rate_hz: u32,
        rounding: RoundingMode,
    ) -> Result<u64, OmfV2Error> {
        if self.sample_rate_hz == target_sample_rate_hz {
            return Ok(self.total_samples);
        }
        let ratio = OmfEditRate {
            numerator: u64::from(self.sample_rate_hz),
            denominator: 1,
        };
        ratio.units_to_samples(self.total_samples, target_sample_rate_hz, rounding)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OmfFadeCurveKind {
    Linear,
    EqualPower,
    ExponentialIn,
    ExponentialOut,
    SCurve,
    Logarithmic,
    CosineHalf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OmfFadeSpec {
    pub kind: OmfFadeCurveKind,
    pub duration_units: u64,
    pub curve_tension_bp: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmfClipFades {
    pub fade_in: Option<OmfFadeSpec>,
    pub fade_out: Option<OmfFadeSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmfSourceClip {
    pub clip_id: String,
    pub mob_id: String,
    pub source_offset_units: u64,
    pub length_units: u64,
    pub timeline_start_units: u64,
    pub slot_index: u32,
    pub gain_db_tenths: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmfTrackSpec {
    pub track_index: u32,
    pub track_name: String,
    pub channel_count: u16,
    pub clips: Vec<OmfSourceClip>,
    pub fades: BTreeMap<String, OmfClipFades>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmfCompositionSpec {
    pub version_major: u16,
    pub version_minor: u16,
    pub composition_name: String,
    pub edit_rate: OmfEditRate,
    pub target_sample_rate_hz: u32,
    pub rounding: RoundingMode,
    pub descriptors: Vec<OmfMediaDescriptor>,
    pub tracks: Vec<OmfTrackSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedFadePlan {
    pub kind: OmfFadeCurveKind,
    pub duration_samples: u64,
    pub curve_tension_bp: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedClipPlan {
    pub clip_id: String,
    pub mob_id: String,
    pub slot_index: u32,
    pub source_offset_samples: u64,
    pub timeline_start_samples: u64,
    pub timeline_end_samples: u64,
    pub length_samples: u64,
    pub gain_db_tenths: i32,
    pub fade_in: Option<ResolvedFadePlan>,
    pub fade_out: Option<ResolvedFadePlan>,
    pub needs_resample: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedTrackPlan {
    pub track_index: u32,
    pub track_name: String,
    pub channel_count: u16,
    pub clips: Vec<ImportedClipPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadePair {
    pub track_index: u32,
    pub outgoing_clip_id: String,
    pub incoming_clip_id: String,
    pub overlap_start_samples: u64,
    pub overlap_end_samples: u64,
    pub overlap_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedDawProjectPlan {
    pub composition_name: String,
    pub target_sample_rate_hz: u32,
    pub total_duration_samples: u64,
    pub total_clip_count: usize,
    pub embedded_mob_ids: BTreeSet<String>,
    pub external_mob_ids: BTreeSet<String>,
    pub tracks: BTreeMap<u32, ImportedTrackPlan>,
    pub crossfade_pairs: Vec<CrossfadePair>,
    pub audit_summary: String,
}

pub fn evaluate_fade_gain(
    kind: OmfFadeCurveKind,
    normalized_pos: f64,
    curve_tension_bp: u32,
    is_fade_out: bool,
) -> Result<f64, OmfV2Error> {
    if !normalized_pos.is_finite() {
        return Err(OmfV2Error::InvalidFadeNormalizedPos {
            pos: format!("{normalized_pos}"),
        });
    }
    if curve_tension_bp > 10_000 {
        return Err(OmfV2Error::InvalidFadeTension {
            clip_id: "curve_eval".to_string(),
            tension_bp: curve_tension_bp,
        });
    }
    let clamped = normalized_pos.clamp(0.0, 1.0);
    let t = if is_fade_out { 1.0 - clamped } else { clamped };
    let tension = f64::from(curve_tension_bp) / 10_000.0;
    let raw = match kind {
        OmfFadeCurveKind::Linear => t,
        OmfFadeCurveKind::EqualPower => (t * core::f64::consts::FRAC_PI_2).sin(),
        OmfFadeCurveKind::ExponentialIn => {
            let exp = 1.5 + tension * 3.0;
            t.powf(exp)
        }
        OmfFadeCurveKind::ExponentialOut => {
            let exp = 1.5 + tension * 3.0;
            1.0 - (1.0 - t).powf(exp)
        }
        OmfFadeCurveKind::SCurve => {
            let base = t * t * (3.0 - 2.0 * t);
            t + (base - t) * (0.5 + tension * 0.5)
        }
        OmfFadeCurveKind::Logarithmic => {
            let scale = 1.0 + tension * 9.0;
            (1.0 + t * scale).ln() / (1.0 + scale).ln()
        }
        OmfFadeCurveKind::CosineHalf => 0.5 * (1.0 - (t * core::f64::consts::PI).cos()),
    };
    Ok(raw.clamp(0.0, 1.0))
}

fn resolve_fade(
    clip_id: &str,
    spec: Option<OmfFadeSpec>,
    edit_rate: OmfEditRate,
    target_sample_rate_hz: u32,
    rounding: RoundingMode,
) -> Result<Option<ResolvedFadePlan>, OmfV2Error> {
    let Some(fade) = spec else {
        return Ok(None);
    };
    if fade.curve_tension_bp > 10_000 {
        return Err(OmfV2Error::InvalidFadeTension {
            clip_id: clip_id.to_string(),
            tension_bp: fade.curve_tension_bp,
        });
    }
    let duration_samples =
        edit_rate.units_to_samples(fade.duration_units, target_sample_rate_hz, rounding)?;
    Ok(Some(ResolvedFadePlan {
        kind: fade.kind,
        duration_samples,
        curve_tension_bp: fade.curve_tension_bp,
    }))
}

pub fn import_omf_v2_composition(
    spec: &OmfCompositionSpec,
) -> Result<ImportedDawProjectPlan, OmfV2Error> {
    if spec.version_major != 2 {
        return Err(OmfV2Error::UnsupportedVersion {
            major: spec.version_major,
            minor: spec.version_minor,
        });
    }
    if spec.composition_name.trim().is_empty() {
        return Err(OmfV2Error::EmptyIdentifier {
            field: "composition_name",
        });
    }
    spec.edit_rate.validate()?;
    if !(8_000..=384_000).contains(&spec.target_sample_rate_hz) {
        return Err(OmfV2Error::InvalidSampleRate {
            hz: spec.target_sample_rate_hz,
        });
    }
    if spec.tracks.is_empty() {
        return Err(OmfV2Error::EmptyComposition);
    }

    let mut descriptor_map: BTreeMap<String, &OmfMediaDescriptor> = BTreeMap::new();
    let mut embedded_mob_ids: BTreeSet<String> = BTreeSet::new();
    let mut external_mob_ids: BTreeSet<String> = BTreeSet::new();
    for desc in &spec.descriptors {
        desc.validate()?;
        if descriptor_map.contains_key(&desc.mob_id) {
            return Err(OmfV2Error::DuplicateMobId {
                mob_id: desc.mob_id.clone(),
            });
        }
        descriptor_map.insert(desc.mob_id.clone(), desc);
        if desc.is_embedded {
            embedded_mob_ids.insert(desc.mob_id.clone());
        } else {
            external_mob_ids.insert(desc.mob_id.clone());
        }
    }

    let mut imported_tracks: BTreeMap<u32, ImportedTrackPlan> = BTreeMap::new();
    let mut seen_clip_ids: BTreeSet<String> = BTreeSet::new();
    let mut crossfade_pairs: Vec<CrossfadePair> = Vec::new();
    let mut total_duration_samples: u64 = 0;
    let mut total_clip_count: usize = 0;

    for track in &spec.tracks {
        if track.track_name.trim().is_empty() {
            return Err(OmfV2Error::EmptyIdentifier {
                field: "track_name",
            });
        }
        if imported_tracks.contains_key(&track.track_index) {
            return Err(OmfV2Error::DuplicateTrackIndex {
                track_index: track.track_index,
            });
        }

        let track_clip_ids: BTreeSet<&str> =
            track.clips.iter().map(|c| c.clip_id.as_str()).collect();
        for fade_clip_id in track.fades.keys() {
            if !track_clip_ids.contains(fade_clip_id.as_str()) {
                return Err(OmfV2Error::UnknownClipFadeRef {
                    track_index: track.track_index,
                    clip_id: fade_clip_id.clone(),
                });
            }
        }

        let mut resolved_clips: Vec<ImportedClipPlan> = Vec::with_capacity(track.clips.len());
        for clip in &track.clips {
            if clip.clip_id.trim().is_empty() {
                return Err(OmfV2Error::EmptyIdentifier { field: "clip_id" });
            }
            if !seen_clip_ids.insert(clip.clip_id.clone()) {
                return Err(OmfV2Error::DuplicateClipId {
                    clip_id: clip.clip_id.clone(),
                });
            }
            if clip.length_units == 0 {
                return Err(OmfV2Error::InvalidClipDuration {
                    clip_id: clip.clip_id.clone(),
                });
            }
            if !(-960..=240).contains(&clip.gain_db_tenths) {
                return Err(OmfV2Error::InvalidGainValue {
                    clip_id: clip.clip_id.clone(),
                    gain_db_tenths: clip.gain_db_tenths,
                });
            }
            let Some(desc) = descriptor_map.get(&clip.mob_id) else {
                return Err(OmfV2Error::UnknownMobId {
                    clip_id: clip.clip_id.clone(),
                    mob_id: clip.mob_id.clone(),
                });
            };

            let source_offset_samples = spec.edit_rate.units_to_samples(
                clip.source_offset_units,
                spec.target_sample_rate_hz,
                spec.rounding,
            )?;
            let length_samples = spec.edit_rate.units_to_samples(
                clip.length_units,
                spec.target_sample_rate_hz,
                spec.rounding,
            )?;
            if length_samples == 0 {
                return Err(OmfV2Error::InvalidClipDuration {
                    clip_id: clip.clip_id.clone(),
                });
            }
            let timeline_start_samples = spec.edit_rate.units_to_samples(
                clip.timeline_start_units,
                spec.target_sample_rate_hz,
                spec.rounding,
            )?;
            let timeline_end_samples = timeline_start_samples.checked_add(length_samples).ok_or(
                OmfV2Error::ArithmeticOverflow {
                    context: "片段时间轴结束点溢出",
                },
            )?;

            let required_end_samples = source_offset_samples.checked_add(length_samples).ok_or(
                OmfV2Error::ArithmeticOverflow {
                    context: "媒体源素材结束点溢出",
                },
            )?;
            let available_samples =
                desc.resampled_total_samples(spec.target_sample_rate_hz, spec.rounding)?;
            if required_end_samples > available_samples {
                return Err(OmfV2Error::SourceOffsetOutOfBounds {
                    clip_id: clip.clip_id.clone(),
                    mob_id: clip.mob_id.clone(),
                    required_end_samples,
                    available_samples,
                });
            }

            let clip_fades = track.fades.get(&clip.clip_id);
            let fade_in = resolve_fade(
                &clip.clip_id,
                clip_fades.and_then(|f| f.fade_in),
                spec.edit_rate,
                spec.target_sample_rate_hz,
                spec.rounding,
            )?;
            let fade_out = resolve_fade(
                &clip.clip_id,
                clip_fades.and_then(|f| f.fade_out),
                spec.edit_rate,
                spec.target_sample_rate_hz,
                spec.rounding,
            )?;

            let fade_in_samples = fade_in.as_ref().map_or(0, |f| f.duration_samples);
            let fade_out_samples = fade_out.as_ref().map_or(0, |f| f.duration_samples);
            let fade_total_samples = fade_in_samples.checked_add(fade_out_samples).ok_or(
                OmfV2Error::ArithmeticOverflow {
                    context: "淡变总时长溢出",
                },
            )?;
            if fade_total_samples > length_samples {
                return Err(OmfV2Error::FadeExceedsClipLength {
                    clip_id: clip.clip_id.clone(),
                    fade_total_samples,
                    clip_length_samples: length_samples,
                });
            }

            total_duration_samples = total_duration_samples.max(timeline_end_samples);
            total_clip_count += 1;

            resolved_clips.push(ImportedClipPlan {
                clip_id: clip.clip_id.clone(),
                mob_id: clip.mob_id.clone(),
                slot_index: clip.slot_index,
                source_offset_samples,
                timeline_start_samples,
                timeline_end_samples,
                length_samples,
                gain_db_tenths: clip.gain_db_tenths,
                fade_in,
                fade_out,
                needs_resample: desc.sample_rate_hz != spec.target_sample_rate_hz,
            });
        }

        resolved_clips.sort_by_key(|c| (c.timeline_start_samples, c.slot_index));
        for pair in resolved_clips.windows(2) {
            let prev = &pair[0];
            let next = &pair[1];
            if prev.timeline_end_samples > next.timeline_start_samples {
                let overlap_start = next.timeline_start_samples;
                let overlap_end = prev.timeline_end_samples.min(next.timeline_end_samples);
                let overlap_samples = overlap_end.saturating_sub(overlap_start);
                if overlap_samples > 0 {
                    crossfade_pairs.push(CrossfadePair {
                        track_index: track.track_index,
                        outgoing_clip_id: prev.clip_id.clone(),
                        incoming_clip_id: next.clip_id.clone(),
                        overlap_start_samples: overlap_start,
                        overlap_end_samples: overlap_end,
                        overlap_samples,
                    });
                }
            }
        }

        imported_tracks.insert(
            track.track_index,
            ImportedTrackPlan {
                track_index: track.track_index,
                track_name: track.track_name.clone(),
                channel_count: track.channel_count,
                clips: resolved_clips,
            },
        );
    }

    let audit_summary = format!(
        "合成工程 {}：{} 条轨道，{} 个片段，总时长 {} 采样点，内嵌媒体 {} 项，外链媒体 {} 项，重叠交叉淡变 {} 对",
        spec.composition_name,
        imported_tracks.len(),
        total_clip_count,
        total_duration_samples,
        embedded_mob_ids.len(),
        external_mob_ids.len(),
        crossfade_pairs.len()
    );

    Ok(ImportedDawProjectPlan {
        composition_name: spec.composition_name.clone(),
        target_sample_rate_hz: spec.target_sample_rate_hz,
        total_duration_samples,
        total_clip_count,
        embedded_mob_ids,
        external_mob_ids,
        tracks: imported_tracks,
        crossfade_pairs,
        audit_summary,
    })
}

pub fn build_audit_digest(plan: &ImportedDawProjectPlan) -> BTreeMap<u32, usize> {
    let mut digest = BTreeMap::new();
    for (track_index, track) in &plan.tracks {
        digest.insert(*track_index, track.clips.len());
    }
    digest
}

#[cfg(test)]
mod tests;
