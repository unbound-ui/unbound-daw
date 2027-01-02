use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SYNC_TIMEOUT_US: u64 = 2_000_000;
const DEFAULT_MAX_TIMEOUT_CYCLES: u32 = 8;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_TICKS_PER_BEAT: u32 = 1_920;
const DEFAULT_BEATS_PER_BAR: u16 = 4;
const DEFAULT_BEAT_TYPE: u16 = 4;
const DEFAULT_BPM: f64 = 120.0;
const DEFAULT_BBT_TOLERANCE_FRAMES: u64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportState {
    Stopped,
    Starting,
    Rolling,
    NetStarting,
}

impl fmt::Display for TransportState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped => f.write_str("已停止"),
            Self::Starting => f.write_str("启动同步中"),
            Self::Rolling => f.write_str("滚动播放中"),
            Self::NetStarting => f.write_str("网络同步启动中"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlowSyncClientState {
    Ready,
    Pending,
    TimedOut,
}

impl fmt::Display for SlowSyncClientState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ready => f.write_str("已就绪"),
            Self::Pending => f.write_str("等待就绪"),
            Self::TimedOut => f.write_str("已超时"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlowSyncTimeoutPolicy {
    ForceRollAfterTimeout,
    HoldUntilAllReady,
    DropTimedOutClient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimebaseAcquireMode {
    Conditional,
    Unconditional,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlowSyncClient {
    pub id: String,
    pub state: SlowSyncClientState,
    pub last_report_us: u64,
    pub timeout_count: u32,
    pub max_wait_us: u64,
}

impl SlowSyncClient {
    pub fn new(id: impl Into<String>, max_wait_us: u64) -> Result<Self, JackTransportError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(JackTransportError::InvalidClientId(
                "客户端标识不能为空白".to_string(),
            ));
        }
        if max_wait_us == 0 {
            return Err(JackTransportError::InvalidConfig(
                "客户端最大等待时间必须大于零微秒".to_string(),
            ));
        }
        Ok(Self {
            id,
            state: SlowSyncClientState::Ready,
            last_report_us: 0,
            timeout_count: 0,
            max_wait_us,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimebaseMasterState {
    pub owner_id: Option<String>,
    pub mode: Option<TimebaseAcquireMode>,
    pub epoch: u64,
    pub active: bool,
}

impl Default for TimebaseMasterState {
    fn default() -> Self {
        Self {
            owner_id: None,
            mode: None,
            epoch: 0,
            active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbtPosition {
    pub bar: u32,
    pub beat: u16,
    pub tick: u32,
    pub beats_per_bar: u16,
    pub beat_type: u16,
    pub ticks_per_beat: u32,
    pub beats_per_minute: f64,
}

impl BbtPosition {
    pub fn validate(&self) -> Result<(), JackTransportError> {
        if self.bar == 0 {
            return Err(JackTransportError::InvalidBbt(
                "小节号必须从一计数".to_string(),
            ));
        }
        if self.beats_per_bar == 0 {
            return Err(JackTransportError::InvalidBbt(
                "每小节拍数必须大于零".to_string(),
            ));
        }
        if self.beat_type == 0 || !self.beat_type.is_power_of_two() {
            return Err(JackTransportError::InvalidBbt(
                "拍号分母必须为大于零的二次幂".to_string(),
            ));
        }
        if self.beat == 0 || self.beat > self.beats_per_bar {
            return Err(JackTransportError::InvalidBbt(format!(
                "拍号超出范围：当前第 {} 拍，每小节 {} 拍",
                self.beat, self.beats_per_bar
            )));
        }
        if self.ticks_per_beat == 0 {
            return Err(JackTransportError::InvalidBbt(
                "每拍刻数必须大于零".to_string(),
            ));
        }
        if self.tick >= self.ticks_per_beat {
            return Err(JackTransportError::InvalidBbt(format!(
                "拍内刻数超出范围：当前 {}，上限为 {}",
                self.tick,
                self.ticks_per_beat.saturating_sub(1)
            )));
        }
        if !self.beats_per_minute.is_finite() || self.beats_per_minute <= 0.0 {
            return Err(JackTransportError::InvalidBbt(
                "每分钟拍数必须为大于零的有限数值".to_string(),
            ));
        }
        Ok(())
    }

    pub fn default_start() -> Self {
        Self {
            bar: 1,
            beat: 1,
            tick: 0,
            beats_per_bar: DEFAULT_BEATS_PER_BAR,
            beat_type: DEFAULT_BEAT_TYPE,
            ticks_per_beat: DEFAULT_TICKS_PER_BEAT,
            beats_per_minute: DEFAULT_BPM,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BbtSyncReport {
    pub input_frame: u64,
    pub roundtrip_frame: u64,
    pub bbt: BbtPosition,
    pub drift_frames: u64,
    pub tolerance_frames: u64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportAdvanceOutcome {
    pub previous_state: TransportState,
    pub current_state: TransportState,
    pub forced_roll: bool,
    pub timed_out_clients: BTreeSet<String>,
    pub dropped_clients: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimebaseAcquireOutcome {
    pub granted_owner: String,
    pub replaced_owner: Option<String>,
    pub mode: TimebaseAcquireMode,
    pub epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackTransportConfig {
    pub sample_rate: u32,
    pub sync_timeout_us: u64,
    pub max_timeout_cycles: u32,
    pub timeout_policy: SlowSyncTimeoutPolicy,
    pub beats_per_bar: u16,
    pub beat_type: u16,
    pub ticks_per_beat: u32,
    pub bbt_tolerance_frames: u64,
    pub bpm_millies: u32,
}

impl Default for JackTransportConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            sync_timeout_us: DEFAULT_SYNC_TIMEOUT_US,
            max_timeout_cycles: DEFAULT_MAX_TIMEOUT_CYCLES,
            timeout_policy: SlowSyncTimeoutPolicy::ForceRollAfterTimeout,
            beats_per_bar: DEFAULT_BEATS_PER_BAR,
            beat_type: DEFAULT_BEAT_TYPE,
            ticks_per_beat: DEFAULT_TICKS_PER_BEAT,
            bbt_tolerance_frames: DEFAULT_BBT_TOLERANCE_FRAMES,
            bpm_millies: 120_000,
        }
    }
}

impl JackTransportConfig {
    pub fn validate(&self) -> Result<(), JackTransportError> {
        if self.sample_rate == 0 {
            return Err(JackTransportError::InvalidConfig(
                "采样率必须大于零".to_string(),
            ));
        }
        if self.sync_timeout_us == 0 {
            return Err(JackTransportError::InvalidConfig(
                "慢同步超时阈值必须大于零微秒".to_string(),
            ));
        }
        if self.max_timeout_cycles == 0 {
            return Err(JackTransportError::InvalidConfig(
                "最大超时周期数必须大于零".to_string(),
            ));
        }
        if self.beats_per_bar == 0 {
            return Err(JackTransportError::InvalidConfig(
                "每小节拍数必须大于零".to_string(),
            ));
        }
        if self.beat_type == 0 || !self.beat_type.is_power_of_two() {
            return Err(JackTransportError::InvalidConfig(
                "拍号分母必须为大于零的二次幂".to_string(),
            ));
        }
        if self.ticks_per_beat == 0 {
            return Err(JackTransportError::InvalidConfig(
                "每拍刻数必须大于零".to_string(),
            ));
        }
        if self.bpm_millies == 0 {
            return Err(JackTransportError::InvalidConfig(
                "每分钟拍数千分值必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn beats_per_minute(&self) -> f64 {
        f64::from(self.bpm_millies) / 1000.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackTransportError {
    InvalidConfig(String),
    InvalidClientId(String),
    DuplicateClient(String),
    ClientNotFound(String),
    InvalidTransition {
        from: TransportState,
        to: TransportState,
        reason: String,
    },
    TimebaseOccupied {
        current_owner: String,
        requester: String,
    },
    TimebaseReleaseDenied {
        current_owner: Option<String>,
        requester: String,
    },
    InvalidBbt(String),
    SyncDriftExceeded {
        input_frame: u64,
        roundtrip_frame: u64,
        drift_frames: u64,
        tolerance_frames: u64,
    },
}

impl fmt::Display for JackTransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置无效：{msg}"),
            Self::InvalidClientId(msg) => write!(f, "客户端标识无效：{msg}"),
            Self::DuplicateClient(id) => write!(f, "慢同步客户端重复注册：{id}"),
            Self::ClientNotFound(id) => write!(f, "未找到慢同步客户端：{id}"),
            Self::InvalidTransition { from, to, reason } => {
                write!(f, "非法的传输状态迁移：从{from}到{to}，原因：{reason}")
            }
            Self::TimebaseOccupied {
                current_owner,
                requester,
            } => write!(
                f,
                "时间基准主控已被 {current_owner} 占用，客户端 {requester} 条件接管失败"
            ),
            Self::TimebaseReleaseDenied {
                current_owner,
                requester,
            } => match current_owner {
                Some(owner) => write!(
                    f,
                    "客户端 {requester} 无权释放时间基准主控，当前持有者为 {owner}"
                ),
                None => write!(f, "当前没有活跃的时间基准主控，客户端 {requester} 无法释放"),
            },
            Self::InvalidBbt(msg) => write!(f, "时间基准节拍位置无效：{msg}"),
            Self::SyncDriftExceeded {
                input_frame,
                roundtrip_frame,
                drift_frames,
                tolerance_frames,
            } => write!(
                f,
                "采样帧与节拍位置往返误差超限：输入帧 {input_frame}，回算帧 {roundtrip_frame}，偏差 {drift_frames}，允许误差 {tolerance_frames}"
            ),
        }
    }
}

impl std::error::Error for JackTransportError {}

#[derive(Debug, Clone)]
pub struct JackTransportStateMachine {
    config: JackTransportConfig,
    state: TransportState,
    frame: u64,
    sync_started_at_us: Option<u64>,
    sync_wait_cycles: u32,
    transition_count: u64,
    clients: BTreeMap<String, SlowSyncClient>,
    forced_release_clients: BTreeSet<String>,
    timebase: TimebaseMasterState,
}

impl JackTransportStateMachine {
    pub fn new(config: JackTransportConfig) -> Result<Self, JackTransportError> {
        config.validate()?;
        Ok(Self {
            config,
            state: TransportState::Stopped,
            frame: 0,
            sync_started_at_us: None,
            sync_wait_cycles: 0,
            transition_count: 0,
            clients: BTreeMap::new(),
            forced_release_clients: BTreeSet::new(),
            timebase: TimebaseMasterState::default(),
        })
    }

    pub fn config(&self) -> &JackTransportConfig {
        &self.config
    }

    pub fn state(&self) -> TransportState {
        self.state
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn transition_count(&self) -> u64 {
        self.transition_count
    }

    pub fn sync_wait_cycles(&self) -> u32 {
        self.sync_wait_cycles
    }

    pub fn timebase_master(&self) -> &TimebaseMasterState {
        &self.timebase
    }

    pub fn clients(&self) -> &BTreeMap<String, SlowSyncClient> {
        &self.clients
    }

    pub fn forced_release_clients(&self) -> &BTreeSet<String> {
        &self.forced_release_clients
    }

    pub fn register_slow_sync_client(
        &mut self,
        id: impl Into<String>,
        max_wait_us: u64,
    ) -> Result<(), JackTransportError> {
        let client = SlowSyncClient::new(id, max_wait_us)?;
        if self.clients.contains_key(&client.id) {
            return Err(JackTransportError::DuplicateClient(client.id));
        }
        self.clients.insert(client.id.clone(), client);
        Ok(())
    }

    pub fn unregister_slow_sync_client(
        &mut self,
        id: &str,
    ) -> Result<SlowSyncClient, JackTransportError> {
        let removed = self
            .clients
            .remove(id)
            .ok_or_else(|| JackTransportError::ClientNotFound(id.to_string()))?;
        self.forced_release_clients.remove(id);
        Ok(removed)
    }

    pub fn request_start(&mut self, now_us: u64) -> Result<TransportState, JackTransportError> {
        match self.state {
            TransportState::Stopped => {
                self.begin_sync_phase(TransportState::Starting, now_us);
                Ok(self.state)
            }
            TransportState::Starting | TransportState::NetStarting | TransportState::Rolling => {
                Err(JackTransportError::InvalidTransition {
                    from: self.state,
                    to: TransportState::Starting,
                    reason: "仅允许从已停止状态发起启动同步".to_string(),
                })
            }
        }
    }

    pub fn request_net_start(&mut self, now_us: u64) -> Result<TransportState, JackTransportError> {
        match self.state {
            TransportState::Stopped | TransportState::Starting => {
                self.begin_sync_phase(TransportState::NetStarting, now_us);
                Ok(self.state)
            }
            TransportState::NetStarting | TransportState::Rolling => {
                Err(JackTransportError::InvalidTransition {
                    from: self.state,
                    to: TransportState::NetStarting,
                    reason: "当前状态不允许切换为网络同步启动中".to_string(),
                })
            }
        }
    }

    pub fn locate(&mut self, target_frame: u64, now_us: u64) -> TransportState {
        self.frame = target_frame;
        if self.state == TransportState::Rolling {
            self.begin_sync_phase(TransportState::Starting, now_us);
        } else if self.state == TransportState::Starting
            || self.state == TransportState::NetStarting
        {
            self.reset_clients_pending(now_us);
            self.sync_started_at_us = Some(now_us);
            self.sync_wait_cycles = 0;
        }
        self.state
    }

    pub fn request_stop(&mut self) -> TransportState {
        if self.state != TransportState::Stopped {
            self.state = TransportState::Stopped;
            self.transition_count = self.transition_count.saturating_add(1);
        }
        self.sync_started_at_us = None;
        self.sync_wait_cycles = 0;
        for client in self.clients.values_mut() {
            client.state = SlowSyncClientState::Ready;
        }
        self.state
    }

    pub fn transition_direct(
        &mut self,
        target: TransportState,
        now_us: u64,
    ) -> Result<TransportState, JackTransportError> {
        if self.state == target {
            return Ok(self.state);
        }
        match (self.state, target) {
            (TransportState::Stopped, TransportState::Starting) => self.request_start(now_us),
            (TransportState::Stopped, TransportState::NetStarting) => {
                self.request_net_start(now_us)
            }
            (TransportState::Starting, TransportState::NetStarting) => {
                self.request_net_start(now_us)
            }
            (TransportState::Starting, TransportState::Rolling)
            | (TransportState::NetStarting, TransportState::Rolling) => {
                if self.all_clients_ready() {
                    self.enter_rolling();
                    Ok(self.state)
                } else {
                    Err(JackTransportError::InvalidTransition {
                        from: self.state,
                        to: target,
                        reason: "仍有慢同步客户端未就绪".to_string(),
                    })
                }
            }
            (_, TransportState::Stopped) => Ok(self.request_stop()),
            (from, to) => Err(JackTransportError::InvalidTransition {
                from,
                to,
                reason: "状态转移不符合传输状态机规范".to_string(),
            }),
        }
    }

    pub fn report_client_ready(
        &mut self,
        client_id: &str,
        now_us: u64,
    ) -> Result<TransportAdvanceOutcome, JackTransportError> {
        let client = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| JackTransportError::ClientNotFound(client_id.to_string()))?;
        client.state = SlowSyncClientState::Ready;
        client.last_report_us = now_us;

        let previous_state = self.state;
        if (self.state == TransportState::Starting || self.state == TransportState::NetStarting)
            && self.all_clients_ready()
        {
            self.enter_rolling();
        }

        Ok(TransportAdvanceOutcome {
            previous_state,
            current_state: self.state,
            forced_roll: false,
            timed_out_clients: BTreeSet::new(),
            dropped_clients: BTreeSet::new(),
        })
    }

    pub fn poll_sync_cycle(&mut self, now_us: u64, advance_frames: u64) -> TransportAdvanceOutcome {
        let previous_state = self.state;
        let mut timed_out_clients = BTreeSet::new();
        let mut dropped_clients = BTreeSet::new();
        let mut forced_roll = false;

        match self.state {
            TransportState::Stopped => {}
            TransportState::Rolling => {
                self.frame = self.frame.saturating_add(advance_frames);
            }
            TransportState::Starting | TransportState::NetStarting => {
                self.sync_wait_cycles = self.sync_wait_cycles.saturating_add(1);
                let sync_start = self.sync_started_at_us.unwrap_or(now_us);
                let elapsed_global = now_us.saturating_sub(sync_start);

                for (id, client) in &mut self.clients {
                    if client.state == SlowSyncClientState::Pending {
                        let client_elapsed = now_us.saturating_sub(sync_start);
                        if client_elapsed >= client.max_wait_us
                            || elapsed_global >= self.config.sync_timeout_us
                            || self.sync_wait_cycles >= self.config.max_timeout_cycles
                        {
                            client.state = SlowSyncClientState::TimedOut;
                            client.timeout_count = client.timeout_count.saturating_add(1);
                            timed_out_clients.insert(id.clone());
                        }
                    } else if client.state == SlowSyncClientState::TimedOut {
                        timed_out_clients.insert(id.clone());
                    }
                }

                if self.all_clients_ready() {
                    self.enter_rolling();
                } else {
                    let global_expired = elapsed_global >= self.config.sync_timeout_us
                        || self.sync_wait_cycles >= self.config.max_timeout_cycles;
                    if global_expired && !timed_out_clients.is_empty() {
                        match self.config.timeout_policy {
                            SlowSyncTimeoutPolicy::ForceRollAfterTimeout => {
                                for id in &timed_out_clients {
                                    self.forced_release_clients.insert(id.clone());
                                }
                                forced_roll = true;
                                self.enter_rolling();
                            }
                            SlowSyncTimeoutPolicy::HoldUntilAllReady => {}
                            SlowSyncTimeoutPolicy::DropTimedOutClient => {
                                for id in &timed_out_clients {
                                    self.clients.remove(id);
                                    self.forced_release_clients.remove(id);
                                    dropped_clients.insert(id.clone());
                                }
                                forced_roll = true;
                                self.enter_rolling();
                            }
                        }
                    }
                }
            }
        }

        TransportAdvanceOutcome {
            previous_state,
            current_state: self.state,
            forced_roll,
            timed_out_clients,
            dropped_clients,
        }
    }

    pub fn acquire_timebase_master(
        &mut self,
        requester: impl Into<String>,
        mode: TimebaseAcquireMode,
    ) -> Result<TimebaseAcquireOutcome, JackTransportError> {
        let requester = requester.into();
        if requester.trim().is_empty() {
            return Err(JackTransportError::InvalidClientId(
                "时间基准主控申请者标识不能为空白".to_string(),
            ));
        }

        let current_owner = self.timebase.owner_id.clone();
        match (current_owner, mode) {
            (Some(owner), TimebaseAcquireMode::Conditional) if owner != requester => {
                Err(JackTransportError::TimebaseOccupied {
                    current_owner: owner,
                    requester,
                })
            }
            (Some(owner), _) if owner == requester => {
                self.timebase.mode = Some(mode);
                self.timebase.active = true;
                Ok(TimebaseAcquireOutcome {
                    granted_owner: owner,
                    replaced_owner: None,
                    mode,
                    epoch: self.timebase.epoch,
                })
            }
            (prev, _) => {
                let next_epoch = self.timebase.epoch.saturating_add(1);
                self.timebase.owner_id = Some(requester.clone());
                self.timebase.mode = Some(mode);
                self.timebase.epoch = next_epoch;
                self.timebase.active = true;
                Ok(TimebaseAcquireOutcome {
                    granted_owner: requester,
                    replaced_owner: prev,
                    mode,
                    epoch: next_epoch,
                })
            }
        }
    }

    pub fn release_timebase_master(&mut self, requester: &str) -> Result<u64, JackTransportError> {
        match &self.timebase.owner_id {
            Some(owner) if owner == requester => {
                let epoch = self.timebase.epoch;
                self.timebase.owner_id = None;
                self.timebase.mode = None;
                self.timebase.active = false;
                Ok(epoch)
            }
            other => Err(JackTransportError::TimebaseReleaseDenied {
                current_owner: other.clone(),
                requester: requester.to_string(),
            }),
        }
    }

    pub fn frame_to_bbt(&self, frame: u64) -> Result<BbtPosition, JackTransportError> {
        self.config.validate()?;
        let bpm = self.config.beats_per_minute();
        let sample_rate = f64::from(self.config.sample_rate);
        let ticks_per_beat = f64::from(self.config.ticks_per_beat);
        let total_ticks_f = (frame as f64) * bpm * ticks_per_beat / (60.0 * sample_rate);
        if !total_ticks_f.is_finite() || total_ticks_f < 0.0 || total_ticks_f > (u64::MAX as f64) {
            return Err(JackTransportError::InvalidBbt(
                "采样帧换算节拍总刻数时发生数值溢出".to_string(),
            ));
        }
        let total_ticks = total_ticks_f.round() as u64;
        let tpb = u64::from(self.config.ticks_per_beat);
        let bpb = u64::from(self.config.beats_per_bar);
        let total_beats = total_ticks / tpb;
        let tick = (total_ticks % tpb) as u32;
        let bar_u64 = (total_beats / bpb).saturating_add(1);
        if bar_u64 > u64::from(u32::MAX) {
            return Err(JackTransportError::InvalidBbt(
                "小节编号超过三十二位无符号整数上限".to_string(),
            ));
        }
        let beat = ((total_beats % bpb) as u16).saturating_add(1);
        let bbt = BbtPosition {
            bar: bar_u64 as u32,
            beat,
            tick,
            beats_per_bar: self.config.beats_per_bar,
            beat_type: self.config.beat_type,
            ticks_per_beat: self.config.ticks_per_beat,
            beats_per_minute: bpm,
        };
        bbt.validate()?;
        Ok(bbt)
    }

    pub fn bbt_to_frame(&self, bbt: &BbtPosition) -> Result<u64, JackTransportError> {
        self.config.validate()?;
        bbt.validate()?;
        let bar_index = u64::from(bbt.bar.saturating_sub(1));
        let beat_index = u64::from(bbt.beat.saturating_sub(1));
        let bpb = u64::from(bbt.beats_per_bar);
        let tpb = u64::from(bbt.ticks_per_beat);
        let total_beats = bar_index.saturating_mul(bpb).saturating_add(beat_index);
        let total_ticks = total_beats
            .saturating_mul(tpb)
            .saturating_add(u64::from(bbt.tick));
        let sample_rate = f64::from(self.config.sample_rate);
        let frame_f =
            (total_ticks as f64) * 60.0 * sample_rate / (bbt.beats_per_minute * tpb as f64);
        if !frame_f.is_finite() || frame_f < 0.0 || frame_f > (u64::MAX as f64) {
            return Err(JackTransportError::InvalidBbt(
                "节拍位置换算采样帧时发生数值溢出".to_string(),
            ));
        }
        Ok(frame_f.round() as u64)
    }

    pub fn verify_bbt_frame_roundtrip(
        &self,
        input_frame: u64,
    ) -> Result<BbtSyncReport, JackTransportError> {
        let bbt = self.frame_to_bbt(input_frame)?;
        let roundtrip_frame = self.bbt_to_frame(&bbt)?;
        let drift_frames = input_frame.abs_diff(roundtrip_frame);
        let tolerance_frames = self.config.bbt_tolerance_frames;
        let within_tolerance = drift_frames <= tolerance_frames;
        if !within_tolerance {
            return Err(JackTransportError::SyncDriftExceeded {
                input_frame,
                roundtrip_frame,
                drift_frames,
                tolerance_frames,
            });
        }
        Ok(BbtSyncReport {
            input_frame,
            roundtrip_frame,
            bbt,
            drift_frames,
            tolerance_frames,
            within_tolerance,
        })
    }

    fn begin_sync_phase(&mut self, next_state: TransportState, now_us: u64) {
        self.state = next_state;
        self.sync_started_at_us = Some(now_us);
        self.sync_wait_cycles = 0;
        self.transition_count = self.transition_count.saturating_add(1);
        self.reset_clients_pending(now_us);
    }

    fn reset_clients_pending(&mut self, now_us: u64) {
        for client in self.clients.values_mut() {
            client.state = SlowSyncClientState::Pending;
            client.last_report_us = now_us;
        }
    }

    fn all_clients_ready(&self) -> bool {
        self.clients
            .values()
            .all(|client| client.state == SlowSyncClientState::Ready)
    }

    fn enter_rolling(&mut self) {
        if self.state != TransportState::Rolling {
            self.state = TransportState::Rolling;
            self.transition_count = self.transition_count.saturating_add(1);
        }
        self.sync_started_at_us = None;
        self.sync_wait_cycles = 0;
    }
}

#[cfg(test)]
mod tests;
