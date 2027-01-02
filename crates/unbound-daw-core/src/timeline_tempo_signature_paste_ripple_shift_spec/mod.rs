use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_PPQ: u64 = 960;
const MIN_TEMPO_MILLI_BPM: u64 = 10_000;
const MAX_TEMPO_MILLI_BPM: u64 = 999_000;
const DEFAULT_TEMPO_MILLI_BPM: u64 = 120_000;
const MIN_NUMERATOR: u16 = 1;
const MAX_NUMERATOR: u16 = 64;
const MAX_DENOMINATOR: u16 = 64;
const DEFAULT_MAX_UNDO_DEPTH: usize = 64;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoSignaturePasteError {
    InvalidPpq {
        ppq: u64,
    },
    InvalidRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidTempoMilliBpm {
        milli_bpm: u64,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    TickOverflow {
        base_tick: u64,
        delta_tick: u64,
    },
    EmptyClipboard,
    IncompleteMeasureRejected {
        target_tick: u64,
        remainder_ticks: u64,
        measure_ticks: u64,
        at_head: bool,
    },
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    SelectionMismatch {
        clipboard: TrackSelection,
        requested: TrackSelection,
    },
    InvalidUndoDepth {
        depth: usize,
    },
}

impl fmt::Display for TempoSignaturePasteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符刻度数无效：{ppq}，必须为正数且可被 16 整除")
            }
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "复制区间无效：起点 {start_tick} 必须严格小于终点 {end_tick}"
                )
            }
            Self::InvalidTempoMilliBpm { milli_bpm } => {
                write!(
                    f,
                    "速度值超出允许范围：{milli_bpm}（允许范围 {MIN_TEMPO_MILLI_BPM}..={MAX_TEMPO_MILLI_BPM} 毫拍每分）"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{numerator}/{denominator}（分子须在 1..=64，分母须为 1..=64 的 2 的幂）"
                )
            }
            Self::TickOverflow {
                base_tick,
                delta_tick,
            } => {
                write!(f, "时间轴刻度计算溢出：基准 {base_tick}，增量 {delta_tick}")
            }
            Self::EmptyClipboard => {
                write!(f, "剪贴板为空，无法执行粘贴")
            }
            Self::IncompleteMeasureRejected {
                target_tick,
                remainder_ticks,
                measure_ticks,
                at_head,
            } => {
                let side = if *at_head { "起点" } else { "终点" };
                write!(
                    f,
                    "粘贴{side} {target_tick} 破坏小节完整性（当前偏移 {remainder_ticks}/{measure_ticks} 刻度），策略拒绝不完整小节"
                )
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "时间轴修订号冲突：期望 {expected}，当前实际为 {actual}")
            }
            Self::SelectionMismatch {
                clipboard,
                requested,
            } => {
                write!(
                    f,
                    "轨道选择不匹配：剪贴板为 {clipboard:?}，请求粘贴范围为 {requested:?}"
                )
            }
            Self::InvalidUndoDepth { depth } => {
                write!(f, "撤销栈深度上限无效：{depth}，必须大于 0")
            }
        }
    }
}

