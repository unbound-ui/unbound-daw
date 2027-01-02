use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwingGridDivision {
    Sixteenth,
    Eighth,
}

impl SwingGridDivision {
    pub fn steps_per_quarter(self) -> u32 {
        match self {
            Self::Sixteenth => 4,
            Self::Eighth => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sixteenth => "16 分音符",
            Self::Eighth => "8 分音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPolicy {
    ClampToBarEnd,
    WrapToBarStart,
    PinBoundaryDownbeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingAdjustmentReason {
    OnbeatZeroOffset,
    OffbeatDelayed,
    OffbeatDelayCapped,
    BarBoundaryPinned,
    BarBoundarySnapped,
    BarEndClamped,
    WrappedToNextBarStart,
    UnchangedStraight,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SwingGridError {
    InvalidPpqn {
        ppqn: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidSwingPercent {
        percent: f64,
    },
    InvalidStrength {
        strength: f64,
    },
    GridNotDivisible {
        ppqn: u32,
        division: SwingGridDivision,
    },
    BarNotDivisible {
        ppqn: u32,
        numerator: u8,
        denominator: u8,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidTickWindow {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidSnapTolerance {
        tolerance_ticks: u64,
        max_allowed: u64,
    },
    EventTickOverflow,
}

impl fmt::Display for SwingGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpqn { ppqn } => {
                write!(f, "无效的 PPQN 基准值：{ppqn}，必须大于 0")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的拍号 {numerator}/{denominator}：分子须大于 0，分母须为 1 至 32 之间的 2 的幂"
                )
            }
            Self::InvalidSwingPercent { percent } => {
                write!(
                    f,
                    "无效的摇摆百分比：{percent}，必须为有限数值且位于 50.0% 至 75.0% 区间"
                )
            }
            Self::InvalidStrength { strength } => {
                write!(
                    f,
                    "无效的摇摆强度：{strength}，必须为有限数值且位于 0.0 至 1.0 区间"
                )
            }
            Self::GridNotDivisible { ppqn, division } => {
                write!(f, "PPQN={ppqn} 无法被 {} 网格步数整除", division.label_zh())
            }
            Self::BarNotDivisible {
                ppqn,
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "PPQN={ppqn} 在拍号 {numerator}/{denominator} 下无法得到整数小节 tick 长度"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符标识：{note_id}")
            }
            Self::InvalidTickWindow {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "无效的时间窗口：起始 tick ({start_tick}) 大于结束 tick ({end_tick})"
                )
            }
            Self::InvalidSnapTolerance {
                tolerance_ticks,
                max_allowed,
            } => {
                write!(
                    f,
                    "小节边界回正容差 {tolerance_ticks} 超过允许上限 {max_allowed}"
                )
            }
            Self::EventTickOverflow => write!(f, "音符时刻计算发生整数溢出"),
        }
    }
}

impl std::error::Error for SwingGridError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SwingGridError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn validate(&self) -> Result<(), SwingGridError> {
        let valid_den = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || !valid_den {
            return Err(SwingGridError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn bar_ticks(&self, ppqn: u32) -> Result<u64, SwingGridError> {
        if ppqn == 0 {
            return Err(SwingGridError::InvalidPpqn { ppqn });
        }
        self.validate()?;
        let numerator_ticks = u64::from(ppqn)
            .checked_mul(4)
            .and_then(|v| v.checked_mul(u64::from(self.numerator)))
            .ok_or(SwingGridError::EventTickOverflow)?;
        let den = u64::from(self.denominator);
        if numerator_ticks % den != 0 {
            return Err(SwingGridError::BarNotDivisible {
                ppqn,
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(numerator_ticks / den)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwingProfile {
    pub division: SwingGridDivision,
    pub swing_percent: f64,
    pub strength: f64,
    pub boundary_policy: BoundaryPolicy,
    pub max_offbeat_delay_ticks: Option<u64>,
    pub bar_boundary_tolerance_ticks: u64,
}

impl SwingProfile {
    pub fn new(
        division: SwingGridDivision,
        swing_percent: f64,
        strength: f64,
        boundary_policy: BoundaryPolicy,
        max_offbeat_delay_ticks: Option<u64>,
        bar_boundary_tolerance_ticks: u64,
    ) -> Result<Self, SwingGridError> {
        let profile = Self {
            division,
            swing_percent,
            strength,
            boundary_policy,
            max_offbeat_delay_ticks,
            bar_boundary_tolerance_ticks,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn straight(division: SwingGridDivision) -> Self {
        Self {
            division,
            swing_percent: 50.0,
            strength: 1.0,
            boundary_policy: BoundaryPolicy::PinBoundaryDownbeat,
            max_offbeat_delay_ticks: None,
            bar_boundary_tolerance_ticks: 0,
        }
    }

    pub fn triplet(division: SwingGridDivision) -> Self {
        Self {
            division,
            swing_percent: 200.0 / 3.0,
            strength: 1.0,
            boundary_policy: BoundaryPolicy::PinBoundaryDownbeat,
            max_offbeat_delay_ticks: None,
            bar_boundary_tolerance_ticks: 0,
        }
    }

    pub fn validate(&self) -> Result<(), SwingGridError> {
        if !self.swing_percent.is_finite() || !(50.0..=75.0).contains(&self.swing_percent) {
            return Err(SwingGridError::InvalidSwingPercent {
                percent: self.swing_percent,
            });
        }
        if !self.strength.is_finite() || !(0.0..=1.0).contains(&self.strength) {
            return Err(SwingGridError::InvalidStrength {
                strength: self.strength,
            });
        }
        Ok(())
    }

    pub fn effective_percent(&self) -> f64 {
        50.0 + (self.swing_percent - 50.0) * self.strength
    }

    pub fn effective_delay_ratio(&self) -> f64 {
        (self.effective_percent() - 50.0) / 50.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingClockGrid {
    pub ppqn: u32,
    pub time_signature: TimeSignature,
    pub division: SwingGridDivision,
    pub step_ticks: u64,
    pub pair_ticks: u64,
    pub bar_ticks: u64,
}

impl SwingClockGrid {
    pub fn new(
        ppqn: u32,
        time_signature: TimeSignature,
        division: SwingGridDivision,
    ) -> Result<Self, SwingGridError> {
        if ppqn == 0 {
            return Err(SwingGridError::InvalidPpqn { ppqn });
        }
        let steps_per_quarter = division.steps_per_quarter();
        if ppqn % steps_per_quarter != 0 {
            return Err(SwingGridError::GridNotDivisible { ppqn, division });
        }
        let bar_ticks = time_signature.bar_ticks(ppqn)?;
        let step_ticks = u64::from(ppqn / steps_per_quarter);
        let pair_ticks = step_ticks
            .checked_mul(2)
            .ok_or(SwingGridError::EventTickOverflow)?;
        Ok(Self {
            ppqn,
            time_signature,
            division,
            step_ticks,
            pair_ticks,
            bar_ticks,
        })
    }

    pub fn bar_index_and_offset(&self, tick: u64) -> (u64, u64) {
        (tick / self.bar_ticks, tick % self.bar_ticks)
    }

    pub fn bar_start_tick(&self, bar_index: u64) -> Result<u64, SwingGridError> {
        bar_index
            .checked_mul(self.bar_ticks)
            .ok_or(SwingGridError::EventTickOverflow)
    }

    pub fn bar_end_tick(&self, bar_index: u64) -> Result<u64, SwingGridError> {
        let start = self.bar_start_tick(bar_index)?;
        start
            .checked_add(self.bar_ticks)
            .ok_or(SwingGridError::EventTickOverflow)
    }

    pub fn is_bar_boundary(&self, tick: u64) -> bool {
        tick % self.bar_ticks == 0
    }

    pub fn is_offbeat_step(&self, step_in_bar: u64) -> bool {
        step_in_bar % 2 == 1
    }

    pub fn steps_per_bar(&self) -> u64 {
        self.bar_ticks / self.step_ticks
    }

    pub fn compute_raw_delay_ticks(
        &self,
        profile: &SwingProfile,
    ) -> Result<(u64, bool), SwingGridError> {
        profile.validate()?;
        let max_safe_delay = self.step_ticks.saturating_sub(1);
        let raw = (self.step_ticks as f64) * profile.effective_delay_ratio();
        let rounded = if raw <= 0.0 { 0 } else { raw.round() as u64 };
        let mut capped = false;
        let mut delay = rounded;
        if let Some(cap) = profile.max_offbeat_delay_ticks
            && delay > cap
        {
            delay = cap;
            capped = true;
        }
        if delay > max_safe_delay {
            delay = max_safe_delay;
            capped = true;
        }
        Ok((delay, capped))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwungNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub original_tick: u64,
    pub swung_tick: u64,
    pub delta_ticks: i64,
    pub duration_ticks: u64,
    pub bar_index: u64,
    pub step_in_bar: u64,
    pub is_offbeat: bool,
    pub reason: SwingAdjustmentReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarSwingSummary {
    pub bar_index: u64,
    pub total_notes: usize,
    pub delayed_offbeat_notes: usize,
    pub boundary_corrected_notes: usize,
    pub max_delay_ticks: u64,
    pub total_delay_ticks: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwingGridReport {
    pub ppqn: u32,
    pub division: SwingGridDivision,
    pub effective_percent: f64,
    pub nominal_delay_ticks: u64,
    pub events: Vec<SwungNoteEvent>,
    pub bar_summaries: BTreeMap<u64, BarSwingSummary>,
    pub affected_note_ids: BTreeSet<u64>,
    pub boundary_corrected_count: usize,
    pub offbeat_delayed_count: usize,
    pub onbeat_zero_offset_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwingGridEngine {
    pub grid: SwingClockGrid,
    pub profile: SwingProfile,
}

impl SwingGridEngine {
    pub fn new(
        ppqn: u32,
        time_signature: TimeSignature,
        profile: SwingProfile,
    ) -> Result<Self, SwingGridError> {
        profile.validate()?;
        let grid = SwingClockGrid::new(ppqn, time_signature, profile.division)?;
        let max_allowed = grid.step_ticks / 2;
        if profile.bar_boundary_tolerance_ticks > max_allowed {
            return Err(SwingGridError::InvalidSnapTolerance {
                tolerance_ticks: profile.bar_boundary_tolerance_ticks,
                max_allowed,
            });
        }
        Ok(Self { grid, profile })
    }

    pub fn evaluate_note(&self, event: &MidiNoteEvent) -> Result<SwungNoteEvent, SwingGridError> {
        let (bar_index, offset_in_bar) = self.grid.bar_index_and_offset(event.tick);
        let step_in_bar = offset_in_bar / self.grid.step_ticks;
        let is_offbeat = self.grid.is_offbeat_step(step_in_bar);
        let (delay_ticks, capped) = self.grid.compute_raw_delay_ticks(&self.profile)?;
        let tolerance = self.profile.bar_boundary_tolerance_ticks;

        if offset_in_bar == 0 {
            return Ok(SwungNoteEvent {
                note_id: event.note_id,
                channel: event.channel,
                pitch: event.pitch,
                original_tick: event.tick,
                swung_tick: event.tick,
                delta_ticks: 0,
                duration_ticks: event.duration_ticks,
                bar_index,
                step_in_bar,
                is_offbeat: false,
                reason: SwingAdjustmentReason::BarBoundaryPinned,
            });
        }

        if tolerance > 0 {
            let dist_to_start = offset_in_bar;
            let dist_to_end = self.grid.bar_ticks - offset_in_bar;
            if dist_to_start <= tolerance {
                let snapped_tick = self.grid.bar_start_tick(bar_index)?;
                let delta = signed_delta(event.tick, snapped_tick)?;
                return Ok(SwungNoteEvent {
                    note_id: event.note_id,
                    channel: event.channel,
                    pitch: event.pitch,
                    original_tick: event.tick,
                    swung_tick: snapped_tick,
                    delta_ticks: delta,
                    duration_ticks: event.duration_ticks,
                    bar_index,
                    step_in_bar: 0,
                    is_offbeat: false,
                    reason: SwingAdjustmentReason::BarBoundarySnapped,
                });
            }
            if dist_to_end <= tolerance {
                let next_bar_start = self.grid.bar_end_tick(bar_index)?;
                let delta = signed_delta(event.tick, next_bar_start)?;
                return Ok(SwungNoteEvent {
                    note_id: event.note_id,
                    channel: event.channel,
                    pitch: event.pitch,
                    original_tick: event.tick,
                    swung_tick: next_bar_start,
                    delta_ticks: delta,
                    duration_ticks: event.duration_ticks,
                    bar_index: bar_index + 1,
                    step_in_bar: 0,
                    is_offbeat: false,
                    reason: SwingAdjustmentReason::BarBoundarySnapped,
                });
            }
        }

        if delay_ticks == 0 {
            return Ok(SwungNoteEvent {
                note_id: event.note_id,
                channel: event.channel,
                pitch: event.pitch,
                original_tick: event.tick,
                swung_tick: event.tick,
                delta_ticks: 0,
                duration_ticks: event.duration_ticks,
                bar_index,
                step_in_bar,
                is_offbeat,
                reason: SwingAdjustmentReason::UnchangedStraight,
            });
        }

        if !is_offbeat {
            return Ok(SwungNoteEvent {
                note_id: event.note_id,
                channel: event.channel,
                pitch: event.pitch,
                original_tick: event.tick,
                swung_tick: event.tick,
                delta_ticks: 0,
                duration_ticks: event.duration_ticks,
                bar_index,
                step_in_bar,
                is_offbeat: false,
                reason: SwingAdjustmentReason::OnbeatZeroOffset,
            });
        }

        let bar_end = self.grid.bar_end_tick(bar_index)?;
        let candidate_tick = event
            .tick
            .checked_add(delay_ticks)
            .ok_or(SwingGridError::EventTickOverflow)?;

        let (swung_tick, reason, final_bar_index, final_step) = if candidate_tick >= bar_end {
            match self.profile.boundary_policy {
                BoundaryPolicy::ClampToBarEnd => {
                    let clamped = bar_end.saturating_sub(1);
                    (
                        clamped,
                        SwingAdjustmentReason::BarEndClamped,
                        bar_index,
                        step_in_bar,
                    )
                }
                BoundaryPolicy::WrapToBarStart => (
                    bar_end,
                    SwingAdjustmentReason::WrappedToNextBarStart,
                    bar_index + 1,
                    0,
                ),
                BoundaryPolicy::PinBoundaryDownbeat => {
                    let clamped = bar_end.saturating_sub(1);
                    (
                        clamped,
                        SwingAdjustmentReason::BarEndClamped,
                        bar_index,
                        step_in_bar,
                    )
                }
            }
        } else if capped {
            (
                candidate_tick,
                SwingAdjustmentReason::OffbeatDelayCapped,
                bar_index,
                step_in_bar,
            )
        } else {
            (
                candidate_tick,
                SwingAdjustmentReason::OffbeatDelayed,
                bar_index,
                step_in_bar,
            )
        };

        let delta = signed_delta(event.tick, swung_tick)?;
        Ok(SwungNoteEvent {
            note_id: event.note_id,
            channel: event.channel,
            pitch: event.pitch,
            original_tick: event.tick,
            swung_tick,
            delta_ticks: delta,
            duration_ticks: event.duration_ticks,
            bar_index: final_bar_index,
            step_in_bar: final_step,
            is_offbeat,
            reason,
        })
    }

    pub fn evaluate_batch(
        &self,
        events: &[MidiNoteEvent],
    ) -> Result<SwingGridReport, SwingGridError> {
        let mut seen_ids = BTreeSet::new();
        let mut swung_events = Vec::with_capacity(events.len());
        let mut bar_summaries: BTreeMap<u64, BarSwingSummary> = BTreeMap::new();
        let mut affected_note_ids = BTreeSet::new();
        let mut boundary_corrected_count = 0usize;
        let mut offbeat_delayed_count = 0usize;
        let mut onbeat_zero_offset_count = 0usize;

        let (nominal_delay_ticks, _) = self.grid.compute_raw_delay_ticks(&self.profile)?;

        for ev in events {
            if !seen_ids.insert(ev.note_id) {
                return Err(SwingGridError::DuplicateNoteId {
                    note_id: ev.note_id,
                });
            }
            let swung = self.evaluate_note(ev)?;
            if swung.delta_ticks != 0 {
                affected_note_ids.insert(swung.note_id);
            }

            let abs_delta = swung.delta_ticks.unsigned_abs();
            let is_boundary_corrected = matches!(
                swung.reason,
                SwingAdjustmentReason::BarBoundarySnapped
                    | SwingAdjustmentReason::BarEndClamped
                    | SwingAdjustmentReason::WrappedToNextBarStart
            );
            let is_offbeat_delayed = matches!(
                swung.reason,
                SwingAdjustmentReason::OffbeatDelayed | SwingAdjustmentReason::OffbeatDelayCapped
            );

            if is_boundary_corrected {
                boundary_corrected_count += 1;
            }
            if is_offbeat_delayed {
                offbeat_delayed_count += 1;
            }
            if matches!(
                swung.reason,
                SwingAdjustmentReason::OnbeatZeroOffset
                    | SwingAdjustmentReason::BarBoundaryPinned
                    | SwingAdjustmentReason::UnchangedStraight
            ) {
                onbeat_zero_offset_count += 1;
            }

            let entry = bar_summaries
                .entry(swung.bar_index)
                .or_insert(BarSwingSummary {
                    bar_index: swung.bar_index,
                    total_notes: 0,
                    delayed_offbeat_notes: 0,
                    boundary_corrected_notes: 0,
                    max_delay_ticks: 0,
                    total_delay_ticks: 0,
                });
            entry.total_notes += 1;
            if is_offbeat_delayed {
                entry.delayed_offbeat_notes += 1;
            }
            if is_boundary_corrected {
                entry.boundary_corrected_notes += 1;
            }
            if abs_delta > entry.max_delay_ticks {
                entry.max_delay_ticks = abs_delta;
            }
            entry.total_delay_ticks = entry.total_delay_ticks.saturating_add(abs_delta);

            swung_events.push(swung);
        }

        swung_events.sort_by_key(|ev| (ev.swung_tick, ev.note_id));

        Ok(SwingGridReport {
            ppqn: self.grid.ppqn,
            division: self.grid.division,
            effective_percent: self.profile.effective_percent(),
            nominal_delay_ticks,
            events: swung_events,
            bar_summaries,
            affected_note_ids,
            boundary_corrected_count,
            offbeat_delayed_count,
            onbeat_zero_offset_count,
        })
    }

    pub fn evaluate_window(
        &self,
        events: &[MidiNoteEvent],
        start_tick: u64,
        end_tick: u64,
    ) -> Result<SwingGridReport, SwingGridError> {
        if start_tick > end_tick {
            return Err(SwingGridError::InvalidTickWindow {
                start_tick,
                end_tick,
            });
        }
        let filtered: Vec<MidiNoteEvent> = events
            .iter()
            .copied()
            .filter(|ev| ev.tick >= start_tick && ev.tick <= end_tick)
            .collect();
        self.evaluate_batch(&filtered)
    }

    pub fn preview_step_delays(
        &self,
        bar_index: u64,
    ) -> Result<Vec<(u64, u64, i64, bool)>, SwingGridError> {
        let bar_start = self.grid.bar_start_tick(bar_index)?;
        let steps = self.grid.steps_per_bar();
        let mut out = Vec::with_capacity(steps as usize);
        for step in 0..steps {
            let base_tick = bar_start
                .checked_add(
                    step.checked_mul(self.grid.step_ticks)
                        .ok_or(SwingGridError::EventTickOverflow)?,
                )
                .ok_or(SwingGridError::EventTickOverflow)?;
            let ev = MidiNoteEvent {
                note_id: step,
                channel: 0,
                pitch: 60,
                tick: base_tick,
                duration_ticks: self.grid.step_ticks,
            };
            let swung = self.evaluate_note(&ev)?;
            out.push((
                base_tick,
                swung.swung_tick,
                swung.delta_ticks,
                swung.is_offbeat,
            ));
        }
        Ok(out)
    }
}

fn signed_delta(original: u64, adjusted: u64) -> Result<i64, SwingGridError> {
    if adjusted >= original {
        i64::try_from(adjusted - original).map_err(|_| SwingGridError::EventTickOverflow)
    } else {
        let mag =
            i64::try_from(original - adjusted).map_err(|_| SwingGridError::EventTickOverflow)?;
        Ok(-mag)
    }
}

#[cfg(test)]
mod tests;
