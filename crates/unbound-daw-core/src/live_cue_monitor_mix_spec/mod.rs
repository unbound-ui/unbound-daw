#[cfg(test)]
mod tests;

const MAX_CUE_BUSES: usize = 32;
const MAX_SOURCE_CHANNELS: usize = 128;
const MAX_MATRIX_SENDS: usize = 4096;
const MAX_NAME_LEN: usize = 64;
const MIN_SEND_GAIN_DB_X10: i32 = -960;
const MAX_SEND_GAIN_DB_X10: i32 = 120;
const MIN_PAN: i32 = -100;
const MAX_PAN: i32 = 100;
const MIN_BUS_MASTER_DB_X10: i32 = -960;
const MAX_BUS_MASTER_DB_X10: i32 = 60;
const MIN_TALKBACK_DUCK_DB_X10: i32 = 30;
const MAX_TALKBACK_DUCK_DB_X10: i32 = 360;
const DEFAULT_TALKBACK_DUCK_DB_X10: i32 = 120;
const DEFAULT_TALKBACK_BUDGET_DB_X10: i32 = 240;
const MIN_TALKBACK_ATTACK_MS: u32 = 5;
const MAX_TALKBACK_ATTACK_MS: u32 = 500;
const DEFAULT_TALKBACK_ATTACK_MS: u32 = 20;
const MIN_TALKBACK_RELEASE_MS: u32 = 50;
const MAX_TALKBACK_RELEASE_MS: u32 = 5000;
const DEFAULT_TALKBACK_RELEASE_MS: u32 = 400;
const MIN_SAFETY_CEILING_DB_X10: i32 = -240;
const MAX_SAFETY_CEILING_DB_X10: i32 = -10;
const DEFAULT_SAFETY_CEILING_DB_X10: i32 = -15;
const MIN_SAFE_SPL_DB_X10: i32 = 600;
const MAX_SAFE_SPL_DB_X10: i32 = 950;
const DEFAULT_SAFE_SPL_DB_X10: i32 = 850;
const DEFAULT_OVERLOAD_DIM_DB_X10: i32 = 60;
const MIN_OVERLOAD_DIM_DB_X10: i32 = 30;
const MAX_OVERLOAD_DIM_DB_X10: i32 = 240;
const MONO_SUM_PENALTY_DB_X10: i32 = -30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapPoint {
    PreFader,
    PostFader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueBusOutputMode {
    Stereo,
    DualMono,
    MonoSum,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueMonitorError {
    InvalidName,
    DuplicateBusId(u32),
    BusNotFound(u32),
    TooManyBuses {
        count: usize,
        limit: usize,
    },
    DuplicateSourceId(u32),
    SourceNotFound(u32),
    TooManySources {
        count: usize,
        limit: usize,
    },
    TooManySends {
        count: usize,
        limit: usize,
    },
    SendRouteNotFound {
        source_id: u32,
        bus_id: u32,
    },
    GainOutOfRange {
        value_db_x10: i32,
        min_db_x10: i32,
        max_db_x10: i32,
    },
    PanOutOfRange {
        value: i32,
        min: i32,
        max: i32,
    },
    DuckAttenuationOutOfRange {
        value_db_x10: i32,
        min_db_x10: i32,
        max_db_x10: i32,
    },
    DuckBudgetExceeded {
        effective_db_x10: i32,
        max_budget_db_x10: i32,
    },
    TimingOutOfRange {
        value_ms: u32,
        min_ms: u32,
        max_ms: u32,
    },
    SafetyCeilingOutOfRange {
        value_db_x10: i32,
        min_db_x10: i32,
        max_db_x10: i32,
    },
    SafeSplOutOfRange {
        value_db_x10: i32,
        min_db_x10: i32,
        max_db_x10: i32,
    },
    OverloadDimOutOfRange {
        value_db_x10: i32,
        min_db_x10: i32,
        max_db_x10: i32,
    },
    TalkbackTargetMissing(u32),
}

impl core::fmt::Display for CueMonitorError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidName => write!(f, "名称不能为空或超过最大长度限制"),
            Self::DuplicateBusId(id) => write!(f, "返听总线编号重复: {id}"),
            Self::BusNotFound(id) => write!(f, "未找到指定的返听总线: {id}"),
            Self::TooManyBuses { count, limit } => {
                write!(f, "返听总线数量超出上限: 当前 {count}，上限 {limit}")
            }
            Self::DuplicateSourceId(id) => write!(f, "输入源通道编号重复: {id}"),
            Self::SourceNotFound(id) => write!(f, "未找到指定的输入源通道: {id}"),
            Self::TooManySources { count, limit } => {
                write!(f, "输入源通道数量超出上限: 当前 {count}，上限 {limit}")
            }
            Self::TooManySends { count, limit } => {
                write!(
                    f,
                    "返听矩阵发送路由数量超出上限: 当前 {count}，上限 {limit}"
                )
            }
            Self::SendRouteNotFound { source_id, bus_id } => {
                write!(
                    f,
                    "未找到指定发送路由: 输入源 {source_id} -> 返听总线 {bus_id}"
                )
            }
            Self::GainOutOfRange {
                value_db_x10,
                min_db_x10,
                max_db_x10,
            } => write!(
                f,
                "增益超出允许范围: 当前 {value_db_x10} (0.1dB)，允许 [{min_db_x10}, {max_db_x10}]"
            ),
            Self::PanOutOfRange { value, min, max } => {
                write!(f, "声像位置超出允许范围: 当前 {value}，允许 [{min}, {max}]")
            }
            Self::DuckAttenuationOutOfRange {
                value_db_x10,
                min_db_x10,
                max_db_x10,
            } => write!(
                f,
                "对讲闪避衰减量超出预算范围: 当前 {value_db_x10} (0.1dB)，允许 [{min_db_x10}, {max_db_x10}]"
            ),
            Self::DuckBudgetExceeded {
                effective_db_x10,
                max_budget_db_x10,
            } => write!(
                f,
                "对讲叠加闪避衰减超出总线预算上限: 实际 {effective_db_x10} (0.1dB)，预算上限 {max_budget_db_x10}"
            ),
            Self::TimingOutOfRange {
                value_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "对讲闪避时间参数超出允许范围: 当前 {value_ms}ms，允许 [{min_ms}ms, {max_ms}ms]"
            ),
            Self::SafetyCeilingOutOfRange {
                value_db_x10,
                min_db_x10,
                max_db_x10,
            } => write!(
                f,
                "听力安全限幅阈值超出安全范围: 当前 {value_db_x10} (0.1dB)，允许 [{min_db_x10}, {max_db_x10}]"
            ),
            Self::SafeSplOutOfRange {
                value_db_x10,
                min_db_x10,
                max_db_x10,
            } => write!(
                f,
                "连续安全声压级预算超出允许范围: 当前 {value_db_x10} (0.1dB SPL)，允许 [{min_db_x10}, {max_db_x10}]"
            ),
            Self::OverloadDimOutOfRange {
                value_db_x10,
                min_db_x10,
                max_db_x10,
            } => write!(
                f,
                "过载自动衰减量超出允许范围: 当前 {value_db_x10} (0.1dB)，允许 [{min_db_x10}, {max_db_x10}]"
            ),
            Self::TalkbackTargetMissing(id) => write!(f, "对讲目标返听总线不存在: {id}"),
        }
    }
}

