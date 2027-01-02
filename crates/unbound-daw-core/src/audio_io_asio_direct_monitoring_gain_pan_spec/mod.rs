use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirectMonitorMode {
    Disabled,
    AlwaysOn,
    AutoRecordArmed,
    PlaybackPausedOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanLaw {
    Linear,
    EqualPower3Db,
    EqualPower4p5Db,
    EqualPower6Db,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassReason {
    None,
    SoftwareFxMonitoring,
    DriverUnsupported,
    UserOverride,
    SampleRateMismatch,
    BufferOverflowProtection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitoringError {
    InvalidInputChannel(String),
    InvalidOutputPair(String),
    DuplicateRoute(String),
    GainOutOfRange(String),
    PanOutOfRange(String),
    InvalidLatencyBudget(String),
    RouteNotFound(String),
    CapabilityUnsupported(String),
    ChannelMismatch(String),
    InvalidStateTransition(String),
}

impl fmt::Display for MonitoringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInputChannel(msg) => write!(f, "输入通道无效：{msg}"),
            Self::InvalidOutputPair(msg) => write!(f, "输出立体声通道对无效：{msg}"),
            Self::DuplicateRoute(msg) => write!(f, "监听路由重复：{msg}"),
            Self::GainOutOfRange(msg) => write!(f, "增益超出允许范围：{msg}"),
            Self::PanOutOfRange(msg) => write!(f, "声像超出允许范围：{msg}"),
            Self::InvalidLatencyBudget(msg) => write!(f, "延迟预算无效：{msg}"),
            Self::RouteNotFound(msg) => write!(f, "未找到指定监听路由：{msg}"),
            Self::CapabilityUnsupported(msg) => write!(f, "硬件驱动不支持该能力：{msg}"),
            Self::ChannelMismatch(msg) => write!(f, "通道配置不匹配：{msg}"),
            Self::InvalidStateTransition(msg) => write!(f, "监听状态切换非法：{msg}"),
        }
    }
}

impl Error for MonitoringError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioHardwareCaps {
    pub supports_direct_monitor: bool,
    pub supports_input_gain: bool,
    pub supports_stereo_pan: bool,
    pub supports_phase_invert: bool,
    pub input_channel_count: u16,
    pub output_channel_count: u16,
    pub hardware_latency_samples: u32,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
}

