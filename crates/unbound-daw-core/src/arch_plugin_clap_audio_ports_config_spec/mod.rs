use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_CUSTOM_CHANNELS: u32 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortDirection {
    Input,
    Output,
}

impl PortDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelPortKind {
    Mono,
    Stereo,
    Sidechain,
    Surround51,
    Surround71,
    Ambisonic,
    Custom(u32),
}

impl ChannelPortKind {
    pub fn channel_count(self) -> u32 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Sidechain => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Ambisonic => 4,
            Self::Custom(count) => count,
        }
    }

    pub fn is_valid(self) -> bool {
        let count = self.channel_count();
        count > 0 && count <= MAX_CUSTOM_CHANNELS
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Sidechain => "侧链",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Ambisonic => "高阶声场",
            Self::Custom(_) => "自定义声道",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPortConfigInfo {
    pub port_id: u32,
    pub name: String,
    pub direction: PortDirection,
    pub channel_kind: ChannelPortKind,
    pub is_main: bool,
    pub in_place_pair_id: Option<u32>,
}

impl AudioPortConfigInfo {
    pub fn new(
        port_id: u32,
        name: impl Into<String>,
        direction: PortDirection,
        channel_kind: ChannelPortKind,
        is_main: bool,
        in_place_pair_id: Option<u32>,
    ) -> Self {
        Self {
            port_id,
            name: name.into(),
            direction,
            channel_kind,
            is_main,
            in_place_pair_id,
        }
    }

    pub fn channel_count(&self) -> u32 {
        self.channel_kind.channel_count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPortsConfigPreset {
    pub config_id: u32,
    pub name: String,
    pub main_input_channels: u32,
    pub main_output_channels: u32,
    pub input_ports: Vec<AudioPortConfigInfo>,
    pub output_ports: Vec<AudioPortConfigInfo>,
}

impl AudioPortsConfigPreset {
    pub fn new(
        config_id: u32,
        name: impl Into<String>,
        main_input_channels: u32,
        main_output_channels: u32,
        input_ports: Vec<AudioPortConfigInfo>,
        output_ports: Vec<AudioPortConfigInfo>,
    ) -> Self {
        Self {
            config_id,
            name: name.into(),
            main_input_channels,
            main_output_channels,
            input_ports,
            output_ports,
        }
    }

    pub fn main_input_port(&self) -> Option<&AudioPortConfigInfo> {
        self.input_ports.iter().find(|port| port.is_main)
    }

    pub fn main_output_port(&self) -> Option<&AudioPortConfigInfo> {
        self.output_ports.iter().find(|port| port.is_main)
    }

    pub fn total_input_channels(&self) -> u32 {
        self.input_ports
            .iter()
            .fold(0u32, |acc, port| acc.saturating_add(port.channel_count()))
    }

    pub fn total_output_channels(&self) -> u32 {
        self.output_ports
            .iter()
            .fold(0u32, |acc, port| acc.saturating_add(port.channel_count()))
    }

    pub fn all_port_ids(&self) -> BTreeSet<u32> {
        let mut ids = BTreeSet::new();
        for port in &self.input_ports {
            ids.insert(port.port_id);
        }
        for port in &self.output_ports {
            ids.insert(port.port_id);
        }
        ids
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigSwitchPhase {
    Inactive,
    ActiveStopped,
    Processing,
}

impl ConfigSwitchPhase {
    pub fn allows_config_switch(self) -> bool {
        self == Self::Inactive
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SilenceResetAction {
    NoneRequired,
    ClearInputBuffers,
    ClearOutputBuffers,
    FlushAndClearAll,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainBusSwitchPlan {
    pub from_config_id: Option<u32>,
    pub to_config_id: u32,
    pub prev_main_in_channels: u32,
    pub prev_main_out_channels: u32,
    pub next_main_in_channels: u32,
    pub next_main_out_channels: u32,
    pub requires_deactivate: bool,
    pub requires_silence_reset: bool,
    pub reset_action: SilenceResetAction,
    pub reset_port_ids: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilenceResetReport {
    pub cleared_input_ports: BTreeSet<u32>,
    pub cleared_output_ports: BTreeSet<u32>,
    pub cleared_channel_count: u64,
    pub tail_frames_discarded: u64,
    pub is_silent_verified: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AudioPortsConfigError {
    EmptyPresetList,
    DuplicateConfigId(u32),
    EmptyConfigName(u32),
    DuplicatePortId {
        config_id: u32,
        port_id: u32,
    },
    EmptyPortName {
        config_id: u32,
        port_id: u32,
    },
    ZeroChannelPort {
        config_id: u32,
        port_id: u32,
    },
    TooManyChannels {
        config_id: u32,
        port_id: u32,
        channels: u32,
        limit: u32,
    },
    MultipleMainPorts {
        config_id: u32,
        direction: PortDirection,
    },
    MainChannelCountMismatch {
        config_id: u32,
        direction: PortDirection,
        declared: u32,
        actual: u32,
    },
    PortDirectionMismatch {
        config_id: u32,
        port_id: u32,
    },
    InvalidInPlacePair {
        config_id: u32,
        port_id: u32,
        pair_id: u32,
    },
    InPlaceChannelMismatch {
        config_id: u32,
        input_port_id: u32,
        output_port_id: u32,
    },
    PresetNotFound(u32),
    SwitchRejectedWhileProcessing {
        config_id: u32,
    },
    SwitchRejectedWhileActive {
        config_id: u32,
    },
    BufferNotSilent {
        port_id: u32,
        channel: usize,
        peak_abs: f32,
    },
    SilenceBufferCountMismatch {
        port_id: u32,
        expected: usize,
        actual: usize,
    },
    MissingSilenceBuffer {
        port_id: u32,
        direction: PortDirection,
    },
}

impl fmt::Display for AudioPortsConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPresetList => write!(f, "声道配置预设列表不能为空"),
            Self::DuplicateConfigId(id) => write!(f, "声道配置预设编号重复：{id}"),
            Self::EmptyConfigName(id) => write!(f, "声道配置预设名称不能为空：{id}"),
            Self::DuplicatePortId { config_id, port_id } => {
                write!(f, "预设 {config_id} 内存在重复端口编号：{port_id}")
            }
            Self::EmptyPortName { config_id, port_id } => {
                write!(f, "预设 {config_id} 的端口 {port_id} 名称不能为空")
            }
            Self::ZeroChannelPort { config_id, port_id } => {
                write!(f, "预设 {config_id} 的端口 {port_id} 声道数不能为零")
            }
            Self::TooManyChannels {
                config_id,
                port_id,
                channels,
                limit,
            } => write!(
                f,
                "预设 {config_id} 的端口 {port_id} 声道数 {channels} 超过上限 {limit}"
            ),
            Self::MultipleMainPorts {
                config_id,
                direction,
            } => write!(
                f,
                "预设 {config_id} 在{}方向存在多个主总线端口",
                direction.label_zh()
            ),
            Self::MainChannelCountMismatch {
                config_id,
                direction,
                declared,
                actual,
            } => write!(
                f,
                "预设 {config_id} 的主{}声道数声明为 {declared}，实际为 {actual}",
                direction.label_zh()
            ),
            Self::PortDirectionMismatch { config_id, port_id } => {
                write!(f, "预设 {config_id} 的端口 {port_id} 方向与所属集合不匹配")
            }
            Self::InvalidInPlacePair {
                config_id,
                port_id,
                pair_id,
            } => write!(
                f,
                "预设 {config_id} 的端口 {port_id} 原地配对目标 {pair_id} 无效"
            ),
            Self::InPlaceChannelMismatch {
                config_id,
                input_port_id,
                output_port_id,
            } => write!(
                f,
                "预设 {config_id} 的原地配对端口 {input_port_id} 与 {output_port_id} 声道数不一致"
            ),
            Self::PresetNotFound(id) => write!(f, "未找到声道配置预设：{id}"),
            Self::SwitchRejectedWhileProcessing { config_id } => {
                write!(f, "音频处理期间禁止切换声道配置预设：{config_id}")
            }
            Self::SwitchRejectedWhileActive { config_id } => {
                write!(f, "插件处于激活状态时禁止切换声道配置预设：{config_id}")
            }
            Self::BufferNotSilent {
                port_id,
                channel,
                peak_abs,
            } => write!(
                f,
                "端口 {port_id} 第 {channel} 声道静默重置校验失败，峰值：{peak_abs}"
            ),
            Self::SilenceBufferCountMismatch {
                port_id,
                expected,
                actual,
            } => write!(
                f,
                "端口 {port_id} 静默缓冲声道数不匹配，期望 {expected}，实际 {actual}"
            ),
            Self::MissingSilenceBuffer { port_id, direction } => {
                write!(
                    f,
                    "缺少{}端口 {port_id} 的静默校验缓冲区",
                    direction.label_zh()
                )
            }
        }
    }
}

impl std::error::Error for AudioPortsConfigError {}

pub fn validate_preset(preset: &AudioPortsConfigPreset) -> Result<(), AudioPortsConfigError> {
    if preset.name.trim().is_empty() {
        return Err(AudioPortsConfigError::EmptyConfigName(preset.config_id));
    }

    let mut seen_ids = BTreeSet::new();
    let mut input_map = BTreeMap::new();
    let mut output_map = BTreeMap::new();
    let mut main_in_count = 0usize;
    let mut main_in_channels = 0u32;

    for port in &preset.input_ports {
        if port.direction != PortDirection::Input {
            return Err(AudioPortsConfigError::PortDirectionMismatch {
                config_id: preset.config_id,
                port_id: port.port_id,
            });
        }
        if !seen_ids.insert(port.port_id) {
            return Err(AudioPortsConfigError::DuplicatePortId {
                config_id: preset.config_id,
                port_id: port.port_id,
            });
        }
        if port.name.trim().is_empty() {
            return Err(AudioPortsConfigError::EmptyPortName {
                config_id: preset.config_id,
                port_id: port.port_id,
            });
        }
        let channels = port.channel_count();
        if channels == 0 {
            return Err(AudioPortsConfigError::ZeroChannelPort {
                config_id: preset.config_id,
                port_id: port.port_id,
            });
        }
        if channels > MAX_CUSTOM_CHANNELS {
            return Err(AudioPortsConfigError::TooManyChannels {
                config_id: preset.config_id,
                port_id: port.port_id,
                channels,
                limit: MAX_CUSTOM_CHANNELS,
            });
        }
        if port.is_main {
            main_in_count += 1;
            main_in_channels = channels;
            if main_in_count > 1 {
                return Err(AudioPortsConfigError::MultipleMainPorts {
                    config_id: preset.config_id,
                    direction: PortDirection::Input,
                });
            }
        }
        input_map.insert(port.port_id, port);
    }

    let mut main_out_count = 0usize;
    let mut main_out_channels = 0u32;

    for port in &preset.output_ports {
        if port.direction != PortDirection::Output {
            return Err(AudioPortsConfigError::PortDirectionMismatch {
                config_id: preset.config_id,
                port_id: port.port_id,
            });
        }
        if !seen_ids.insert(port.port_id) {
            return Err(AudioPortsConfigError::DuplicatePortId {
                config_id: preset.config_id,
                port_id: port.port_id,
            });
        }
        if port.name.trim().is_empty() {
            return Err(AudioPortsConfigError::EmptyPortName {
                config_id: preset.config_id,
                port_id: port.port_id,
            });
        }
        let channels = port.channel_count();
        if channels == 0 {
            return Err(AudioPortsConfigError::ZeroChannelPort {
                config_id: preset.config_id,
                port_id: port.port_id,
            });
        }
        if channels > MAX_CUSTOM_CHANNELS {
            return Err(AudioPortsConfigError::TooManyChannels {
                config_id: preset.config_id,
                port_id: port.port_id,
                channels,
                limit: MAX_CUSTOM_CHANNELS,
            });
        }
        if port.is_main {
            main_out_count += 1;
            main_out_channels = channels;
            if main_out_count > 1 {
                return Err(AudioPortsConfigError::MultipleMainPorts {
                    config_id: preset.config_id,
                    direction: PortDirection::Output,
                });
            }
        }
        output_map.insert(port.port_id, port);
    }

    if preset.main_input_channels != main_in_channels {
        return Err(AudioPortsConfigError::MainChannelCountMismatch {
            config_id: preset.config_id,
            direction: PortDirection::Input,
            declared: preset.main_input_channels,
            actual: main_in_channels,
        });
    }

    if preset.main_output_channels != main_out_channels {
        return Err(AudioPortsConfigError::MainChannelCountMismatch {
            config_id: preset.config_id,
            direction: PortDirection::Output,
            declared: preset.main_output_channels,
            actual: main_out_channels,
        });
    }

    for port in &preset.input_ports {
        if let Some(pair_id) = port.in_place_pair_id {
            let Some(out_port) = output_map.get(&pair_id) else {
                return Err(AudioPortsConfigError::InvalidInPlacePair {
                    config_id: preset.config_id,
                    port_id: port.port_id,
                    pair_id,
                });
            };
            if out_port.channel_count() != port.channel_count() {
                return Err(AudioPortsConfigError::InPlaceChannelMismatch {
                    config_id: preset.config_id,
                    input_port_id: port.port_id,
                    output_port_id: out_port.port_id,
                });
            }
        }
    }

    for port in &preset.output_ports {
        if let Some(pair_id) = port.in_place_pair_id {
            let Some(in_port) = input_map.get(&pair_id) else {
                return Err(AudioPortsConfigError::InvalidInPlacePair {
                    config_id: preset.config_id,
                    port_id: port.port_id,
                    pair_id,
                });
            };
            if in_port.channel_count() != port.channel_count() {
                return Err(AudioPortsConfigError::InPlaceChannelMismatch {
                    config_id: preset.config_id,
                    input_port_id: in_port.port_id,
                    output_port_id: port.port_id,
                });
            }
        }
    }

    Ok(())
}

pub fn clear_buffers_in_place(buffers: &mut BTreeMap<u32, Vec<Vec<f32>>>) -> u64 {
    let mut cleared_channels = 0u64;
    for channels in buffers.values_mut() {
        for samples in channels.iter_mut() {
            for sample in samples.iter_mut() {
                *sample = 0.0;
            }
            cleared_channels += 1;
        }
    }
    cleared_channels
}

#[derive(Debug, Clone, Default)]
pub struct AudioPortsConfigRegistry {
    presets: BTreeMap<u32, AudioPortsConfigPreset>,
    ordered_ids: Vec<u32>,
    active_config_id: Option<u32>,
    phase: ConfigSwitchPhase,
    pending_reset: bool,
    history: Vec<MainBusSwitchPlan>,
}

impl Default for ConfigSwitchPhase {
    fn default() -> Self {
        Self::Inactive
    }
}

impl AudioPortsConfigRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_preset(
        &mut self,
        preset: AudioPortsConfigPreset,
    ) -> Result<(), AudioPortsConfigError> {
        validate_preset(&preset)?;
        let config_id = preset.config_id;
        if self.presets.contains_key(&config_id) {
            return Err(AudioPortsConfigError::DuplicateConfigId(config_id));
        }
        self.presets.insert(config_id, preset);
        self.ordered_ids.push(config_id);
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.ordered_ids.len()
    }

    pub fn get_by_index(&self, index: usize) -> Option<&AudioPortsConfigPreset> {
        let id = self.ordered_ids.get(index)?;
        self.presets.get(id)
    }

    pub fn get_by_id(&self, config_id: u32) -> Option<&AudioPortsConfigPreset> {
        self.presets.get(&config_id)
    }

    pub fn enumerate_presets(&self) -> Vec<&AudioPortsConfigPreset> {
        self.ordered_ids
            .iter()
            .filter_map(|id| self.presets.get(id))
            .collect()
    }

    pub fn active_config_id(&self) -> Option<u32> {
        self.active_config_id
    }

    pub fn active_preset(&self) -> Option<&AudioPortsConfigPreset> {
        let id = self.active_config_id?;
        self.presets.get(&id)
    }

    pub fn phase(&self) -> ConfigSwitchPhase {
        self.phase
    }

    pub fn set_phase(&mut self, phase: ConfigSwitchPhase) {
        self.phase = phase;
    }

    pub fn pending_reset(&self) -> bool {
        self.pending_reset
    }

    pub fn history(&self) -> &[MainBusSwitchPlan] {
        &self.history
    }

    pub fn validate_all(&self) -> Result<(), AudioPortsConfigError> {
        if self.presets.is_empty() {
            return Err(AudioPortsConfigError::EmptyPresetList);
        }
        for preset in self.presets.values() {
            validate_preset(preset)?;
        }
        Ok(())
    }

    pub fn plan_main_bus_switch(
        &self,
        target_config_id: u32,
    ) -> Result<MainBusSwitchPlan, AudioPortsConfigError> {
        let Some(target) = self.presets.get(&target_config_id) else {
            return Err(AudioPortsConfigError::PresetNotFound(target_config_id));
        };

        let (prev_in, prev_out) = match self.active_preset() {
            Some(current) => (current.main_input_channels, current.main_output_channels),
            None => (0, 0),
        };
        let next_in = target.main_input_channels;
        let next_out = target.main_output_channels;
        let same_config = self.active_config_id == Some(target_config_id);
        let in_changed = prev_in != next_in;
        let out_changed = prev_out != next_out;
        let requires_silence_reset = !same_config || in_changed || out_changed;

        let reset_action = match (same_config, in_changed, out_changed) {
            (true, false, false) => SilenceResetAction::NoneRequired,
            (false, _, _) => SilenceResetAction::FlushAndClearAll,
            (true, true, true) => SilenceResetAction::FlushAndClearAll,
            (true, true, false) => SilenceResetAction::ClearInputBuffers,
            (true, false, true) => SilenceResetAction::ClearOutputBuffers,
        };

        let mut reset_port_ids = BTreeSet::new();
        if requires_silence_reset {
            for id in target.all_port_ids() {
                reset_port_ids.insert(id);
            }
            if let Some(current) = self.active_preset() {
                for id in current.all_port_ids() {
                    reset_port_ids.insert(id);
                }
            }
        }

        Ok(MainBusSwitchPlan {
            from_config_id: self.active_config_id,
            to_config_id: target_config_id,
            prev_main_in_channels: prev_in,
            prev_main_out_channels: prev_out,
            next_main_in_channels: next_in,
            next_main_out_channels: next_out,
            requires_deactivate: !self.phase.allows_config_switch() && requires_silence_reset,
            requires_silence_reset,
            reset_action,
            reset_port_ids,
        })
    }

    pub fn select_config(
        &mut self,
        target_config_id: u32,
    ) -> Result<MainBusSwitchPlan, AudioPortsConfigError> {
        if !self.presets.contains_key(&target_config_id) {
            return Err(AudioPortsConfigError::PresetNotFound(target_config_id));
        }

        match self.phase {
            ConfigSwitchPhase::Processing => {
                return Err(AudioPortsConfigError::SwitchRejectedWhileProcessing {
                    config_id: target_config_id,
                });
            }
            ConfigSwitchPhase::ActiveStopped => {
                return Err(AudioPortsConfigError::SwitchRejectedWhileActive {
                    config_id: target_config_id,
                });
            }
            ConfigSwitchPhase::Inactive => {}
        }

        let plan = self.plan_main_bus_switch(target_config_id)?;
        self.active_config_id = Some(target_config_id);
        self.pending_reset = plan.requires_silence_reset;
        self.history.push(plan.clone());
        Ok(plan)
    }

    pub fn verify_and_complete_silence_reset(
        &mut self,
        input_buffers: &BTreeMap<u32, Vec<Vec<f32>>>,
        output_buffers: &BTreeMap<u32, Vec<Vec<f32>>>,
        tail_frames_discarded: u64,
        eps: f32,
    ) -> Result<SilenceResetReport, AudioPortsConfigError> {
        let Some(active) = self.active_preset() else {
            return Err(AudioPortsConfigError::EmptyPresetList);
        };

        let mut cleared_input_ports = BTreeSet::new();
        let mut cleared_output_ports = BTreeSet::new();
        let mut cleared_channel_count = 0u64;

        for port in &active.input_ports {
            let Some(channels) = input_buffers.get(&port.port_id) else {
                return Err(AudioPortsConfigError::MissingSilenceBuffer {
                    port_id: port.port_id,
                    direction: PortDirection::Input,
                });
            };
            let expected = port.channel_count() as usize;
            if channels.len() != expected {
                return Err(AudioPortsConfigError::SilenceBufferCountMismatch {
                    port_id: port.port_id,
                    expected,
                    actual: channels.len(),
                });
            }
            for (ch_idx, samples) in channels.iter().enumerate() {
                for sample in samples {
                    let peak_abs = sample.abs();
                    if !peak_abs.is_finite() || peak_abs > eps {
                        return Err(AudioPortsConfigError::BufferNotSilent {
                            port_id: port.port_id,
                            channel: ch_idx,
                            peak_abs,
                        });
                    }
                }
                cleared_channel_count += 1;
            }
            cleared_input_ports.insert(port.port_id);
        }

        for port in &active.output_ports {
            let Some(channels) = output_buffers.get(&port.port_id) else {
                return Err(AudioPortsConfigError::MissingSilenceBuffer {
                    port_id: port.port_id,
                    direction: PortDirection::Output,
                });
            };
            let expected = port.channel_count() as usize;
            if channels.len() != expected {
                return Err(AudioPortsConfigError::SilenceBufferCountMismatch {
                    port_id: port.port_id,
                    expected,
                    actual: channels.len(),
                });
            }
            for (ch_idx, samples) in channels.iter().enumerate() {
                for sample in samples {
                    let peak_abs = sample.abs();
                    if !peak_abs.is_finite() || peak_abs > eps {
                        return Err(AudioPortsConfigError::BufferNotSilent {
                            port_id: port.port_id,
                            channel: ch_idx,
                            peak_abs,
                        });
                    }
                }
                cleared_channel_count += 1;
            }
            cleared_output_ports.insert(port.port_id);
        }

        self.pending_reset = false;
        Ok(SilenceResetReport {
            cleared_input_ports,
            cleared_output_ports,
            cleared_channel_count,
            tail_frames_discarded,
            is_silent_verified: true,
        })
    }
}

#[cfg(test)]
mod tests;