impl std::error::Error for TempoSignaturePasteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, TempoSignaturePasteError> {
        if start_tick >= end_tick {
            return Err(TempoSignaturePasteError::InvalidRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn len_ticks(self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoCurveKind {
    Step,
    Linear,
    Bezier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoPoint {
    pub tick: u64,
    pub milli_bpm: u64,
    pub curve: TempoCurveKind,
}

impl TempoPoint {
    pub fn new(
        tick: u64,
        milli_bpm: u64,
        curve: TempoCurveKind,
    ) -> Result<Self, TempoSignaturePasteError> {
        validate_tempo(milli_bpm)?;
        Ok(Self {
            tick,
            milli_bpm,
            curve,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TempoSignaturePasteError> {
        validate_signature(numerator, denominator)?;
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn measure_ticks(self, ppq: u64) -> Result<u64, TempoSignaturePasteError> {
        validate_ppq(ppq)?;
        validate_signature(self.numerator, self.denominator)?;
        let numerator_u128 = u128::from(self.numerator);
        let denominator_u128 = u128::from(self.denominator);
        let whole_note_ticks = u128::from(ppq).saturating_mul(4);
        let total = whole_note_ticks
            .saturating_mul(numerator_u128)
            .checked_div(denominator_u128)
            .ok_or(TempoSignaturePasteError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            })?;
        u64::try_from(total).map_err(|_| TempoSignaturePasteError::TickOverflow {
            base_tick: ppq,
            delta_tick: u64::from(self.numerator),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignaturePoint {
    pub tick: u64,
    pub signature: TimeSignature,
}

impl SignaturePoint {
    pub fn new(tick: u64, signature: TimeSignature) -> Result<Self, TempoSignaturePasteError> {
        validate_signature(signature.numerator, signature.denominator)?;
        Ok(Self { tick, signature })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackSelection {
    TempoOnly,
    SignatureOnly,
    Both,
}

impl TrackSelection {
    pub fn includes_tempo(self) -> bool {
        matches!(self, Self::TempoOnly | Self::Both)
    }

    pub fn includes_signature(self) -> bool {
        matches!(self, Self::SignatureOnly | Self::Both)
    }

    pub fn is_compatible_with(self, clipboard: Self) -> bool {
        let tempo_ok = !self.includes_tempo() || clipboard.includes_tempo();
        let sig_ok = !self.includes_signature() || clipboard.includes_signature();
        tempo_ok && sig_ok
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteMode {
    Overwrite,
    RippleInsert,
    MergeKeepTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncompleteMeasurePolicy {
    AllowIncomplete,
    PadTailWithCurrentSignature,
    PadBothHeadAndTail,
    RejectIncomplete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasurePaddingRecord {
    pub position_tick: u64,
    pub added_ticks: u64,
    pub reference_signature: TimeSignature,
    pub is_leading: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoSignatureClipboard {
    pub source_range: TickRange,
    pub duration_ticks: u64,
    pub selection: TrackSelection,
    pub tempo_points: Vec<TempoPoint>,
    pub signature_points: Vec<SignaturePoint>,
    pub anchor_tempo_milli_bpm: u64,
    pub anchor_signature: TimeSignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteOptions {
    pub target_tick: u64,
    pub selection: TrackSelection,
    pub mode: PasteMode,
    pub incomplete_policy: IncompleteMeasurePolicy,
    pub preserve_tick_zero_anchor: bool,
    pub preserve_outgoing_tempo_after_paste: bool,
    pub expected_revision: Option<u64>,
}

impl Default for PasteOptions {
    fn default() -> Self {
        Self {
            target_tick: 0,
            selection: TrackSelection::Both,
            mode: PasteMode::RippleInsert,
            incomplete_policy: IncompleteMeasurePolicy::PadTailWithCurrentSignature,
            preserve_tick_zero_anchor: true,
            preserve_outgoing_tempo_after_paste: true,
            expected_revision: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastePreview {
    pub effective_start_tick: u64,
    pub effective_end_tick: u64,
    pub leading_pad_ticks: u64,
    pub trailing_pad_ticks: u64,
    pub total_shift_ticks: u64,
    pub shifted_tempo_count: usize,
    pub shifted_signature_count: usize,
    pub inserted_tempo_count: usize,
    pub inserted_signature_count: usize,
    pub padding_records: Vec<MeasurePaddingRecord>,
    pub protected_anchor_kept: bool,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteReport {
    pub preview: PastePreview,
    pub new_revision: u64,
    pub audit_tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoSignatureTimeline {
    ppq: u64,
    revision: u64,
    tempo_map: BTreeMap<u64, TempoPoint>,
    signature_map: BTreeMap<u64, SignaturePoint>,
}

impl TempoSignatureTimeline {
    pub fn new(ppq: u64) -> Result<Self, TempoSignaturePasteError> {
        validate_ppq(ppq)?;
        let mut tempo_map = BTreeMap::new();
        tempo_map.insert(
            0,
            TempoPoint {
                tick: 0,
                milli_bpm: DEFAULT_TEMPO_MILLI_BPM,
                curve: TempoCurveKind::Step,
            },
        );
        let mut signature_map = BTreeMap::new();
        signature_map.insert(
            0,
            SignaturePoint {
                tick: 0,
                signature: TimeSignature::four_four(),
            },
        );
        Ok(Self {
            ppq,
            revision: 0,
            tempo_map,
            signature_map,
        })
    }

    pub fn with_default_ppq() -> Self {
        let mut tempo_map = BTreeMap::new();
        tempo_map.insert(
            0,
            TempoPoint {
                tick: 0,
                milli_bpm: DEFAULT_TEMPO_MILLI_BPM,
                curve: TempoCurveKind::Step,
            },
        );
        let mut signature_map = BTreeMap::new();
        signature_map.insert(
            0,
            SignaturePoint {
                tick: 0,
                signature: TimeSignature::four_four(),
            },
        );
        Self {
            ppq: DEFAULT_PPQ,
            revision: 0,
            tempo_map,
            signature_map,
        }
    }

    pub fn ppq(&self) -> u64 {
        self.ppq
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn tempo_points(&self) -> Vec<TempoPoint> {
        self.tempo_map.values().copied().collect()
    }

    pub fn signature_points(&self) -> Vec<SignaturePoint> {
        self.signature_map.values().copied().collect()
    }

    pub fn set_tempo(&mut self, point: TempoPoint) -> Result<(), TempoSignaturePasteError> {
        validate_tempo(point.milli_bpm)?;
        self.tempo_map.insert(point.tick, point);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_signature(&mut self, point: SignaturePoint) -> Result<(), TempoSignaturePasteError> {
        validate_signature(point.signature.numerator, point.signature.denominator)?;
        self.signature_map.insert(point.tick, point);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn active_tempo_at(&self, tick: u64) -> TempoPoint {
        if let Some((_, point)) = self.tempo_map.range(..=tick).next_back() {
            *point
        } else {
            TempoPoint {
                tick: 0,
                milli_bpm: DEFAULT_TEMPO_MILLI_BPM,
                curve: TempoCurveKind::Step,
            }
        }
    }

    pub fn active_signature_at(&self, tick: u64) -> SignaturePoint {
        if let Some((_, point)) = self.signature_map.range(..=tick).next_back() {
            *point
        } else {
            SignaturePoint {
                tick: 0,
                signature: TimeSignature::four_four(),
            }
        }
    }

    pub fn measure_offset_at(
        &self,
        tick: u64,
    ) -> Result<(u64, u64, TimeSignature), TempoSignaturePasteError> {
        let active = self.active_signature_at(tick);
        let measure_ticks = active.signature.measure_ticks(self.ppq)?;
        let elapsed = tick.saturating_sub(active.tick);
        let remainder = elapsed.checked_rem(measure_ticks).ok_or(
            TempoSignaturePasteError::InvalidTimeSignature {
                numerator: active.signature.numerator,
                denominator: active.signature.denominator,
            },
        )?;
        Ok((remainder, measure_ticks, active.signature))
    }

    pub fn copy_range(
        &self,
        range: TickRange,
        selection: TrackSelection,
    ) -> Result<TempoSignatureClipboard, TempoSignaturePasteError> {
        let anchor_tempo = self.active_tempo_at(range.start_tick);
        let anchor_sig = self.active_signature_at(range.start_tick);
        let mut tempo_points = Vec::new();
        let mut signature_points = Vec::new();

        if selection.includes_tempo() {
            for (tick, point) in self.tempo_map.range(range.start_tick..range.end_tick) {
                tempo_points.push(TempoPoint {
                    tick: tick.saturating_sub(range.start_tick),
                    milli_bpm: point.milli_bpm,
                    curve: point.curve,
                });
            }
        }

        if selection.includes_signature() {
            for (tick, point) in self.signature_map.range(range.start_tick..range.end_tick) {
                signature_points.push(SignaturePoint {
                    tick: tick.saturating_sub(range.start_tick),
                    signature: point.signature,
                });
            }
        }

        Ok(TempoSignatureClipboard {
            source_range: range,
            duration_ticks: range.len_ticks(),
            selection,
            tempo_points,
            signature_points,
            anchor_tempo_milli_bpm: anchor_tempo.milli_bpm,
            anchor_signature: anchor_sig.signature,
        })
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.ppq);
        hash = fnv1a_u64(hash, self.tempo_map.len() as u64);
        for (tick, point) in &self.tempo_map {
            hash = fnv1a_u64(hash, *tick);
            hash = fnv1a_u64(hash, point.milli_bpm);
            let curve_code = match point.curve {
                TempoCurveKind::Step => 0,
                TempoCurveKind::Linear => 1,
                TempoCurveKind::Bezier => 2,
            };
            hash = fnv1a_u64(hash, curve_code);
        }
        hash = fnv1a_u64(hash, self.signature_map.len() as u64);
        for (tick, point) in &self.signature_map {
            hash = fnv1a_u64(hash, *tick);
            hash = fnv1a_u64(hash, u64::from(point.signature.numerator));
            hash = fnv1a_u64(hash, u64::from(point.signature.denominator));
        }
        hash
    }

    pub fn simulate_paste(
        &self,
        clipboard: &TempoSignatureClipboard,
        options: &PasteOptions,
    ) -> Result<(Self, PastePreview, BTreeSet<String>), TempoSignaturePasteError> {
        if let Some(expected) = options.expected_revision
            && self.revision != expected
        {
            return Err(TempoSignaturePasteError::RevisionConflict {
                expected,
                actual: self.revision,
            });
        }
        if clipboard.duration_ticks == 0 {
            return Err(TempoSignaturePasteError::EmptyClipboard);
        }
        if !options.selection.is_compatible_with(clipboard.selection) {
            return Err(TempoSignaturePasteError::SelectionMismatch {
                clipboard: clipboard.selection,
                requested: options.selection,
            });
        }

        let mut audit_tags = BTreeSet::new();
        let mut padding_records = Vec::new();
        let (head_rem, head_measure_ticks, head_sig) =
            self.measure_offset_at(options.target_tick)?;

        let leading_pad_ticks = match options.incomplete_policy {
            IncompleteMeasurePolicy::RejectIncomplete => {
                if head_rem != 0 {
                    return Err(TempoSignaturePasteError::IncompleteMeasureRejected {
                        target_tick: options.target_tick,
                        remainder_ticks: head_rem,
                        measure_ticks: head_measure_ticks,
                        at_head: true,
                    });
                }
                0
            }
            IncompleteMeasurePolicy::PadBothHeadAndTail => {
                if head_rem != 0 {
                    let pad = head_measure_ticks.saturating_sub(head_rem);
                    padding_records.push(MeasurePaddingRecord {
                        position_tick: options.target_tick,
                        added_ticks: pad,
                        reference_signature: head_sig,
                        is_leading: true,
                    });
                    audit_tags.insert(String::from("前导小节自动补齐"));
                    pad
                } else {
                    0
                }
            }
            IncompleteMeasurePolicy::AllowIncomplete
            | IncompleteMeasurePolicy::PadTailWithCurrentSignature => 0,
        };

        let effective_start_tick = checked_add_tick(options.target_tick, leading_pad_ticks)?;
        let raw_end_tick = checked_add_tick(effective_start_tick, clipboard.duration_ticks)?;
        let outgoing_tempo = self.active_tempo_at(options.target_tick);
        let tail_signature = if options.selection.includes_signature() {
            clipboard
                .signature_points
                .last()
                .map(|p| p.signature)
                .unwrap_or(clipboard.anchor_signature)
        } else {
            self.active_signature_at(raw_end_tick).signature
        };
        let tail_sig_origin = if options.selection.includes_signature() {
            if let Some(last) = clipboard.signature_points.last() {
                checked_add_tick(effective_start_tick, last.tick)?
            } else {
                effective_start_tick
            }
        } else {
            self.active_signature_at(raw_end_tick).tick
        };
        let tail_measure_ticks = tail_signature.measure_ticks(self.ppq)?;
        let tail_elapsed = raw_end_tick.saturating_sub(tail_sig_origin);
        let tail_rem = tail_elapsed.checked_rem(tail_measure_ticks).ok_or(
            TempoSignaturePasteError::InvalidTimeSignature {
                numerator: tail_signature.numerator,
                denominator: tail_signature.denominator,
            },
        )?;

        let trailing_pad_ticks = match options.incomplete_policy {
            IncompleteMeasurePolicy::RejectIncomplete => {
                if tail_rem != 0 {
                    return Err(TempoSignaturePasteError::IncompleteMeasureRejected {
                        target_tick: raw_end_tick,
                        remainder_ticks: tail_rem,
                        measure_ticks: tail_measure_ticks,
                        at_head: false,
                    });
                }
                0
            }
            IncompleteMeasurePolicy::PadTailWithCurrentSignature
            | IncompleteMeasurePolicy::PadBothHeadAndTail => {
                if tail_rem != 0 {
                    let pad = tail_measure_ticks.saturating_sub(tail_rem);
                    padding_records.push(MeasurePaddingRecord {
                        position_tick: raw_end_tick,
                        added_ticks: pad,
                        reference_signature: tail_signature,
                        is_leading: false,
                    });
                    audit_tags.insert(String::from("尾部小节自动补齐"));
                    pad
                } else {
                    0
                }
            }
            IncompleteMeasurePolicy::AllowIncomplete => 0,
        };

        let effective_end_tick = checked_add_tick(raw_end_tick, trailing_pad_ticks)?;
        let total_span_ticks = effective_end_tick.saturating_sub(options.target_tick);
        let total_shift_ticks = match options.mode {
            PasteMode::RippleInsert => total_span_ticks,
            PasteMode::Overwrite | PasteMode::MergeKeepTarget => 0,
        };

        let mut next = self.clone();
        let mut shifted_tempo_count = 0usize;
        let mut shifted_signature_count = 0usize;
        let mut inserted_tempo_count = 0usize;
        let mut inserted_signature_count = 0usize;
        let mut protected_anchor_kept = false;

        if options.selection.includes_tempo() {
            let mut new_tempo_map = BTreeMap::new();
            for (tick, point) in &self.tempo_map {
                let tick_val = *tick;
                if tick_val == 0 && options.preserve_tick_zero_anchor {
                    new_tempo_map.insert(0, *point);
                    protected_anchor_kept = true;
                    continue;
                }
                match options.mode {
                    PasteMode::RippleInsert => {
                        if tick_val >= options.target_tick {
                            let shifted = checked_add_tick(tick_val, total_shift_ticks)?;
                            new_tempo_map.insert(
                                shifted,
                                TempoPoint {
                                    tick: shifted,
                                    milli_bpm: point.milli_bpm,
                                    curve: point.curve,
                                },
                            );
                            shifted_tempo_count = shifted_tempo_count.saturating_add(1);
                        } else {
                            new_tempo_map.insert(tick_val, *point);
                        }
                    }
                    PasteMode::Overwrite => {
                        if tick_val < effective_start_tick || tick_val >= effective_end_tick {
                            new_tempo_map.insert(tick_val, *point);
                        }
                    }
                    PasteMode::MergeKeepTarget => {
                        new_tempo_map.insert(tick_val, *point);
                    }
                }
            }

            if options.mode == PasteMode::RippleInsert {
                audit_tags.insert(String::from("速度轨波纹推移"));
            }

            for point in &clipboard.tempo_points {
                validate_tempo(point.milli_bpm)?;
                let dst_tick = checked_add_tick(effective_start_tick, point.tick)?;
                let blocked_by_anchor = dst_tick == 0
                    && options.preserve_tick_zero_anchor
                    && new_tempo_map.contains_key(&0);
                let blocked_by_merge = options.mode == PasteMode::MergeKeepTarget
                    && new_tempo_map.contains_key(&dst_tick);
                if !blocked_by_anchor && !blocked_by_merge {
                    new_tempo_map.insert(
                        dst_tick,
                        TempoPoint {
                            tick: dst_tick,
                            milli_bpm: point.milli_bpm,
                            curve: point.curve,
                        },
                    );
                    inserted_tempo_count = inserted_tempo_count.saturating_add(1);
                }
            }

            if options.preserve_outgoing_tempo_after_paste
                && options.mode != PasteMode::MergeKeepTarget
                && !new_tempo_map.contains_key(&effective_end_tick)
            {
                new_tempo_map.insert(
                    effective_end_tick,
                    TempoPoint {
                        tick: effective_end_tick,
                        milli_bpm: outgoing_tempo.milli_bpm,
                        curve: outgoing_tempo.curve,
                    },
                );
                audit_tags.insert(String::from("保留粘贴终点后继速度"));
            }

            next.tempo_map = new_tempo_map;
        }

        if options.selection.includes_signature() {
            let mut new_sig_map = BTreeMap::new();
            for (tick, point) in &self.signature_map {
                let tick_val = *tick;
                if tick_val == 0 && options.preserve_tick_zero_anchor {
                    new_sig_map.insert(0, *point);
                    protected_anchor_kept = true;
                    continue;
                }
                match options.mode {
                    PasteMode::RippleInsert => {
                        if tick_val >= options.target_tick {
                            let shifted = checked_add_tick(tick_val, total_shift_ticks)?;
                            new_sig_map.insert(
                                shifted,
                                SignaturePoint {
                                    tick: shifted,
                                    signature: point.signature,
                                },
                            );
                            shifted_signature_count = shifted_signature_count.saturating_add(1);
                        } else {
                            new_sig_map.insert(tick_val, *point);
                        }
                    }
                    PasteMode::Overwrite => {
                        if tick_val < effective_start_tick || tick_val >= effective_end_tick {
                            new_sig_map.insert(tick_val, *point);
                        }
                    }
                    PasteMode::MergeKeepTarget => {
                        new_sig_map.insert(tick_val, *point);
                    }
                }
            }

            if options.mode == PasteMode::RippleInsert {
                audit_tags.insert(String::from("拍号轨波纹推移"));
            }

            for point in &clipboard.signature_points {
                validate_signature(point.signature.numerator, point.signature.denominator)?;
                let dst_tick = checked_add_tick(effective_start_tick, point.tick)?;
                let blocked_by_anchor = dst_tick == 0
                    && options.preserve_tick_zero_anchor
                    && new_sig_map.contains_key(&0);
                let blocked_by_merge = options.mode == PasteMode::MergeKeepTarget
                    && new_sig_map.contains_key(&dst_tick);
                if !blocked_by_anchor && !blocked_by_merge {
                    new_sig_map.insert(
                        dst_tick,
                        SignaturePoint {
                            tick: dst_tick,
                            signature: point.signature,
                        },
                    );
                    inserted_signature_count = inserted_signature_count.saturating_add(1);
                }
            }

            next.signature_map = new_sig_map;
        }

        if protected_anchor_kept {
            audit_tags.insert(String::from("保护零刻度锚点"));
        }

        next.revision = self.revision.saturating_add(1);
        let fingerprint_fnv1a64 = next.fingerprint_fnv1a64();

        let preview = PastePreview {
            effective_start_tick,
            effective_end_tick,
            leading_pad_ticks,
            trailing_pad_ticks,
            total_shift_ticks,
            shifted_tempo_count,
            shifted_signature_count,
            inserted_tempo_count,
            inserted_signature_count,
            padding_records,
            protected_anchor_kept,
            fingerprint_fnv1a64,
        };

        Ok((next, preview, audit_tags))
    }
}

#[derive(Debug, Clone)]
pub struct PasteSession {
    timeline: TempoSignatureTimeline,
    undo_stack: Vec<TempoSignatureTimeline>,
    redo_stack: Vec<TempoSignatureTimeline>,
    max_undo_depth: usize,
}

impl PasteSession {
    pub fn new(
        timeline: TempoSignatureTimeline,
        max_undo_depth: usize,
    ) -> Result<Self, TempoSignaturePasteError> {
        if max_undo_depth == 0 {
            return Err(TempoSignaturePasteError::InvalidUndoDepth {
                depth: max_undo_depth,
            });
        }
        Ok(Self {
            timeline,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth,
        })
    }

    pub fn with_default_depth(timeline: TempoSignatureTimeline) -> Self {
        Self {
            timeline,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
        }
    }

    pub fn timeline(&self) -> &TempoSignatureTimeline {
        &self.timeline
    }

    pub fn timeline_mut(&mut self) -> &mut TempoSignatureTimeline {
        &mut self.timeline
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn preview_paste(
        &self,
        clipboard: &TempoSignatureClipboard,
        options: &PasteOptions,
    ) -> Result<PastePreview, TempoSignaturePasteError> {
        let (_, preview, _) = self.timeline.simulate_paste(clipboard, options)?;
        Ok(preview)
    }

    pub fn apply_paste(
        &mut self,
        clipboard: &TempoSignatureClipboard,
        options: &PasteOptions,
    ) -> Result<PasteReport, TempoSignaturePasteError> {
        let (next, preview, audit_tags) = self.timeline.simulate_paste(clipboard, options)?;
        if self.undo_stack.len() >= self.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.timeline.clone());
        self.redo_stack.clear();
        let new_revision = next.revision();
        self.timeline = next;
        Ok(PasteReport {
            preview,
            new_revision,
            audit_tags,
        })
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            let current = core::mem::replace(&mut self.timeline, prev);
            self.redo_stack.push(current);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            let current = core::mem::replace(&mut self.timeline, next);
            self.undo_stack.push(current);
            true
        } else {
            false
        }
    }
}

fn validate_ppq(ppq: u64) -> Result<(), TempoSignaturePasteError> {
    if ppq == 0 || !ppq.is_multiple_of(16) {
        return Err(TempoSignaturePasteError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_tempo(milli_bpm: u64) -> Result<(), TempoSignaturePasteError> {
    if !(MIN_TEMPO_MILLI_BPM..=MAX_TEMPO_MILLI_BPM).contains(&milli_bpm) {
        return Err(TempoSignaturePasteError::InvalidTempoMilliBpm { milli_bpm });
    }
    Ok(())
}

fn validate_signature(numerator: u16, denominator: u16) -> Result<(), TempoSignaturePasteError> {
    let valid_num = (MIN_NUMERATOR..=MAX_NUMERATOR).contains(&numerator);
    let valid_den =
        denominator >= 1 && denominator <= MAX_DENOMINATOR && denominator.is_power_of_two();
    if !valid_num || !valid_den {
        return Err(TempoSignaturePasteError::InvalidTimeSignature {
            numerator,
            denominator,
        });
    }
    Ok(())
}

fn checked_add_tick(base_tick: u64, delta_tick: u64) -> Result<u64, TempoSignaturePasteError> {
    base_tick
        .checked_add(delta_tick)
        .ok_or(TempoSignaturePasteError::TickOverflow {
            base_tick,
            delta_tick,
        })
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