impl Default for AsioHardwareCaps {
    fn default() -> Self {
        Self {
            supports_direct_monitor: true,
            supports_input_gain: true,
            supports_stereo_pan: true,
            supports_phase_invert: true,
            input_channel_count: 8,
            output_channel_count: 8,
            hardware_latency_samples: 16,
            min_gain_db: -96.0,
            max_gain_db: 12.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelStereoGain {
    pub left_linear: f64,
    pub right_linear: f64,
    pub left_db: f64,
    pub right_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectMonitorRoute {
    pub route_id: String,
    pub input_channel: u16,
    pub output_left: u16,
    pub output_right: u16,
    pub gain_db: f64,
    pub pan: f64,
    pub pan_law: PanLaw,
    pub mode: DirectMonitorMode,
    pub muted: bool,
    pub phase_inverted: bool,
    pub record_armed: bool,
    pub latency_bypass: bool,
    pub bypass_reason: BypassReason,
    pub software_latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportSnapshot {
    pub is_playing: bool,
    pub is_recording: bool,
    pub sample_rate_hz: u32,
    pub expected_sample_rate_hz: u32,
    pub driver_healthy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteEvaluation {
    pub route_id: String,
    pub hardware_active: bool,
    pub software_path_active: bool,
    pub effective_bypass_reason: BypassReason,
    pub stereo_gain: ChannelStereoGain,
    pub effective_latency_samples: u32,
    pub latency_saved_samples: u32,
    pub latency_saved_ms: f64,
}

#[derive(Debug, Clone)]
pub struct DirectMonitorRouter {
    caps: AsioHardwareCaps,
    routes: BTreeMap<String, DirectMonitorRoute>,
    occupied_inputs: BTreeSet<u16>,
    audit_log: Vec<String>,
}

pub fn validate_caps(caps: &AsioHardwareCaps) -> Result<(), MonitoringError> {
    if caps.input_channel_count == 0 {
        return Err(MonitoringError::InvalidInputChannel(
            "硬件输入通道数量必须大于 0".to_string(),
        ));
    }
    if caps.output_channel_count < 2 {
        return Err(MonitoringError::InvalidOutputPair(
            "硬件输出通道数量至少为 2 才能构成监听立体声对".to_string(),
        ));
    }
    if !caps.min_gain_db.is_finite() || !caps.max_gain_db.is_finite() {
        return Err(MonitoringError::GainOutOfRange(
            "硬件增益上下限必须为有限浮点数".to_string(),
        ));
    }
    if caps.min_gain_db >= caps.max_gain_db {
        return Err(MonitoringError::GainOutOfRange(
            "硬件最小增益必须严格小于最大增益".to_string(),
        ));
    }
    if caps.min_gain_db < -144.0 || caps.max_gain_db > 24.0 {
        return Err(MonitoringError::GainOutOfRange(
            "硬件增益边界超出安全范围 [-144.0, 24.0] dB".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), MonitoringError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(MonitoringError::InvalidLatencyBudget(format!(
            "采样率 {sample_rate_hz} Hz 超出支持范围 [8000, 384000] Hz"
        )));
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= -144.0 {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    let mag = linear.abs();
    if !mag.is_finite() || mag <= 1e-7 {
        -144.0
    } else {
        20.0 * mag.log10()
    }
}

pub fn samples_to_ms(samples: u32, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        0.0
    } else {
        (f64::from(samples) * 1000.0) / f64::from(sample_rate_hz)
    }
}

pub fn compute_pan_gains(pan: f64, law: PanLaw) -> Result<(f64, f64), MonitoringError> {
    if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
        return Err(MonitoringError::PanOutOfRange(format!(
            "声像值 {pan} 必须位于 [-1.0, 1.0] 之间"
        )));
    }
    let normalized = (pan + 1.0) * 0.5;
    let angle = normalized * FRAC_PI_2;
    let (left, right) = match law {
        PanLaw::Linear => (1.0 - normalized, normalized),
        PanLaw::EqualPower3Db => (angle.cos(), angle.sin()),
        PanLaw::EqualPower4p5Db => {
            let l_pow = angle.cos().powf(1.5);
            let r_pow = angle.sin().powf(1.5);
            (l_pow, r_pow)
        }
        PanLaw::EqualPower6Db => {
            let l_lin = angle.cos();
            let r_lin = angle.sin();
            (l_lin * l_lin, r_lin * r_lin)
        }
    };
    Ok((left, right))
}

pub fn compute_stereo_gain(
    gain_db: f64,
    pan: f64,
    law: PanLaw,
    muted: bool,
    phase_inverted: bool,
) -> Result<ChannelStereoGain, MonitoringError> {
    if !gain_db.is_finite() {
        return Err(MonitoringError::GainOutOfRange(
            "路由增益必须为有限浮点数".to_string(),
        ));
    }
    let (pan_l, pan_r) = compute_pan_gains(pan, law)?;
    if muted {
        return Ok(ChannelStereoGain {
            left_linear: 0.0,
            right_linear: 0.0,
            left_db: -144.0,
            right_db: -144.0,
        });
    }
    let base = db_to_linear(gain_db);
    let sign = if phase_inverted { -1.0 } else { 1.0 };
    let left_linear = base * pan_l * sign;
    let right_linear = base * pan_r * sign;
    Ok(ChannelStereoGain {
        left_linear,
        right_linear,
        left_db: linear_to_db(left_linear),
        right_db: linear_to_db(right_linear),
    })
}

fn should_route_hardware_active(route: &DirectMonitorRoute, transport: &TransportSnapshot) -> bool {
    match route.mode {
        DirectMonitorMode::Disabled => false,
        DirectMonitorMode::AlwaysOn => true,
        DirectMonitorMode::AutoRecordArmed => route.record_armed,
        DirectMonitorMode::PlaybackPausedOnly => !transport.is_playing || transport.is_recording,
    }
}

impl DirectMonitorRouter {
    pub fn new(caps: AsioHardwareCaps) -> Result<Self, MonitoringError> {
        validate_caps(&caps)?;
        Ok(Self {
            caps,
            routes: BTreeMap::new(),
            occupied_inputs: BTreeSet::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn caps(&self) -> &AsioHardwareCaps {
        &self.caps
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn get_route(&self, route_id: &str) -> Option<&DirectMonitorRoute> {
        self.routes.get(route_id)
    }

    pub fn active_input_channels(&self) -> BTreeSet<u16> {
        self.occupied_inputs.clone()
    }

    pub fn audit_log(&self) -> &[String] {
        &self.audit_log
    }

    pub fn clear_audit_log(&mut self) {
        self.audit_log.clear();
    }

    fn validate_route(&self, route: &DirectMonitorRoute) -> Result<(), MonitoringError> {
        if route.route_id.trim().is_empty() {
            return Err(MonitoringError::InvalidStateTransition(
                "监听路由标识不能为空".to_string(),
            ));
        }
        if route.input_channel >= self.caps.input_channel_count {
            return Err(MonitoringError::InvalidInputChannel(format!(
                "输入通道索引 {} 超出硬件范围 [0, {})",
                route.input_channel, self.caps.input_channel_count
            )));
        }
        if route.output_left >= self.caps.output_channel_count
            || route.output_right >= self.caps.output_channel_count
        {
            return Err(MonitoringError::InvalidOutputPair(format!(
                "输出通道对 ({}, {}) 超出硬件范围 [0, {})",
                route.output_left, route.output_right, self.caps.output_channel_count
            )));
        }
        if route.output_left == route.output_right {
            return Err(MonitoringError::ChannelMismatch(format!(
                "左右输出通道不能相同：{}",
                route.output_left
            )));
        }
        if !route.gain_db.is_finite()
            || route.gain_db < self.caps.min_gain_db
            || route.gain_db > self.caps.max_gain_db
        {
            return Err(MonitoringError::GainOutOfRange(format!(
                "增益 {} dB 超出硬件范围 [{}, {}] dB",
                route.gain_db, self.caps.min_gain_db, self.caps.max_gain_db
            )));
        }
        if !self.caps.supports_input_gain && route.gain_db.abs() > f64::EPSILON {
            return Err(MonitoringError::CapabilityUnsupported(
                "当前驱动不支持硬件输入直通增益调节".to_string(),
            ));
        }
        if !self.caps.supports_stereo_pan && route.pan.abs() > f64::EPSILON {
            return Err(MonitoringError::CapabilityUnsupported(
                "当前驱动不支持硬件直通立体声声像调节".to_string(),
            ));
        }
        if !self.caps.supports_phase_invert && route.phase_inverted {
            return Err(MonitoringError::CapabilityUnsupported(
                "当前驱动不支持硬件输入反相".to_string(),
            ));
        }
        let _ = compute_pan_gains(route.pan, route.pan_law)?;
        if route.software_latency_samples > 65_536 {
            return Err(MonitoringError::InvalidLatencyBudget(format!(
                "软件路径延迟 {} 采样超出安全上限 65536",
                route.software_latency_samples
            )));
        }
        Ok(())
    }

    pub fn add_route(&mut self, route: DirectMonitorRoute) -> Result<(), MonitoringError> {
        self.validate_route(&route)?;
        if self.routes.contains_key(&route.route_id) {
            return Err(MonitoringError::DuplicateRoute(format!(
                "路由标识已存在：{}",
                route.route_id
            )));
        }
        if self.occupied_inputs.contains(&route.input_channel) {
            return Err(MonitoringError::DuplicateRoute(format!(
                "输入通道 {} 已被其他监听路由占用",
                route.input_channel
            )));
        }
        let route_id = route.route_id.clone();
        let input = route.input_channel;
        self.occupied_inputs.insert(input);
        self.routes.insert(route_id.clone(), route);
        self.audit_log
            .push(format!("新增直通监听路由：{route_id}（输入通道 {input}）"));
        Ok(())
    }

    pub fn remove_route(&mut self, route_id: &str) -> Result<DirectMonitorRoute, MonitoringError> {
        let removed = self
            .routes
            .remove(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        self.occupied_inputs.remove(&removed.input_channel);
        self.audit_log.push(format!(
            "移除直通监听路由：{}（输入通道 {}）",
            removed.route_id, removed.input_channel
        ));
        Ok(removed)
    }

    pub fn set_gain_db(&mut self, route_id: &str, gain_db: f64) -> Result<(), MonitoringError> {
        if !self.caps.supports_input_gain && gain_db.abs() > f64::EPSILON {
            return Err(MonitoringError::CapabilityUnsupported(
                "当前驱动不支持硬件输入直通增益调节".to_string(),
            ));
        }
        if !gain_db.is_finite()
            || gain_db < self.caps.min_gain_db
            || gain_db > self.caps.max_gain_db
        {
            return Err(MonitoringError::GainOutOfRange(format!(
                "增益 {gain_db} dB 超出硬件范围 [{}, {}] dB",
                self.caps.min_gain_db, self.caps.max_gain_db
            )));
        }
        let route = self
            .routes
            .get_mut(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        route.gain_db = gain_db;
        self.audit_log
            .push(format!("路由 {route_id} 增益更新为 {gain_db:.2} dB"));
        Ok(())
    }

    pub fn set_pan(&mut self, route_id: &str, pan: f64) -> Result<(), MonitoringError> {
        if !self.caps.supports_stereo_pan && pan.abs() > f64::EPSILON {
            return Err(MonitoringError::CapabilityUnsupported(
                "当前驱动不支持硬件直通立体声声像调节".to_string(),
            ));
        }
        let route = self
            .routes
            .get_mut(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        let _ = compute_pan_gains(pan, route.pan_law)?;
        route.pan = pan;
        self.audit_log
            .push(format!("路由 {route_id} 声像更新为 {pan:.3}"));
        Ok(())
    }

    pub fn set_pan_law(&mut self, route_id: &str, pan_law: PanLaw) -> Result<(), MonitoringError> {
        let route = self
            .routes
            .get_mut(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        route.pan_law = pan_law;
        self.audit_log
            .push(format!("路由 {route_id} 声像法则已切换"));
        Ok(())
    }

    pub fn set_muted(&mut self, route_id: &str, muted: bool) -> Result<(), MonitoringError> {
        let route = self
            .routes
            .get_mut(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        route.muted = muted;
        self.audit_log.push(format!(
            "路由 {route_id} 静音状态：{}",
            if muted {
                "已静音"
            } else {
                "已取消静音"
            }
        ));
        Ok(())
    }

    pub fn set_phase_inverted(
        &mut self,
        route_id: &str,
        inverted: bool,
    ) -> Result<(), MonitoringError> {
        if inverted && !self.caps.supports_phase_invert {
            return Err(MonitoringError::CapabilityUnsupported(
                "当前驱动不支持硬件输入反相".to_string(),
            ));
        }
        let route = self
            .routes
            .get_mut(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        route.phase_inverted = inverted;
        self.audit_log.push(format!(
            "路由 {route_id} 反相状态：{}",
            if inverted { "反相" } else { "正相" }
        ));
        Ok(())
    }

    pub fn set_record_armed(&mut self, route_id: &str, armed: bool) -> Result<(), MonitoringError> {
        let route = self
            .routes
            .get_mut(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        route.record_armed = armed;
        self.audit_log.push(format!(
            "路由 {route_id} 预录武装状态：{}",
            if armed { "已武装" } else { "未武装" }
        ));
        Ok(())
    }

    pub fn set_latency_bypass(
        &mut self,
        route_id: &str,
        bypass: bool,
        reason: BypassReason,
    ) -> Result<(), MonitoringError> {
        if bypass && reason == BypassReason::None {
            return Err(MonitoringError::InvalidStateTransition(
                "启用延迟旁通时必须提供非空旁通原因".to_string(),
            ));
        }
        let route = self
            .routes
            .get_mut(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        route.latency_bypass = bypass;
        route.bypass_reason = if bypass { reason } else { BypassReason::None };
        self.audit_log.push(format!(
            "路由 {route_id} 延迟旁通：{}",
            if bypass {
                "已旁通至软件监听"
            } else {
                "已恢复硬件直通"
            }
        ));
        Ok(())
    }

    pub fn evaluate_route(
        &self,
        route_id: &str,
        transport: &TransportSnapshot,
    ) -> Result<RouteEvaluation, MonitoringError> {
        validate_sample_rate(transport.sample_rate_hz)?;
        validate_sample_rate(transport.expected_sample_rate_hz)?;
        let route = self
            .routes
            .get(route_id)
            .ok_or_else(|| MonitoringError::RouteNotFound(route_id.to_string()))?;
        let mode_wants_hw = should_route_hardware_active(route, transport);
        let effective_bypass_reason = if !self.caps.supports_direct_monitor {
            BypassReason::DriverUnsupported
        } else if !transport.driver_healthy {
            BypassReason::BufferOverflowProtection
        } else if transport.sample_rate_hz != transport.expected_sample_rate_hz {
            BypassReason::SampleRateMismatch
        } else if route.latency_bypass {
            if route.bypass_reason == BypassReason::None {
                BypassReason::UserOverride
            } else {
                route.bypass_reason
            }
        } else {
            BypassReason::None
        };
        let hardware_active = mode_wants_hw && effective_bypass_reason == BypassReason::None;
        let software_path_active = mode_wants_hw && !hardware_active;
        let stereo_gain = compute_stereo_gain(
            route.gain_db,
            route.pan,
            route.pan_law,
            route.muted,
            route.phase_inverted,
        )?;
        let effective_latency_samples = if hardware_active {
            self.caps.hardware_latency_samples
        } else {
            route.software_latency_samples
        };
        let latency_saved_samples = if hardware_active {
            route
                .software_latency_samples
                .saturating_sub(self.caps.hardware_latency_samples)
        } else {
            0
        };
        let latency_saved_ms = samples_to_ms(latency_saved_samples, transport.sample_rate_hz);
        Ok(RouteEvaluation {
            route_id: route.route_id.clone(),
            hardware_active,
            software_path_active,
            effective_bypass_reason,
            stereo_gain,
            effective_latency_samples,
            latency_saved_samples,
            latency_saved_ms,
        })
    }

    pub fn evaluate_all(
        &self,
        transport: &TransportSnapshot,
    ) -> Result<Vec<RouteEvaluation>, MonitoringError> {
        let mut results = Vec::with_capacity(self.routes.len());
        for route_id in self.routes.keys() {
            results.push(self.evaluate_route(route_id, transport)?);
        }
        Ok(results)
    }

    pub fn route_signature(&self) -> String {
        let mut parts = Vec::with_capacity(self.routes.len());
        for (id, route) in &self.routes {
            parts.push(format!(
                "{}:{}-{}:{}:{:.2}:{:.3}:{}:{}:{}",
                id,
                route.input_channel,
                route.output_left,
                route.output_right,
                route.gain_db,
                route.pan,
                if route.muted { "M" } else { "A" },
                if route.phase_inverted { "INV" } else { "NRM" },
                if route.latency_bypass { "BYP" } else { "DIR" },
            ));
        }
        parts.join("|")
    }
}

#[cfg(test)]
mod tests;
