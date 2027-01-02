use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_RAW: u16 = 16_383;
const MAX_7BIT: u8 = 0x7F;
const MCU_STRIPS: u8 = 8;
const MCU_MASTER_IDX: u8 = 8;
const MCU_TOUCH_BASE: u8 = 104;
const MCU_TOUCH_MASTER: u8 = 112;
const HUI_LSB_BASE: u8 = 0x20;
const HUI_ZONE_CC: u8 = 0x0F;
const HUI_PORT_CC: u8 = 0x2F;
const HUI_PORT_PRESS: u8 = 0x40;
const MAX_UNITS: usize = 4;
const STRIPS_PER_UNIT: usize = 8;

fn ok_raw(v: u16) -> Result<u16, FaderError> {
    if v <= MAX_RAW {
        Ok(v)
    } else {
        Err(FaderError::OutOfRange(
            "14位弯音推子值",
            v as usize,
            "0..=16383",
        ))
    }
}

fn ok_u8(f: &'static str, v: u8, max: u8, r: &'static str) -> Result<u8, FaderError> {
    if v <= max {
        Ok(v)
    } else {
        Err(FaderError::OutOfRange(f, v as usize, r))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlProtocol {
    Mcu,
    Hui,
}

impl ControlProtocol {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Mcu => "Mackie Control (MCU)",
            Self::Hui => "Human User Interface (HUI)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderTarget {
    ChannelStrip(u8),
    Master,
}

impl FaderTarget {
    pub fn from_mcu_index(i: u8) -> Result<Self, FaderError> {
        match i {
            0..=7 => Ok(Self::ChannelStrip(i)),
            8 => Ok(Self::Master),
            _ => Err(FaderError::OutOfRange("MCU推子索引", i as usize, "0..=8")),
        }
    }

    pub fn from_hui_channel(ch: u8) -> Result<Self, FaderError> {
        ok_u8("HUI通道索引", ch, 7, "0..=7").map(Self::ChannelStrip)
    }

    pub fn mcu_index(self) -> u8 {
        match self {
            Self::ChannelStrip(ch) => ch,
            Self::Master => MCU_MASTER_IDX,
        }
    }

    pub fn channel_index(self) -> Option<u8> {
        match self {
            Self::ChannelStrip(ch) => Some(ch),
            Self::Master => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchState {
    Released,
    Touched,
}

impl TouchState {
    fn from_pressed(pressed: bool) -> Self {
        if pressed {
            Self::Touched
        } else {
            Self::Released
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiMessage {
    pub status: u8,
    pub data1: u8,
    pub data2: u8,
}

impl MidiMessage {
    pub fn from_bytes(b: [u8; 3]) -> Result<Self, FaderError> {
        if b[0] < 0x80 || b[1] > MAX_7BIT || b[2] > MAX_7BIT {
            return Err(FaderError::InvalidMidiFrame(b[0], b[1], b[2]));
        }
        Ok(Self {
            status: b[0],
            data1: b[1],
            data2: b[2],
        })
    }

    pub fn to_bytes(self) -> [u8; 3] {
        [self.status, self.data1, self.data2]
    }

    fn mk(k: u8, ch: u8, d1: u8, d2: u8) -> Result<Self, FaderError> {
        Ok(Self {
            status: k | ok_u8("MIDI通道", ch, 15, "0..=15")?,
            data1: ok_u8("MIDI数据1", d1, MAX_7BIT, "0..=127")?,
            data2: ok_u8("MIDI数据2", d2, MAX_7BIT, "0..=127")?,
        })
    }

    pub fn pitch_bend(ch: u8, raw: u16) -> Result<Self, FaderError> {
        let r = ok_raw(raw)?;
        Self::mk(0xE0, ch, (r & 0x7F) as u8, ((r >> 7) & 0x7F) as u8)
    }

    pub fn note_on(ch: u8, n: u8, v: u8) -> Result<Self, FaderError> {
        Self::mk(0x90, ch, n, v)
    }

    pub fn note_off(ch: u8, n: u8, v: u8) -> Result<Self, FaderError> {
        Self::mk(0x80, ch, n, v)
    }

    pub fn control_change(ch: u8, cc: u8, v: u8) -> Result<Self, FaderError> {
        Self::mk(0xB0, ch, cc, v)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FaderError {
    OutOfRange(&'static str, usize, &'static str),
    InvalidMidiFrame(u8, u8, u8),
    InvalidDbValue(f64),
    InvalidConfig(String),
    UnsupportedProtocol(ControlProtocol, &'static str),
}

impl fmt::Display for FaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange(k, v, r) => write!(f, "{}越界：收到 {}，有效范围 {}", k, v, r),
            Self::InvalidMidiFrame(s, a, b) => {
                write!(f, "MIDI 帧非法：0x{:02X} [0x{:02X}, 0x{:02X}]", s, a, b)
            }
            Self::InvalidDbValue(db) => write!(f, "分贝或增益非法：{}，须为有限实数", db),
            Self::InvalidConfig(msg) => write!(f, "控制面配置无效：{}", msg),
            Self::UnsupportedProtocol(p, d) => write!(f, "协议 {} 不支持：{}", p.display_name(), d),
        }
    }
}

impl Error for FaderError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaderDb {
    NegInf,
    Decibels(f64),
}

impl FaderDb {
    pub fn as_option_db(self) -> Option<f64> {
        match self {
            Self::NegInf => None,
            Self::Decibels(db) => Some(db),
        }
    }

    pub fn to_linear_gain(self) -> f64 {
        match self {
            Self::NegInf => 0.0,
            Self::Decibels(db) => 10.0_f64.powf(db / 20.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderTaper {
    pub min_db: f64,
    pub max_db: f64,
    pub unity_normalized: f64,
    pub lower_curve_exponent: f64,
    pub neg_inf_raw_threshold: u16,
}

impl FaderTaper {
    pub fn standard_mcu_hui() -> Self {
        Self {
            min_db: -90.0,
            max_db: 10.0,
            unity_normalized: 0.75,
            lower_curve_exponent: 2.2,
            neg_inf_raw_threshold: 16,
        }
    }

    pub fn validate(self) -> Result<Self, FaderError> {
        if !self.min_db.is_finite() || self.min_db >= 0.0 {
            return Err(FaderError::InvalidDbValue(self.min_db));
        }
        if !self.max_db.is_finite() || self.max_db <= 0.0 {
            return Err(FaderError::InvalidDbValue(self.max_db));
        }
        if !(0.05..=0.95).contains(&self.unity_normalized)
            || !(1.0..=6.0).contains(&self.lower_curve_exponent)
            || self.neg_inf_raw_threshold > 512
        {
            return Err(FaderError::InvalidConfig("推子对数映射参数非法".into()));
        }
        Ok(self)
    }

    pub fn unity_raw(self) -> u16 {
        (self.unity_normalized * f64::from(MAX_RAW)).round() as u16
    }

    pub fn raw_to_db(self, raw: u16) -> Result<FaderDb, FaderError> {
        let raw = ok_raw(raw)?;
        if raw <= self.neg_inf_raw_threshold {
            return Ok(FaderDb::NegInf);
        }
        let (n, f, u) = (
            f64::from(raw) / f64::from(MAX_RAW),
            f64::from(self.neg_inf_raw_threshold) / f64::from(MAX_RAW),
            self.unity_normalized,
        );
        let db = if n <= u {
            let t = ((n - f) / (u - f).max(1.0e-6)).clamp(0.0, 1.0);
            self.min_db * (1.0 - t).powf(self.lower_curve_exponent)
        } else {
            ((n - u) / (1.0 - u).max(1.0e-6)).clamp(0.0, 1.0) * self.max_db
        };
        Ok(FaderDb::Decibels(db))
    }

    pub fn db_to_raw(self, db: FaderDb) -> Result<u16, FaderError> {
        let FaderDb::Decibels(v) = db else {
            return Ok(0);
        };
        if !v.is_finite() {
            return Err(FaderError::InvalidDbValue(v));
        }
        if v <= self.min_db {
            return Ok(0);
        }
        if v >= self.max_db {
            return Ok(MAX_RAW);
        }
        let (f, u) = (
            f64::from(self.neg_inf_raw_threshold) / f64::from(MAX_RAW),
            self.unity_normalized,
        );
        let norm = if v <= 0.0 {
            let p = (v / self.min_db)
                .clamp(0.0, 1.0)
                .powf(1.0 / self.lower_curve_exponent);
            f + (1.0 - p) * (u - f)
        } else {
            u + (v / self.max_db).clamp(0.0, 1.0) * (1.0 - u)
        };
        Ok((norm.clamp(0.0, 1.0) * f64::from(MAX_RAW)).round() as u16)
    }

    pub fn apply_db_offset(self, base: u16, delta: f64) -> Result<u16, FaderError> {
        if !delta.is_finite() {
            return Err(FaderError::InvalidDbValue(delta));
        }
        let FaderDb::Decibels(db) = self.raw_to_db(base)? else {
            return Ok(0);
        };
        let next = (db + delta).clamp(self.min_db, self.max_db);
        if next <= self.min_db {
            Ok(0)
        } else {
            self.db_to_raw(FaderDb::Decibels(next))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodedFaderEvent {
    FaderMoved {
        target: FaderTarget,
        raw_14bit: u16,
    },
    TouchChanged {
        target: FaderTarget,
        state: TouchState,
    },
}

#[derive(Debug, Clone, Copy, Default)]
pub struct McuCodec;

impl McuCodec {
    pub fn encode_fader(target: FaderTarget, raw: u16) -> Result<MidiMessage, FaderError> {
        MidiMessage::pitch_bend(ok_u8("MCU推子索引", target.mcu_index(), 8, "0..=8")?, raw)
    }

    pub fn encode_touch(target: FaderTarget, state: TouchState) -> Result<MidiMessage, FaderError> {
        let i = ok_u8("MCU推子索引", target.mcu_index(), 8, "0..=8")?;
        MidiMessage::note_on(
            0,
            MCU_TOUCH_BASE + i,
            u8::from(state == TouchState::Touched) * 0x7F,
        )
    }

    pub fn decode(msg: MidiMessage) -> Result<Option<DecodedFaderEvent>, FaderError> {
        let (k, ch) = (msg.status & 0xF0, msg.status & 0x0F);
        if k == 0xE0 && ch <= MCU_MASTER_IDX {
            let target = FaderTarget::from_mcu_index(ch)?;
            let raw_14bit = (u16::from(msg.data2) << 7) | u16::from(msg.data1);
            return Ok(Some(DecodedFaderEvent::FaderMoved { target, raw_14bit }));
        }
        if matches!(k, 0x90 | 0x80)
            && ch == 0
            && (MCU_TOUCH_BASE..=MCU_TOUCH_MASTER).contains(&msg.data1)
        {
            let target = FaderTarget::from_mcu_index(msg.data1 - MCU_TOUCH_BASE)?;
            let state = TouchState::from_pressed(k == 0x90 && msg.data2 > 0);
            return Ok(Some(DecodedFaderEvent::TouchChanged { target, state }));
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HuiCodec {
    pending_msb: BTreeMap<u8, u8>,
    selected_zone: Option<u8>,
}

impl HuiCodec {
    pub fn reset(&mut self) {
        self.pending_msb.clear();
        self.selected_zone = None;
    }

    pub fn encode_fader(ch: u8, raw: u16) -> Result<[MidiMessage; 2], FaderError> {
        let ch = ok_u8("HUI通道索引", ch, 7, "0..=7")?;
        let r = ok_raw(raw)?;
        let msb = MidiMessage::control_change(0, ch, ((r >> 7) & 0x7F) as u8)?;
        let lsb = MidiMessage::control_change(0, HUI_LSB_BASE + ch, (r & 0x7F) as u8)?;
        Ok([msb, lsb])
    }

    pub fn encode_touch(ch: u8, state: TouchState) -> Result<[MidiMessage; 2], FaderError> {
        let ch = ok_u8("HUI区域编号", ch, 7, "0..=7")?;
        let port = u8::from(state == TouchState::Touched) * HUI_PORT_PRESS;
        Ok([
            MidiMessage::control_change(0, HUI_ZONE_CC, ch)?,
            MidiMessage::control_change(0, HUI_PORT_CC, port)?,
        ])
    }

    pub fn decode(&mut self, msg: MidiMessage) -> Result<Option<DecodedFaderEvent>, FaderError> {
        if msg.status != 0xB0 {
            return Ok(None);
        }
        let (cc, val) = (msg.data1, msg.data2);
        if cc < MCU_STRIPS {
            self.pending_msb.insert(cc, val);
        } else if (HUI_LSB_BASE..HUI_LSB_BASE + MCU_STRIPS).contains(&cc) {
            let ch = cc - HUI_LSB_BASE;
            let msb = self.pending_msb.get(&ch).copied().unwrap_or(0);
            let target = FaderTarget::from_hui_channel(ch)?;
            let raw_14bit = (u16::from(msb) << 7) | u16::from(val);
            return Ok(Some(DecodedFaderEvent::FaderMoved { target, raw_14bit }));
        } else if cc == HUI_ZONE_CC {
            self.selected_zone = (val < MCU_STRIPS).then_some(val);
        } else if cc == HUI_PORT_CC && (val & 0x0F) == 0 {
            if let Some(z) = self.selected_zone {
                let target = FaderTarget::from_hui_channel(z)?;
                let state = TouchState::from_pressed((val & HUI_PORT_PRESS) != 0);
                return Ok(Some(DecodedFaderEvent::TouchChanged { target, state }));
            }
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlideCurve {
    Linear,
    EaseOutCubic,
    SCurve,
}

impl GlideCurve {
    pub fn evaluate(self, t: f64) -> f64 {
        let c = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => c,
            Self::EaseOutCubic => 1.0 - (1.0 - c).powi(3),
            Self::SCurve => c * c * (3.0 - 2.0 * c),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FaderSmoother {
    active: bool,
    start_raw: u16,
    target_raw: u16,
    start_ms: u64,
    dur_ms: u64,
    curve: Option<GlideCurve>,
}

impl FaderSmoother {
    pub fn start_glide(
        &mut self,
        s: u16,
        e: u16,
        now: u64,
        dur: u64,
        c: GlideCurve,
    ) -> Result<(), FaderError> {
        self.start_raw = ok_raw(s)?;
        self.target_raw = ok_raw(e)?;
        self.start_ms = now;
        self.curve = Some(c);
        self.active = dur > 0 && s != e;
        self.dur_ms = if self.active { dur } else { 0 };
        Ok(())
    }

    pub fn sample(&mut self, now: u64) -> Option<u16> {
        if !self.active {
            return None;
        }
        let dt = now.saturating_sub(self.start_ms);
        if dt >= self.dur_ms {
            self.active = false;
            return Some(self.target_raw);
        }
        let k = self
            .curve
            .unwrap_or(GlideCurve::EaseOutCubic)
            .evaluate(dt as f64 / self.dur_ms as f64);
        let s = f64::from(self.start_raw);
        let v = (s + (f64::from(self.target_raw) - s) * k).round();
        Some(v.clamp(0.0, f64::from(MAX_RAW)) as u16)
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationMode {
    Read,
    Touch,
    Latch,
    Trim,
    Write,
}

impl AutomationMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Read => "读取 (Read)",
            Self::Touch => "触摸写入 (Touch)",
            Self::Latch => "锁存写入 (Latch)",
            Self::Trim => "微调偏移 (Trim)",
            Self::Write => "全量覆写 (Write)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationWritePhase {
    Idle,
    Writing,
    Latched,
    ReturningToAutomation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotorSuppressionReason {
    None,
    UserTouching,
    TouchReleaseDebounce,
    EchoGuardWindow,
    DeadbandFiltered,
    RateLimited,
    ActiveWritePass,
}

impl MotorSuppressionReason {
    pub fn description(self) -> &'static str {
        match self {
            Self::None => "允许下发马达定位指令",
            Self::UserTouching => "检测到手指触摸推子，已屏蔽马达反馈防止打手",
            Self::TouchReleaseDebounce => "处于离手防抖保护窗口，暂缓驱动马达",
            Self::EchoGuardWindow => "处于 MIDI 回声保护窗口，已抑制环路反射",
            Self::DeadbandFiltered => "目标位移未超过死区阈值，跳过冗余马达指令",
            Self::RateLimited => "未达最小马达下发间隔，已执行节流限速",
            Self::ActiveWritePass => "当前处于自动化写入阶段，屏蔽回放马达回写",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotorProtectionConfig {
    pub touch_release_debounce_ms: u64,
    pub echo_guard_ms: u64,
    pub deadband_raw: u16,
    pub min_motor_interval_ms: u64,
    pub return_glide_ms: u64,
    pub zero_reset_glide_ms: u64,
    pub return_curve: GlideCurve,
    pub fight_detect_threshold_raw: u16,
}

impl Default for MotorProtectionConfig {
    fn default() -> Self {
        Self {
            touch_release_debounce_ms: 45,
            echo_guard_ms: 60,
            deadband_raw: 24,
            min_motor_interval_ms: 8,
            return_glide_ms: 280,
            zero_reset_glide_ms: 220,
            return_curve: GlideCurve::EaseOutCubic,
            fight_detect_threshold_raw: 192,
        }
    }
}

impl MotorProtectionConfig {
    pub fn validate(self) -> Result<Self, FaderError> {
        if self.deadband_raw > 1024
            || self.fight_detect_threshold_raw < 32
            || self.return_glide_ms > 5_000
            || self.zero_reset_glide_ms > 5_000
        {
            return Err(FaderError::InvalidConfig("马达保护或平滑参数越界".into()));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationDiagnostic {
    pub code: &'static str,
    pub message: String,
    pub timestamp_ms: u64,
    pub track_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackAutomationStep {
    pub effective_raw: u16,
    pub effective_db: FaderDb,
    pub write_automation_raw: Option<u16>,
    pub motor_target_raw: Option<u16>,
    pub suppression: MotorSuppressionReason,
    pub phase: AutomationWritePhase,
    pub diagnostic: Option<AutomationDiagnostic>,
}

#[derive(Debug, Clone)]
pub struct ChannelAutomationEngine {
    track: usize,
    mode: AutomationMode,
    pub phase: AutomationWritePhase,
    playing: bool,
    pub touched: bool,
    last_release_ms: Option<u64>,
    current_raw: u16,
    trim_anchor: Option<u16>,
    pub trim_offset_db: f64,
    last_sent_raw: Option<u16>,
    last_sent_ms: Option<u64>,
    smoother: FaderSmoother,
    taper: FaderTaper,
    cfg: MotorProtectionConfig,
}

impl ChannelAutomationEngine {
    pub fn new(
        track: usize,
        init: u16,
        taper: FaderTaper,
        cfg: MotorProtectionConfig,
    ) -> Result<Self, FaderError> {
        Ok(Self {
            track,
            mode: AutomationMode::Read,
            phase: AutomationWritePhase::Idle,
            playing: false,
            touched: false,
            last_release_ms: None,
            current_raw: ok_raw(init)?,
            trim_anchor: None,
            trim_offset_db: 0.0,
            last_sent_raw: None,
            last_sent_ms: None,
            smoother: FaderSmoother::default(),
            taper: taper.validate()?,
            cfg: cfg.validate()?,
        })
    }

    fn step_ok(
        &self,
        raw: u16,
        w: Option<u16>,
        m: Option<u16>,
        s: MotorSuppressionReason,
    ) -> Result<TrackAutomationStep, FaderError> {
        Ok(TrackAutomationStep {
            effective_raw: raw,
            effective_db: self.taper.raw_to_db(raw)?,
            write_automation_raw: w,
            motor_target_raw: m,
            suppression: s,
            phase: self.phase,
            diagnostic: None,
        })
    }

    fn step_diag(
        &self,
        s: MotorSuppressionReason,
        code: &'static str,
        msg: String,
        ts: u64,
    ) -> Result<TrackAutomationStep, FaderError> {
        let mut st = self.step_ok(self.current_raw, None, None, s)?;
        st.diagnostic = Some(AutomationDiagnostic {
            code,
            message: msg,
            timestamp_ms: ts,
            track_index: Some(self.track),
        });
        Ok(st)
    }

    pub fn set_mode(&mut self, mode: AutomationMode, now: u64) {
        self.mode = mode;
        if mode == AutomationMode::Read {
            self.phase = AutomationWritePhase::Idle;
            self.trim_anchor = None;
            self.trim_offset_db = 0.0;
        } else if mode == AutomationMode::Write && self.playing {
            self.phase = AutomationWritePhase::Writing;
            self.smoother.active = false;
        } else if mode != AutomationMode::Latch && self.phase == AutomationWritePhase::Latched {
            self.phase = AutomationWritePhase::Idle;
            self.last_release_ms = Some(now);
        }
    }

    pub fn set_transport_playing(&mut self, playing: bool) {
        self.playing = playing;
        if !playing {
            self.phase = AutomationWritePhase::Idle;
            self.trim_anchor = None;
            self.smoother.active = false;
        } else if self.mode == AutomationMode::Write
            || (self.touched && self.mode != AutomationMode::Read)
        {
            self.phase = AutomationWritePhase::Writing;
            self.last_release_ms = None;
            self.smoother.active = false;
        }
    }

    pub fn clear_latch(&mut self, pb: u16, now: u64) -> Result<(), FaderError> {
        if self.phase == AutomationWritePhase::Latched {
            self.phase = AutomationWritePhase::ReturningToAutomation;
            self.glide(pb, now, self.cfg.return_glide_ms)?;
        }
        Ok(())
    }

    pub fn trigger_return_to_zero(&mut self, target: u16, now: u64) -> Result<(), FaderError> {
        self.phase = AutomationWritePhase::ReturningToAutomation;
        self.trim_offset_db = 0.0;
        self.trim_anchor = None;
        self.glide(target, now, self.cfg.zero_reset_glide_ms)
    }

    fn glide(&mut self, dst: u16, now: u64, dur: u64) -> Result<(), FaderError> {
        self.smoother.start_glide(
            self.current_raw,
            ok_raw(dst)?,
            now,
            dur,
            self.cfg.return_curve,
        )
    }

    pub fn record_motor_sent(&mut self, raw: u16, now: u64) {
        self.last_sent_raw = Some(raw);
        self.last_sent_ms = Some(now);
    }

    pub fn on_touch_changed(
        &mut self,
        state: TouchState,
        pb: u16,
        now: u64,
    ) -> Result<TrackAutomationStep, FaderError> {
        let pb = ok_raw(pb)?;
        if state == TouchState::Touched {
            self.touched = true;
            self.last_release_ms = None;
            self.smoother.active = false;
            if self.mode == AutomationMode::Read {
                let m = format!("轨道 {} 读取模式手触屏蔽马达防打手", self.track);
                return self.step_diag(
                    MotorSuppressionReason::UserTouching,
                    "MOTOR_SUPPRESS_TOUCH_READ",
                    m,
                    now,
                );
            }
            if self.mode == AutomationMode::Trim {
                self.trim_anchor = Some(self.current_raw);
            }
            if self.playing {
                self.phase = AutomationWritePhase::Writing;
            }
            let w = (self.phase == AutomationWritePhase::Writing).then_some(self.current_raw);
            return self.step_ok(
                self.current_raw,
                w,
                None,
                MotorSuppressionReason::UserTouching,
            );
        }
        self.touched = false;
        self.last_release_ms = Some(now);
        self.trim_anchor = None;
        self.phase = match self.mode {
            AutomationMode::Touch if self.phase == AutomationWritePhase::Writing => {
                self.glide(pb, now, self.cfg.return_glide_ms)?;
                AutomationWritePhase::ReturningToAutomation
            }
            AutomationMode::Latch
                if self.phase == AutomationWritePhase::Writing && self.playing =>
            {
                AutomationWritePhase::Latched
            }
            AutomationMode::Trim if self.playing => AutomationWritePhase::Latched,
            AutomationMode::Write if self.playing => AutomationWritePhase::Writing,
            _ => AutomationWritePhase::Idle,
        };
        self.step_ok(
            self.current_raw,
            None,
            None,
            MotorSuppressionReason::TouchReleaseDebounce,
        )
    }

    pub fn on_fader_input(
        &mut self,
        raw: u16,
        pb: u16,
        now: u64,
    ) -> Result<TrackAutomationStep, FaderError> {
        let (raw, pb) = (ok_raw(raw)?, ok_raw(pb)?);
        if !self.touched {
            if let (Some(sr), Some(sm)) = (self.last_sent_raw, self.last_sent_ms) {
                let (dt, diff) = (now.saturating_sub(sm), sr.abs_diff(raw));
                if dt <= self.cfg.echo_guard_ms && diff <= self.cfg.deadband_raw {
                    let m = format!(
                        "轨道 {} 在 {}ms 回声窗忽略反射（偏差 {}）",
                        self.track, dt, diff
                    );
                    return self.step_diag(
                        MotorSuppressionReason::EchoGuardWindow,
                        "ECHO_LOOP_SUPPRESSED",
                        m,
                        now,
                    );
                }
                if dt <= self.cfg.echo_guard_ms && diff >= self.cfg.fight_detect_threshold_raw {
                    let m = format!(
                        "轨道 {} 检测到反向阻力（偏差 {}），停机防打手",
                        self.track, diff
                    );
                    return self.step_diag(
                        MotorSuppressionReason::UserTouching,
                        "MOTOR_RESISTANCE_DETECTED",
                        m,
                        now,
                    );
                }
            }
        }
        self.smoother.active = false;
        let mut write = None;
        let eff = match self.mode {
            AutomationMode::Read => {
                if self.touched {
                    self.current_raw = raw;
                }
                self.current_raw
            }
            AutomationMode::Trim => {
                let fl = self.taper.min_db;
                let a = self
                    .taper
                    .raw_to_db(self.trim_anchor.unwrap_or(self.current_raw))?
                    .as_option_db()
                    .unwrap_or(fl);
                let b = self.taper.raw_to_db(raw)?.as_option_db().unwrap_or(fl);
                self.trim_offset_db = b - a;
                let v = self.taper.apply_db_offset(pb, self.trim_offset_db)?;
                self.current_raw = v;
                if self.playing && (self.touched || self.phase == AutomationWritePhase::Latched) {
                    write = Some(v);
                }
                v
            }
            m => {
                self.current_raw = raw;
                let latch_ok =
                    m == AutomationMode::Latch && self.phase == AutomationWritePhase::Latched;
                if self.playing && (self.touched || m == AutomationMode::Write || latch_ok) {
                    if self.touched || m == AutomationMode::Write {
                        self.phase = AutomationWritePhase::Writing;
                    }
                    write = Some(raw);
                }
                raw
            }
        };
        let supp = if self.touched {
            MotorSuppressionReason::UserTouching
        } else if write.is_some() {
            MotorSuppressionReason::ActiveWritePass
        } else {
            MotorSuppressionReason::None
        };
        self.step_ok(eff, write, None, supp)
    }

    pub fn on_playback_tick(
        &mut self,
        pb: u16,
        now: u64,
    ) -> Result<TrackAutomationStep, FaderError> {
        let pb = ok_raw(pb)?;
        let mut write = None;
        let active_latched = matches!(
            self.phase,
            AutomationWritePhase::Writing | AutomationWritePhase::Latched
        );
        let desired = match self.mode {
            AutomationMode::Read => self.sample_glide(pb, now, false),
            AutomationMode::Touch
                if self.phase == AutomationWritePhase::Writing && self.playing =>
            {
                write = Some(self.current_raw);
                self.current_raw
            }
            AutomationMode::Touch | AutomationMode::Latch
                if self.phase == AutomationWritePhase::ReturningToAutomation =>
            {
                self.smoother.target_raw = pb;
                let v = self.sample_glide(pb, now, true);
                if self.playing && self.mode == AutomationMode::Touch {
                    write = Some(v);
                }
                v
            }
            AutomationMode::Latch if self.playing && active_latched => {
                write = Some(self.current_raw);
                self.current_raw
            }
            AutomationMode::Trim if !self.smoother.active => {
                let v = self.taper.apply_db_offset(pb, self.trim_offset_db)?;
                if self.playing && active_latched {
                    write = Some(v);
                }
                v
            }
            AutomationMode::Write if self.playing => {
                self.phase = AutomationWritePhase::Writing;
                write = Some(self.current_raw);
                self.current_raw
            }
            _ => self.sample_glide(pb, now, true),
        };
        self.current_raw = desired;
        let (motor, supp) = self.eval_motor(desired, now);
        self.step_ok(desired, write, motor, supp)
    }

    fn sample_glide(&mut self, fb: u16, now: u64, reset: bool) -> u16 {
        let v = if self.smoother.active {
            self.smoother.sample(now).unwrap_or(fb)
        } else {
            fb
        };
        if reset
            && !self.smoother.active
            && self.phase == AutomationWritePhase::ReturningToAutomation
        {
            self.phase = AutomationWritePhase::Idle;
        }
        v
    }

    fn eval_motor(&self, desired: u16, now: u64) -> (Option<u16>, MotorSuppressionReason) {
        let within = |opt: Option<u64>, lim: u64| opt.is_some_and(|t| now.saturating_sub(t) < lim);
        if self.touched {
            (None, MotorSuppressionReason::UserTouching)
        } else if within(self.last_release_ms, self.cfg.touch_release_debounce_ms) {
            (None, MotorSuppressionReason::TouchReleaseDebounce)
        } else if self.phase == AutomationWritePhase::Writing && self.mode != AutomationMode::Trim {
            (None, MotorSuppressionReason::ActiveWritePass)
        } else if within(self.last_sent_ms, self.cfg.min_motor_interval_ms) {
            (None, MotorSuppressionReason::RateLimited)
        } else if self
            .last_sent_raw
            .is_some_and(|r| r.abs_diff(desired) < self.cfg.deadband_raw)
        {
            (None, MotorSuppressionReason::DeadbandFiltered)
        } else {
            (Some(desired), MotorSuppressionReason::None)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceUnitRole {
    Main,
    Extender,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceUnitDescriptor {
    pub unit_index: usize,
    pub role: SurfaceUnitRole,
    pub protocol: ControlProtocol,
    pub has_master_fader: bool,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalStripRef {
    pub unit_index: usize,
    pub target: FaderTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceTopology {
    pub units: Vec<SurfaceUnitDescriptor>,
    pub total_tracks: usize,
    pub bank_offset: usize,
    master_track: Option<usize>,
}

impl SurfaceTopology {
    pub fn new(
        units: Vec<SurfaceUnitDescriptor>,
        total: usize,
        master: Option<usize>,
    ) -> Result<Self, FaderError> {
        if units.is_empty() || units.len() > MAX_UNITS || total == 0 {
            return Err(FaderError::InvalidConfig("控制面设备数或轨道数非法".into()));
        }
        let (mut mains, mut seen) = (0usize, BTreeSet::new());
        for (i, u) in units.iter().enumerate() {
            if u.unit_index != i || !seen.insert(u.unit_index) {
                return Err(FaderError::InvalidConfig(format!(
                    "设备索引须从 0 递增，位置 {} 收到 {}",
                    i, u.unit_index
                )));
            }
            mains += usize::from(u.role == SurfaceUnitRole::Main);
            if u.protocol == ControlProtocol::Hui && u.has_master_fader {
                return Err(FaderError::InvalidConfig(
                    "HUI 不支持第 9 路独立主控推子".into(),
                ));
            }
        }
        if mains > 1 {
            return Err(FaderError::InvalidConfig("最多允许 1 台主控台".into()));
        }
        if let Some(m) = master.filter(|&m| m >= total) {
            return Err(FaderError::OutOfRange("主控轨道索引", m, "0..total_tracks"));
        }
        Ok(Self {
            units,
            total_tracks: total,
            bank_offset: 0,
            master_track: master,
        })
    }

    pub fn visible_strip_count(&self) -> usize {
        self.units.len() * STRIPS_PER_UNIT
    }

    pub fn max_bank_offset(&self) -> usize {
        self.total_tracks.saturating_sub(self.visible_strip_count())
    }

    pub fn shift_bank(&mut self, delta: isize) -> usize {
        let step = delta.saturating_mul(STRIPS_PER_UNIT as isize);
        let next = if step >= 0 {
            self.bank_offset.saturating_add(step as usize)
        } else {
            self.bank_offset.saturating_sub(step.unsigned_abs())
        };
        self.bank_offset = next.min(self.max_bank_offset());
        self.bank_offset
    }

    pub fn resolve_track_for_strip(
        &self,
        unit_idx: usize,
        target: FaderTarget,
    ) -> Result<Option<usize>, FaderError> {
        let u = self.units.get(unit_idx).ok_or(FaderError::OutOfRange(
            "设备索引",
            unit_idx,
            "0..unit_count",
        ))?;
        match target {
            FaderTarget::Master => Ok(u.has_master_fader.then_some(self.master_track).flatten()),
            FaderTarget::ChannelStrip(ch) => {
                let t = self.bank_offset
                    + unit_idx * STRIPS_PER_UNIT
                    + usize::from(ok_u8("推子条索引", ch, 7, "0..=7")?);
                Ok((t < self.total_tracks).then_some(t))
            }
        }
    }

    pub fn resolve_strip_for_track(&self, track: usize) -> Option<PhysicalStripRef> {
        if self.master_track == Some(track) {
            if let Some(u) = self.units.iter().find(|u| u.has_master_fader) {
                return Some(PhysicalStripRef {
                    unit_index: u.unit_index,
                    target: FaderTarget::Master,
                });
            }
        }
        let off = track.checked_sub(self.bank_offset)?;
        (off < self.visible_strip_count()).then_some(PhysicalStripRef {
            unit_index: off / STRIPS_PER_UNIT,
            target: FaderTarget::ChannelStrip((off % STRIPS_PER_UNIT) as u8),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotorMidiOutput {
    pub unit_index: usize,
    pub target: FaderTarget,
    pub raw_14bit: u16,
    pub messages: Vec<MidiMessage>,
}

#[derive(Debug, Clone)]
pub struct ControlSurfaceCoordinator {
    pub topology: SurfaceTopology,
    taper: FaderTaper,
    hui_codecs: BTreeMap<usize, HuiCodec>,
    tracks: BTreeMap<usize, ChannelAutomationEngine>,
    pub diagnostics: Vec<AutomationDiagnostic>,
}

impl ControlSurfaceCoordinator {
    pub fn new(
        topology: SurfaceTopology,
        taper: FaderTaper,
        cfg: MotorProtectionConfig,
    ) -> Result<Self, FaderError> {
        let (taper, cfg) = (taper.validate()?, cfg.validate()?);
        let hui_codecs = topology
            .units
            .iter()
            .filter(|u| u.protocol == ControlProtocol::Hui)
            .map(|u| (u.unit_index, HuiCodec::default()))
            .collect();
        let tracks = (0..topology.total_tracks)
            .map(|i| {
                Ok((
                    i,
                    ChannelAutomationEngine::new(i, taper.unity_raw(), taper, cfg)?,
                ))
            })
            .collect::<Result<BTreeMap<_, _>, FaderError>>()?;
        Ok(Self {
            topology,
            taper,
            hui_codecs,
            tracks,
            diagnostics: Vec::new(),
        })
    }

    pub fn track_engine_mut(
        &mut self,
        track: usize,
    ) -> Result<&mut ChannelAutomationEngine, FaderError> {
        self.tracks.get_mut(&track).ok_or(FaderError::OutOfRange(
            "轨道索引",
            track,
            "0..total_tracks",
        ))
    }

    pub fn set_transport_playing(&mut self, playing: bool) {
        for eng in self.tracks.values_mut() {
            eng.set_transport_playing(playing);
        }
    }

    pub fn process_incoming_midi(
        &mut self,
        unit: usize,
        msg: MidiMessage,
        pb: &BTreeMap<usize, u16>,
        now: u64,
    ) -> Result<Option<TrackAutomationStep>, FaderError> {
        let proto = self
            .topology
            .units
            .get(unit)
            .ok_or(FaderError::OutOfRange("设备索引", unit, "0..unit_count"))?
            .protocol;
        let ev = match proto {
            ControlProtocol::Mcu => McuCodec::decode(msg)?,
            ControlProtocol::Hui => self
                .hui_codecs
                .get_mut(&unit)
                .ok_or(FaderError::OutOfRange("HUI设备", unit, "0..unit_count"))?
                .decode(msg)?,
        };
        let Some(ev) = ev else { return Ok(None) };
        let target = match ev {
            DecodedFaderEvent::FaderMoved { target, .. }
            | DecodedFaderEvent::TouchChanged { target, .. } => target,
        };
        let Some(track) = self.topology.resolve_track_for_strip(unit, target)? else {
            self.diagnostics.push(AutomationDiagnostic {
                code: "UNMAPPED_STRIP_INPUT",
                message: format!("设备 {} 推子 {:?} 未绑定轨道", unit, target),
                timestamp_ms: now,
                track_index: None,
            });
            return Ok(None);
        };
        let pval = pb
            .get(&track)
            .copied()
            .unwrap_or_else(|| self.taper.unity_raw());
        let eng = self.track_engine_mut(track)?;
        let step = match ev {
            DecodedFaderEvent::FaderMoved { raw_14bit, .. } => {
                eng.on_fader_input(raw_14bit, pval, now)?
            }
            DecodedFaderEvent::TouchChanged { state, .. } => {
                eng.on_touch_changed(state, pval, now)?
            }
        };
        if let Some(d) = step.diagnostic.clone() {
            self.diagnostics.push(d);
        }
        Ok(Some(step))
    }

    pub fn sync_visible(
        &mut self,
        pb: &BTreeMap<usize, u16>,
        now: u64,
        force: bool,
    ) -> Result<Vec<MotorMidiOutput>, FaderError> {
        let mut out = Vec::new();
        for u in self.topology.units.clone() {
            let count = MCU_STRIPS + u8::from(u.has_master_fader);
            for idx in 0..count {
                let target = FaderTarget::from_mcu_index(idx)?;
                let raw = match self
                    .topology
                    .resolve_track_for_strip(u.unit_index, target)?
                {
                    None if force => Some(0),
                    None => None,
                    Some(track) => {
                        let pval = pb
                            .get(&track)
                            .copied()
                            .unwrap_or_else(|| self.taper.unity_raw());
                        let eng = self.track_engine_mut(track)?;
                        let step = eng.on_playback_tick(pval, now)?;
                        let r = if force && !eng.touched {
                            Some(step.effective_raw)
                        } else {
                            step.motor_target_raw
                        };
                        if let Some(v) = r {
                            eng.record_motor_sent(v, now);
                        }
                        r
                    }
                };
                if let Some(raw_14bit) = raw {
                    let messages = encode_motor_messages(u.protocol, target, raw_14bit)?;
                    out.push(MotorMidiOutput {
                        unit_index: u.unit_index,
                        target,
                        raw_14bit,
                        messages,
                    });
                }
            }
        }
        Ok(out)
    }

    pub fn shift_bank_and_refresh(
        &mut self,
        delta: isize,
        pb: &BTreeMap<usize, u16>,
        now: u64,
    ) -> Result<Vec<MotorMidiOutput>, FaderError> {
        let offset = self.topology.shift_bank(delta);
        self.diagnostics.push(AutomationDiagnostic {
            code: "BANK_SHIFT",
            message: format!("多扩展台翻页完成（偏移量 {}）", offset),
            timestamp_ms: now,
            track_index: None,
        });
        self.sync_visible(pb, now, true)
    }

    pub fn return_all_visible_to_unity(&mut self, now: u64) -> Result<(), FaderError> {
        let unity = self.taper.unity_raw();
        let end = (self.topology.bank_offset + self.topology.visible_strip_count())
            .min(self.topology.total_tracks);
        for t in self.topology.bank_offset..end {
            let eng = self.track_engine_mut(t)?;
            if !eng.touched {
                eng.trigger_return_to_zero(unity, now)?;
            }
        }
        Ok(())
    }
}

pub fn encode_motor_messages(
    proto: ControlProtocol,
    target: FaderTarget,
    raw: u16,
) -> Result<Vec<MidiMessage>, FaderError> {
    match proto {
        ControlProtocol::Mcu => Ok(vec![McuCodec::encode_fader(target, raw)?]),
        ControlProtocol::Hui => {
            let ch = target
                .channel_index()
                .ok_or(FaderError::UnsupportedProtocol(
                    proto,
                    "不支持第 9 路主控推子",
                ))?;
            let pair = HuiCodec::encode_fader(ch, raw)?;
            Ok(vec![pair[0], pair[1]])
        }
    }
}

#[cfg(test)]
mod tests;