impl std::error::Error for CueMonitorError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalkbackDuckConfig {
    pub enabled: bool,
    pub attenuation_db_x10: i32,
    pub max_budget_db_x10: i32,
    pub attack_ms: u32,
    pub release_ms: u32,
    pub bypass_on_playback_stop: bool,
    pub priority_target_buses: Vec<u32>,
}

impl Default for TalkbackDuckConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            attenuation_db_x10: DEFAULT_TALKBACK_DUCK_DB_X10,
            max_budget_db_x10: DEFAULT_TALKBACK_BUDGET_DB_X10,
            attack_ms: DEFAULT_TALKBACK_ATTACK_MS,
            release_ms: DEFAULT_TALKBACK_RELEASE_MS,
            bypass_on_playback_stop: false,
            priority_target_buses: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HearingSafetyLimiterConfig {
    pub enabled: bool,
    pub ceiling_db_x10: i32,
    pub continuous_spl_budget_db_x10: i32,
    pub hard_clip_protect: bool,
    pub auto_dim_on_overload: bool,
    pub overload_dim_db_x10: i32,
}

impl Default for HearingSafetyLimiterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ceiling_db_x10: DEFAULT_SAFETY_CEILING_DB_X10,
            continuous_spl_budget_db_x10: DEFAULT_SAFE_SPL_DB_X10,
            hard_clip_protect: true,
            auto_dim_on_overload: true,
            overload_dim_db_x10: DEFAULT_OVERLOAD_DIM_DB_X10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSourceChannel {
    pub id: u32,
    pub name: String,
    pub channel_fader_db_x10: i32,
    pub channel_muted: bool,
    pub default_tap: TapPoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueBusConfig {
    pub id: u32,
    pub name: String,
    pub output_mode: CueBusOutputMode,
    pub master_gain_db_x10: i32,
    pub master_muted: bool,
    pub talkback_receive: bool,
    pub safety_limiter: HearingSafetyLimiterConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSendRoute {
    pub source_id: u32,
    pub bus_id: u32,
    pub tap_point: TapPoint,
    pub send_gain_db_x10: i32,
    pub pan: i32,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueMonitorSnapshot {
    pub bus_id: u32,
    pub active_send_count: usize,
    pub pre_fader_count: usize,
    pub post_fader_count: usize,
    pub raw_peak_estimate_db_x10: i32,
    pub limited_output_db_x10: i32,
    pub talkback_duck_applied_db_x10: i32,
    pub limiter_engaged: bool,
    pub limiter_reduction_db_x10: i32,
    pub safety_budget_exceeded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueMonitorMatrixSpec {
    sources: Vec<CueSourceChannel>,
    buses: Vec<CueBusConfig>,
    routes: Vec<CueSendRoute>,
    talkback: TalkbackDuckConfig,
}

fn validate_name(name: &str) -> Result<(), CueMonitorError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_NAME_LEN {
        return Err(CueMonitorError::InvalidName);
    }
    Ok(())
}

fn validate_talkback(cfg: &TalkbackDuckConfig) -> Result<(), CueMonitorError> {
    if cfg.attenuation_db_x10 < MIN_TALKBACK_DUCK_DB_X10
        || cfg.attenuation_db_x10 > MAX_TALKBACK_DUCK_DB_X10
    {
        return Err(CueMonitorError::DuckAttenuationOutOfRange {
            value_db_x10: cfg.attenuation_db_x10,
            min_db_x10: MIN_TALKBACK_DUCK_DB_X10,
            max_db_x10: MAX_TALKBACK_DUCK_DB_X10,
        });
    }
    if cfg.max_budget_db_x10 < cfg.attenuation_db_x10
        || cfg.max_budget_db_x10 > MAX_TALKBACK_DUCK_DB_X10
    {
        return Err(CueMonitorError::DuckAttenuationOutOfRange {
            value_db_x10: cfg.max_budget_db_x10,
            min_db_x10: cfg.attenuation_db_x10,
            max_db_x10: MAX_TALKBACK_DUCK_DB_X10,
        });
    }
    if cfg.attack_ms < MIN_TALKBACK_ATTACK_MS || cfg.attack_ms > MAX_TALKBACK_ATTACK_MS {
        return Err(CueMonitorError::TimingOutOfRange {
            value_ms: cfg.attack_ms,
            min_ms: MIN_TALKBACK_ATTACK_MS,
            max_ms: MAX_TALKBACK_ATTACK_MS,
        });
    }
    if cfg.release_ms < MIN_TALKBACK_RELEASE_MS || cfg.release_ms > MAX_TALKBACK_RELEASE_MS {
        return Err(CueMonitorError::TimingOutOfRange {
            value_ms: cfg.release_ms,
            min_ms: MIN_TALKBACK_RELEASE_MS,
            max_ms: MAX_TALKBACK_RELEASE_MS,
        });
    }
    Ok(())
}

fn validate_safety_limiter(cfg: &HearingSafetyLimiterConfig) -> Result<(), CueMonitorError> {
    if cfg.ceiling_db_x10 < MIN_SAFETY_CEILING_DB_X10
        || cfg.ceiling_db_x10 > MAX_SAFETY_CEILING_DB_X10
    {
        return Err(CueMonitorError::SafetyCeilingOutOfRange {
            value_db_x10: cfg.ceiling_db_x10,
            min_db_x10: MIN_SAFETY_CEILING_DB_X10,
            max_db_x10: MAX_SAFETY_CEILING_DB_X10,
        });
    }
    if cfg.continuous_spl_budget_db_x10 < MIN_SAFE_SPL_DB_X10
        || cfg.continuous_spl_budget_db_x10 > MAX_SAFE_SPL_DB_X10
    {
        return Err(CueMonitorError::SafeSplOutOfRange {
            value_db_x10: cfg.continuous_spl_budget_db_x10,
            min_db_x10: MIN_SAFE_SPL_DB_X10,
            max_db_x10: MAX_SAFE_SPL_DB_X10,
        });
    }
    if cfg.overload_dim_db_x10 < MIN_OVERLOAD_DIM_DB_X10
        || cfg.overload_dim_db_x10 > MAX_OVERLOAD_DIM_DB_X10
    {
        return Err(CueMonitorError::OverloadDimOutOfRange {
            value_db_x10: cfg.overload_dim_db_x10,
            min_db_x10: MIN_OVERLOAD_DIM_DB_X10,
            max_db_x10: MAX_OVERLOAD_DIM_DB_X10,
        });
    }
    Ok(())
}

impl CueMonitorMatrixSpec {
    pub fn new(talkback: TalkbackDuckConfig) -> Result<Self, CueMonitorError> {
        validate_talkback(&talkback)?;
        Ok(Self {
            sources: Vec::new(),
            buses: Vec::new(),
            routes: Vec::new(),
            talkback,
        })
    }

    pub fn sources(&self) -> &[CueSourceChannel] {
        &self.sources
    }

    pub fn buses(&self) -> &[CueBusConfig] {
        &self.buses
    }

    pub fn routes(&self) -> &[CueSendRoute] {
        &self.routes
    }

    pub fn talkback(&self) -> &TalkbackDuckConfig {
        &self.talkback
    }

    pub fn add_source(&mut self, source: CueSourceChannel) -> Result<(), CueMonitorError> {
        validate_name(&source.name)?;
        if self.sources.len() >= MAX_SOURCE_CHANNELS {
            return Err(CueMonitorError::TooManySources {
                count: self.sources.len().saturating_add(1),
                limit: MAX_SOURCE_CHANNELS,
            });
        }
        if self.sources.iter().any(|s| s.id == source.id) {
            return Err(CueMonitorError::DuplicateSourceId(source.id));
        }
        if source.channel_fader_db_x10 < MIN_SEND_GAIN_DB_X10
            || source.channel_fader_db_x10 > MAX_SEND_GAIN_DB_X10
        {
            return Err(CueMonitorError::GainOutOfRange {
                value_db_x10: source.channel_fader_db_x10,
                min_db_x10: MIN_SEND_GAIN_DB_X10,
                max_db_x10: MAX_SEND_GAIN_DB_X10,
            });
        }
        self.sources.push(source);
        Ok(())
    }

    pub fn add_bus(&mut self, bus: CueBusConfig) -> Result<(), CueMonitorError> {
        validate_name(&bus.name)?;
        if self.buses.len() >= MAX_CUE_BUSES {
            return Err(CueMonitorError::TooManyBuses {
                count: self.buses.len().saturating_add(1),
                limit: MAX_CUE_BUSES,
            });
        }
        if self.buses.iter().any(|b| b.id == bus.id) {
            return Err(CueMonitorError::DuplicateBusId(bus.id));
        }
        if bus.master_gain_db_x10 < MIN_BUS_MASTER_DB_X10
            || bus.master_gain_db_x10 > MAX_BUS_MASTER_DB_X10
        {
            return Err(CueMonitorError::GainOutOfRange {
                value_db_x10: bus.master_gain_db_x10,
                min_db_x10: MIN_BUS_MASTER_DB_X10,
                max_db_x10: MAX_BUS_MASTER_DB_X10,
            });
        }
        validate_safety_limiter(&bus.safety_limiter)?;
        self.buses.push(bus);
        Ok(())
    }

    pub fn upsert_send(&mut self, route: CueSendRoute) -> Result<(), CueMonitorError> {
        if !self.sources.iter().any(|s| s.id == route.source_id) {
            return Err(CueMonitorError::SourceNotFound(route.source_id));
        }
        if !self.buses.iter().any(|b| b.id == route.bus_id) {
            return Err(CueMonitorError::BusNotFound(route.bus_id));
        }
        if route.send_gain_db_x10 < MIN_SEND_GAIN_DB_X10
            || route.send_gain_db_x10 > MAX_SEND_GAIN_DB_X10
        {
            return Err(CueMonitorError::GainOutOfRange {
                value_db_x10: route.send_gain_db_x10,
                min_db_x10: MIN_SEND_GAIN_DB_X10,
                max_db_x10: MAX_SEND_GAIN_DB_X10,
            });
        }
        if route.pan < MIN_PAN || route.pan > MAX_PAN {
            return Err(CueMonitorError::PanOutOfRange {
                value: route.pan,
                min: MIN_PAN,
                max: MAX_PAN,
            });
        }
        if let Some(existing) = self
            .routes
            .iter_mut()
            .find(|r| r.source_id == route.source_id && r.bus_id == route.bus_id)
        {
            *existing = route;
            return Ok(());
        }
        if self.routes.len() >= MAX_MATRIX_SENDS {
            return Err(CueMonitorError::TooManySends {
                count: self.routes.len().saturating_add(1),
                limit: MAX_MATRIX_SENDS,
            });
        }
        self.routes.push(route);
        Ok(())
    }

    pub fn set_send_tap_point(
        &mut self,
        source_id: u32,
        bus_id: u32,
        tap_point: TapPoint,
    ) -> Result<(), CueMonitorError> {
        let route = self
            .routes
            .iter_mut()
            .find(|r| r.source_id == source_id && r.bus_id == bus_id)
            .ok_or(CueMonitorError::SendRouteNotFound { source_id, bus_id })?;
        route.tap_point = tap_point;
        Ok(())
    }

    pub fn set_bus_master_gain(
        &mut self,
        bus_id: u32,
        gain_db_x10: i32,
    ) -> Result<(), CueMonitorError> {
        if gain_db_x10 < MIN_BUS_MASTER_DB_X10 || gain_db_x10 > MAX_BUS_MASTER_DB_X10 {
            return Err(CueMonitorError::GainOutOfRange {
                value_db_x10: gain_db_x10,
                min_db_x10: MIN_BUS_MASTER_DB_X10,
                max_db_x10: MAX_BUS_MASTER_DB_X10,
            });
        }
        let bus = self
            .buses
            .iter_mut()
            .find(|b| b.id == bus_id)
            .ok_or(CueMonitorError::BusNotFound(bus_id))?;
        bus.master_gain_db_x10 = gain_db_x10;
        Ok(())
    }

    pub fn set_bus_muted(&mut self, bus_id: u32, muted: bool) -> Result<(), CueMonitorError> {
        let bus = self
            .buses
            .iter_mut()
            .find(|b| b.id == bus_id)
            .ok_or(CueMonitorError::BusNotFound(bus_id))?;
        bus.master_muted = muted;
        Ok(())
    }

    pub fn update_talkback(&mut self, talkback: TalkbackDuckConfig) -> Result<(), CueMonitorError> {
        validate_talkback(&talkback)?;
        for target_id in &talkback.priority_target_buses {
            if !self.buses.iter().any(|b| b.id == *target_id) {
                return Err(CueMonitorError::TalkbackTargetMissing(*target_id));
            }
        }
        self.talkback = talkback;
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), CueMonitorError> {
        validate_talkback(&self.talkback)?;
        for target_id in &self.talkback.priority_target_buses {
            if !self.buses.iter().any(|b| b.id == *target_id) {
                return Err(CueMonitorError::TalkbackTargetMissing(*target_id));
            }
        }
        for bus in &self.buses {
            validate_name(&bus.name)?;
            validate_safety_limiter(&bus.safety_limiter)?;
        }
        for source in &self.sources {
            validate_name(&source.name)?;
        }
        Ok(())
    }

    pub fn evaluate_talkback_duck_db_x10(
        &self,
        bus_id: u32,
        talkback_active: bool,
        is_playing: bool,
        extra_stack_duck_db_x10: i32,
    ) -> Result<i32, CueMonitorError> {
        let bus = self
            .buses
            .iter()
            .find(|b| b.id == bus_id)
            .ok_or(CueMonitorError::BusNotFound(bus_id))?;
        if extra_stack_duck_db_x10 < 0 {
            return Err(CueMonitorError::DuckAttenuationOutOfRange {
                value_db_x10: extra_stack_duck_db_x10,
                min_db_x10: 0,
                max_db_x10: self.talkback.max_budget_db_x10,
            });
        }
        if !self.talkback.enabled || !talkback_active || !bus.talkback_receive {
            return Ok(0);
        }
        if self.talkback.bypass_on_playback_stop && !is_playing {
            return Ok(0);
        }
        let target_allowed = self.talkback.priority_target_buses.is_empty()
            || self
                .talkback
                .priority_target_buses
                .iter()
                .any(|id| *id == bus_id);
        if !target_allowed {
            return Ok(0);
        }
        let effective = self
            .talkback
            .attenuation_db_x10
            .saturating_add(extra_stack_duck_db_x10);
        if effective > self.talkback.max_budget_db_x10 {
            return Err(CueMonitorError::DuckBudgetExceeded {
                effective_db_x10: effective,
                max_budget_db_x10: self.talkback.max_budget_db_x10,
            });
        }
        Ok(effective)
    }

    pub fn compute_effective_send_gain_db_x10(
        &self,
        source_id: u32,
        bus_id: u32,
        talkback_active: bool,
        is_playing: bool,
        extra_stack_duck_db_x10: i32,
    ) -> Result<Option<i32>, CueMonitorError> {
        let source = self
            .sources
            .iter()
            .find(|s| s.id == source_id)
            .ok_or(CueMonitorError::SourceNotFound(source_id))?;
        let bus = self
            .buses
            .iter()
            .find(|b| b.id == bus_id)
            .ok_or(CueMonitorError::BusNotFound(bus_id))?;
        let route = self
            .routes
            .iter()
            .find(|r| r.source_id == source_id && r.bus_id == bus_id)
            .ok_or(CueMonitorError::SendRouteNotFound { source_id, bus_id })?;
        if bus.master_muted || route.muted {
            return Ok(None);
        }
        if route.tap_point == TapPoint::PostFader && source.channel_muted {
            return Ok(None);
        }
        let duck_db_x10 = self.evaluate_talkback_duck_db_x10(
            bus_id,
            talkback_active,
            is_playing,
            extra_stack_duck_db_x10,
        )?;
        let fader_term = match route.tap_point {
            TapPoint::PreFader => 0,
            TapPoint::PostFader => source.channel_fader_db_x10,
        };
        let mode_term = match bus.output_mode {
            CueBusOutputMode::Stereo | CueBusOutputMode::DualMono => 0,
            CueBusOutputMode::MonoSum => MONO_SUM_PENALTY_DB_X10,
        };
        let gain = route
            .send_gain_db_x10
            .saturating_add(fader_term)
            .saturating_add(bus.master_gain_db_x10)
            .saturating_add(mode_term)
            .saturating_sub(duck_db_x10);
        Ok(Some(gain))
    }

    pub fn evaluate_bus_snapshot(
        &self,
        bus_id: u32,
        talkback_active: bool,
        is_playing: bool,
        extra_stack_duck_db_x10: i32,
    ) -> Result<CueMonitorSnapshot, CueMonitorError> {
        let bus = self
            .buses
            .iter()
            .find(|b| b.id == bus_id)
            .ok_or(CueMonitorError::BusNotFound(bus_id))?;
        let duck_db_x10 = self.evaluate_talkback_duck_db_x10(
            bus_id,
            talkback_active,
            is_playing,
            extra_stack_duck_db_x10,
        )?;
        let mut active_send_count = 0usize;
        let mut pre_fader_count = 0usize;
        let mut post_fader_count = 0usize;
        let mut peak = MIN_SEND_GAIN_DB_X10;
        for route in self.routes.iter().filter(|r| r.bus_id == bus_id) {
            if let Some(level) = self.compute_effective_send_gain_db_x10(
                route.source_id,
                bus_id,
                talkback_active,
                is_playing,
                extra_stack_duck_db_x10,
            )? {
                active_send_count = active_send_count.saturating_add(1);
                match route.tap_point {
                    TapPoint::PreFader => pre_fader_count = pre_fader_count.saturating_add(1),
                    TapPoint::PostFader => post_fader_count = post_fader_count.saturating_add(1),
                }
                if level > peak {
                    peak = level;
                }
            }
        }
        let mut limited_output = peak;
        let mut limiter_engaged = false;
        let mut limiter_reduction_db_x10 = 0;
        let mut safety_budget_exceeded = false;
        if active_send_count > 0 && bus.safety_limiter.enabled {
            let ceiling = bus.safety_limiter.ceiling_db_x10;
            if peak > ceiling {
                limiter_engaged = true;
                limiter_reduction_db_x10 = peak.saturating_sub(ceiling);
                limited_output = ceiling;
                if bus.safety_limiter.auto_dim_on_overload
                    && limiter_reduction_db_x10 >= bus.safety_limiter.overload_dim_db_x10
                {
                    safety_budget_exceeded = true;
                    limited_output =
                        limited_output.saturating_sub(bus.safety_limiter.overload_dim_db_x10);
                }
            }
        }
        Ok(CueMonitorSnapshot {
            bus_id,
            active_send_count,
            pre_fader_count,
            post_fader_count,
            raw_peak_estimate_db_x10: if active_send_count > 0 {
                peak
            } else {
                MIN_SEND_GAIN_DB_X10
            },
            limited_output_db_x10: if active_send_count > 0 {
                limited_output
            } else {
                MIN_SEND_GAIN_DB_X10
            },
            talkback_duck_applied_db_x10: duck_db_x10,
            limiter_engaged,
            limiter_reduction_db_x10,
            safety_budget_exceeded,
        })
    }

    pub fn evaluate_all_snapshots(
        &self,
        talkback_active: bool,
        is_playing: bool,
        extra_stack_duck_db_x10: i32,
    ) -> Result<Vec<CueMonitorSnapshot>, CueMonitorError> {
        let mut snapshots = Vec::with_capacity(self.buses.len());
        for bus in &self.buses {
            snapshots.push(self.evaluate_bus_snapshot(
                bus.id,
                talkback_active,
                is_playing,
                extra_stack_duck_db_x10,
            )?);
        }
        Ok(snapshots)
    }
}
