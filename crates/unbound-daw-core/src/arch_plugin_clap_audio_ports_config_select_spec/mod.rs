use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioPortType {
    Mono,
    Stereo,
    Surround51,
    Surround71,
    Ambisonic,
    Custom(u32),
}

impl AudioPortType {
    pub fn expected_channel_count(self) -> Option<u32> {
        match self {
            Self::Mono => Some(1),
            Self::Stereo => Some(2),
            Self::Surround51 => Some(6),
            Self::Surround71 => Some(8),
            Self::Ambisonic | Self::Custom(_) => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
            Self::Ambisonic => "ambisonic",
            Self::Custom(_) => "custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPortSpec {
    pub port_id: u32,
    pub name: String,
    pub direction: PortDirection,
    pub port_type: AudioPortType,
    pub channel_count: u32,
    pub is_main: bool,
    pub supports_64bit: bool,
    pub in_place_pair_id: Option<u32>,
}

impl AudioPortSpec {
    pub fn new(
        port_id: u32,
        name: impl Into<String>,
        direction: PortDirection,
        port_type: AudioPortType,
        channel_count: u32,
        is_main: bool,
    ) -> Self {
        Self {
            port_id,
            name: name.into(),
            direction,
            port_type,
            channel_count,
            is_main,
            supports_64bit: true,
            in_place_pair_id: None,
        }
    }

    pub fn with_64bit(mut self, supports_64bit: bool) -> Self {
        self.supports_64bit = supports_64bit;
        self
    }

    pub fn with_in_place_pair(mut self, pair_id: u32) -> Self {
        self.in_place_pair_id = Some(pair_id);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPortsConfigPreset {
    pub config_id: u32,
    pub name: String,
    pub input_ports: Vec<AudioPortSpec>,
    pub output_ports: Vec<AudioPortSpec>,
    pub has_main_input: bool,
    pub has_main_output: bool,
    pub main_input_channel_count: u32,
    pub main_output_channel_count: u32,
    pub main_input_port_type: Option<AudioPortType>,
    pub main_output_port_type: Option<AudioPortType>,
}

impl AudioPortsConfigPreset {
    pub fn total_input_channels(&self) -> u32 {
        self.input_ports
            .iter()
            .fold(0u32, |acc, p| acc.saturating_add(p.channel_count))
    }

    pub fn total_output_channels(&self) -> u32 {
        self.output_ports
            .iter()
            .fold(0u32, |acc, p| acc.saturating_add(p.channel_count))
    }

    pub fn main_input_port(&self) -> Option<&AudioPortSpec> {
        self.input_ports.iter().find(|p| p.is_main)
    }

    pub fn main_output_port(&self) -> Option<&AudioPortSpec> {
        self.output_ports.iter().find(|p| p.is_main)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigSelectionPolicy {
    pub max_presets: usize,
    pub max_ports_per_direction: usize,
    pub max_channels_per_port: u32,
    pub max_total_channels: u32,
    pub require_main_output: bool,
    pub require_unique_names: bool,
    pub strict_in_place_symmetry: bool,
}

impl Default for ConfigSelectionPolicy {
    fn default() -> Self {
        Self {
            max_presets: 64,
            max_ports_per_direction: 32,
            max_channels_per_port: 64,
            max_total_channels: 256,
            require_main_output: false,
            require_unique_names: true,
            strict_in_place_symmetry: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginActivityState {
    Inactive,
    ActiveStopped,
    ActiveProcessing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigSwitchPlan {
    pub from_config_id: Option<u32>,
    pub target_config_id: u32,
    pub is_noop: bool,
    pub rescan_audio_ports: bool,
    pub rescan_latency: bool,
    pub rescan_tail: bool,
    pub rebuild_audio_buffers: bool,
    pub target_input_channels: u32,
    pub target_output_channels: u32,
    pub target_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigSwitchAuditEntry {
    pub revision: u64,
    pub timestamp_ms: u64,
    pub from_config_id: Option<u32>,
    pub to_config_id: u32,
    pub was_noop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigCatalogReport {
    pub preset_count: usize,
    pub config_ids: BTreeSet<u32>,
    pub total_input_ports: usize,
    pub total_output_ports: usize,
    pub max_input_channels: u32,
    pub max_output_channels: u32,
    pub presets_with_main_input: usize,
    pub presets_with_main_output: usize,
    pub current_config_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioPortsConfigError {
    InvalidPolicy(String),
    CatalogCapacityExceeded {
        max: usize,
    },
    EmptyPresetName {
        config_id: u32,
    },
    DuplicateConfigId {
        config_id: u32,
    },
    DuplicateConfigName {
        name: String,
    },
    TooManyPorts {
        config_id: u32,
        direction: PortDirection,
        count: usize,
        max: usize,
    },
    PortDirectionMismatch {
        config_id: u32,
        port_id: u32,
        expected: PortDirection,
        actual: PortDirection,
    },
    EmptyPortName {
        config_id: u32,
        port_id: u32,
    },
    DuplicatePortId {
        config_id: u32,
        direction: PortDirection,
        port_id: u32,
    },
    InvalidChannelCount {
        config_id: u32,
        port_id: u32,
        channels: u32,
        max: u32,
    },
    PortTypeChannelMismatch {
        config_id: u32,
        port_id: u32,
        port_type: AudioPortType,
        expected: u32,
        actual: u32,
    },
    TotalChannelsExceeded {
        config_id: u32,
        direction: PortDirection,
        total: u32,
        max: u32,
    },
    MultipleMainPorts {
        config_id: u32,
        direction: PortDirection,
    },
    MainPortFlagMismatch {
        config_id: u32,
        direction: PortDirection,
    },
    MainPortMetadataMismatch {
        config_id: u32,
        direction: PortDirection,
        field: &'static str,
    },
    MissingRequiredMainOutput {
        config_id: u32,
    },
    InvalidInPlacePair {
        config_id: u32,
        port_id: u32,
        pair_id: u32,
    },
    InPlacePairAsymmetric {
        config_id: u32,
        port_id: u32,
        pair_id: u32,
    },
    PresetNotFound {
        config_id: u32,
    },
    PluginMustBeInactive {
        state: PluginActivityState,
    },
    PluginSelectUnsupported,
    RevisionMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for AudioPortsConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(detail) => write!(f, "端口配置策略非法：{detail}"),
            Self::CatalogCapacityExceeded { max } => {
                write!(f, "端口预设数量超出策略上限：{max}")
            }
            Self::EmptyPresetName { config_id } => {
                write!(f, "预设 {config_id} 的名称不能为空")
            }
            Self::DuplicateConfigId { config_id } => {
                write!(f, "预设标识 {config_id} 重复注册")
            }
            Self::DuplicateConfigName { name } => {
                write!(f, "预设名称「{name}」已存在")
            }
            Self::TooManyPorts {
                config_id,
                direction,
                count,
                max,
            } => write!(
                f,
                "预设 {config_id} 的{}端口数量 {count} 超出上限 {max}",
                direction_label(*direction)
            ),
            Self::PortDirectionMismatch {
                config_id,
                port_id,
                expected,
                actual,
            } => write!(
                f,
                "预设 {config_id} 端口 {port_id} 方向不匹配：期望{}，实际{}",
                direction_label(*expected),
                direction_label(*actual)
            ),
            Self::EmptyPortName { config_id, port_id } => {
                write!(f, "预设 {config_id} 端口 {port_id} 的名称不能为空")
            }
            Self::DuplicatePortId {
                config_id,
                direction,
                port_id,
            } => write!(
                f,
                "预设 {config_id} 的{}列表存在重复端口标识 {port_id}",
                direction_label(*direction)
            ),
            Self::InvalidChannelCount {
                config_id,
                port_id,
                channels,
                max,
            } => write!(
                f,
                "预设 {config_id} 端口 {port_id} 声道数 {channels} 非法，允许范围为 1..={max}"
            ),
            Self::PortTypeChannelMismatch {
                config_id,
                port_id,
                port_type,
                expected,
                actual,
            } => write!(
                f,
                "预设 {config_id} 端口 {port_id} 类型 {} 期望 {expected} 声道，实际为 {actual}",
                port_type.display_name()
            ),
            Self::TotalChannelsExceeded {
                config_id,
                direction,
                total,
                max,
            } => write!(
                f,
                "预设 {config_id} 的{}总声道数 {total} 超出上限 {max}",
                direction_label(*direction)
            ),
            Self::MultipleMainPorts {
                config_id,
                direction,
            } => write!(
                f,
                "预设 {config_id} 的{}列表存在多个主端口",
                direction_label(*direction)
            ),
            Self::MainPortFlagMismatch {
                config_id,
                direction,
            } => write!(
                f,
                "预设 {config_id} 的{}主端口声明标志与端口列表不一致",
                direction_label(*direction)
            ),
            Self::MainPortMetadataMismatch {
                config_id,
                direction,
                field,
            } => write!(
                f,
                "预设 {config_id} 的{}主端口摘要字段「{field}」与实际主端口不一致",
                direction_label(*direction)
            ),
            Self::MissingRequiredMainOutput { config_id } => {
                write!(f, "预设 {config_id} 缺少策略要求的主输出端口")
            }
            Self::InvalidInPlacePair {
                config_id,
                port_id,
                pair_id,
            } => write!(
                f,
                "预设 {config_id} 端口 {port_id} 引用的原位配对端口 {pair_id} 不存在或声道数不一致"
            ),
            Self::InPlacePairAsymmetric {
                config_id,
                port_id,
                pair_id,
            } => write!(
                f,
                "预设 {config_id} 端口 {port_id} 与配对端口 {pair_id} 的原位配对关系不对称"
            ),
            Self::PresetNotFound { config_id } => {
                write!(f, "未找到标识为 {config_id} 的端口配置预设")
            }
            Self::PluginMustBeInactive { state } => {
                write!(
                    f,
                    "仅允许在插件未激活状态切换端口配置，当前状态为{}",
                    activity_label(*state)
                )
            }
            Self::PluginSelectUnsupported => {
                write!(f, "插件未声明支持切换音频端口配置预设")
            }
            Self::RevisionMismatch { expected, actual } => {
                write!(f, "切换计划版本号不匹配：期望 {expected}，当前 {actual}")
            }
        }
    }
}

impl std::error::Error for AudioPortsConfigError {}

fn direction_label(direction: PortDirection) -> &'static str {
    match direction {
        PortDirection::Input => "输入",
        PortDirection::Output => "输出",
    }
}

fn activity_label(state: PluginActivityState) -> &'static str {
    match state {
        PluginActivityState::Inactive => "未激活",
        PluginActivityState::ActiveStopped => "已激活但已停止",
        PluginActivityState::ActiveProcessing => "正在处理音频",
    }
}

#[derive(Debug, Clone)]
pub struct AudioPortsConfigCatalog {
    policy: ConfigSelectionPolicy,
    presets: BTreeMap<u32, AudioPortsConfigPreset>,
    name_index: BTreeMap<String, u32>,
    current_config_id: Option<u32>,
    revision: u64,
    audit_log: Vec<ConfigSwitchAuditEntry>,
}

impl AudioPortsConfigCatalog {
    pub fn new(policy: ConfigSelectionPolicy) -> Result<Self, AudioPortsConfigError> {
        if policy.max_presets == 0 {
            return Err(AudioPortsConfigError::InvalidPolicy(
                "最大预设数量必须大于 0".to_string(),
            ));
        }
        if policy.max_ports_per_direction == 0 {
            return Err(AudioPortsConfigError::InvalidPolicy(
                "单方向最大端口数量必须大于 0".to_string(),
            ));
        }
        if policy.max_channels_per_port == 0 {
            return Err(AudioPortsConfigError::InvalidPolicy(
                "单端口最大声道数必须大于 0".to_string(),
            ));
        }
        if policy.max_total_channels < policy.max_channels_per_port {
            return Err(AudioPortsConfigError::InvalidPolicy(
                "总声道数上限不能小于单端口声道数上限".to_string(),
            ));
        }
        Ok(Self {
            policy,
            presets: BTreeMap::new(),
            name_index: BTreeMap::new(),
            current_config_id: None,
            revision: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> ConfigSelectionPolicy {
        self.policy
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn audit_log(&self) -> &[ConfigSwitchAuditEntry] {
        &self.audit_log
    }

    pub fn register_preset(
        &mut self,
        preset: AudioPortsConfigPreset,
    ) -> Result<(), AudioPortsConfigError> {
        if self.presets.len() >= self.policy.max_presets {
            return Err(AudioPortsConfigError::CatalogCapacityExceeded {
                max: self.policy.max_presets,
            });
        }
        if self.presets.contains_key(&preset.config_id) {
            return Err(AudioPortsConfigError::DuplicateConfigId {
                config_id: preset.config_id,
            });
        }
        if self.policy.require_unique_names && self.name_index.contains_key(&preset.name) {
            return Err(AudioPortsConfigError::DuplicateConfigName { name: preset.name });
        }
        self.validate_preset(&preset)?;
        let config_id = preset.config_id;
        let name = preset.name.clone();
        self.presets.insert(config_id, preset);
        if self.policy.require_unique_names {
            self.name_index.insert(name, config_id);
        }
        Ok(())
    }

    pub fn remove_preset(
        &mut self,
        config_id: u32,
    ) -> Result<AudioPortsConfigPreset, AudioPortsConfigError> {
        let removed = self
            .presets
            .remove(&config_id)
            .ok_or(AudioPortsConfigError::PresetNotFound { config_id })?;
        if self.policy.require_unique_names {
            self.name_index.remove(&removed.name);
        }
        if self.current_config_id == Some(config_id) {
            self.current_config_id = None;
        }
        Ok(removed)
    }

    pub fn enumerate_presets(&self) -> Vec<&AudioPortsConfigPreset> {
        self.presets.values().collect()
    }

    pub fn find_by_id(&self, config_id: u32) -> Option<&AudioPortsConfigPreset> {
        self.presets.get(&config_id)
    }

    pub fn find_by_name(&self, name: &str) -> Option<&AudioPortsConfigPreset> {
        if self.policy.require_unique_names {
            return self
                .name_index
                .get(name)
                .and_then(|id| self.presets.get(id));
        }
        self.presets.values().find(|p| p.name == name)
    }

    pub fn find_by_main_channels(
        &self,
        input_channels: Option<u32>,
        output_channels: Option<u32>,
    ) -> Vec<&AudioPortsConfigPreset> {
        self.presets
            .values()
            .filter(|preset| {
                let in_ok = match input_channels {
                    Some(ch) => preset.has_main_input && preset.main_input_channel_count == ch,
                    None => true,
                };
                let out_ok = match output_channels {
                    Some(ch) => preset.has_main_output && preset.main_output_channel_count == ch,
                    None => true,
                };
                in_ok && out_ok
            })
            .collect()
    }

    pub fn current_config(&self) -> Option<&AudioPortsConfigPreset> {
        self.current_config_id.and_then(|id| self.presets.get(&id))
    }

    pub fn validate_preset(
        &self,
        preset: &AudioPortsConfigPreset,
    ) -> Result<(), AudioPortsConfigError> {
        if preset.name.trim().is_empty() {
            return Err(AudioPortsConfigError::EmptyPresetName {
                config_id: preset.config_id,
            });
        }
        self.validate_direction_ports(
            preset.config_id,
            PortDirection::Input,
            &preset.input_ports,
            preset.has_main_input,
            preset.main_input_channel_count,
            preset.main_input_port_type,
        )?;
        self.validate_direction_ports(
            preset.config_id,
            PortDirection::Output,
            &preset.output_ports,
            preset.has_main_output,
            preset.main_output_channel_count,
            preset.main_output_port_type,
        )?;
        if self.policy.require_main_output && !preset.has_main_output {
            return Err(AudioPortsConfigError::MissingRequiredMainOutput {
                config_id: preset.config_id,
            });
        }
        self.validate_in_place_pairs(preset)?;
        Ok(())
    }

    fn validate_direction_ports(
        &self,
        config_id: u32,
        direction: PortDirection,
        ports: &[AudioPortSpec],
        declared_has_main: bool,
        declared_main_channels: u32,
        declared_main_type: Option<AudioPortType>,
    ) -> Result<(), AudioPortsConfigError> {
        if ports.len() > self.policy.max_ports_per_direction {
            return Err(AudioPortsConfigError::TooManyPorts {
                config_id,
                direction,
                count: ports.len(),
                max: self.policy.max_ports_per_direction,
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut total_channels = 0u32;
        let mut main_port: Option<&AudioPortSpec> = None;
        for port in ports {
            if port.direction != direction {
                return Err(AudioPortsConfigError::PortDirectionMismatch {
                    config_id,
                    port_id: port.port_id,
                    expected: direction,
                    actual: port.direction,
                });
            }
            if port.name.trim().is_empty() {
                return Err(AudioPortsConfigError::EmptyPortName {
                    config_id,
                    port_id: port.port_id,
                });
            }
            if !seen_ids.insert(port.port_id) {
                return Err(AudioPortsConfigError::DuplicatePortId {
                    config_id,
                    direction,
                    port_id: port.port_id,
                });
            }
            if port.channel_count == 0 || port.channel_count > self.policy.max_channels_per_port {
                return Err(AudioPortsConfigError::InvalidChannelCount {
                    config_id,
                    port_id: port.port_id,
                    channels: port.channel_count,
                    max: self.policy.max_channels_per_port,
                });
            }
            if let Some(expected) = port.port_type.expected_channel_count()
                && port.channel_count != expected
            {
                return Err(AudioPortsConfigError::PortTypeChannelMismatch {
                    config_id,
                    port_id: port.port_id,
                    port_type: port.port_type,
                    expected,
                    actual: port.channel_count,
                });
            }
            total_channels = total_channels.checked_add(port.channel_count).ok_or(
                AudioPortsConfigError::TotalChannelsExceeded {
                    config_id,
                    direction,
                    total: u32::MAX,
                    max: self.policy.max_total_channels,
                },
            )?;
            if total_channels > self.policy.max_total_channels {
                return Err(AudioPortsConfigError::TotalChannelsExceeded {
                    config_id,
                    direction,
                    total: total_channels,
                    max: self.policy.max_total_channels,
                });
            }
            if port.is_main {
                if main_port.is_some() {
                    return Err(AudioPortsConfigError::MultipleMainPorts {
                        config_id,
                        direction,
                    });
                }
                main_port = Some(port);
            }
        }
        match (declared_has_main, main_port) {
            (true, Some(port)) => {
                if declared_main_channels != port.channel_count {
                    return Err(AudioPortsConfigError::MainPortMetadataMismatch {
                        config_id,
                        direction,
                        field: "main_channel_count",
                    });
                }
                if declared_main_type != Some(port.port_type) {
                    return Err(AudioPortsConfigError::MainPortMetadataMismatch {
                        config_id,
                        direction,
                        field: "main_port_type",
                    });
                }
            }
            (false, None) => {
                if declared_main_channels != 0 {
                    return Err(AudioPortsConfigError::MainPortMetadataMismatch {
                        config_id,
                        direction,
                        field: "main_channel_count",
                    });
                }
                if declared_main_type.is_some() {
                    return Err(AudioPortsConfigError::MainPortMetadataMismatch {
                        config_id,
                        direction,
                        field: "main_port_type",
                    });
                }
            }
            _ => {
                return Err(AudioPortsConfigError::MainPortFlagMismatch {
                    config_id,
                    direction,
                });
            }
        }
        Ok(())
    }

    fn validate_in_place_pairs(
        &self,
        preset: &AudioPortsConfigPreset,
    ) -> Result<(), AudioPortsConfigError> {
        let inputs: BTreeMap<u32, &AudioPortSpec> =
            preset.input_ports.iter().map(|p| (p.port_id, p)).collect();
        let outputs: BTreeMap<u32, &AudioPortSpec> =
            preset.output_ports.iter().map(|p| (p.port_id, p)).collect();
        for port in &preset.input_ports {
            if let Some(pair_id) = port.in_place_pair_id {
                let Some(peer) = outputs.get(&pair_id) else {
                    return Err(AudioPortsConfigError::InvalidInPlacePair {
                        config_id: preset.config_id,
                        port_id: port.port_id,
                        pair_id,
                    });
                };
                if peer.channel_count != port.channel_count {
                    return Err(AudioPortsConfigError::InvalidInPlacePair {
                        config_id: preset.config_id,
                        port_id: port.port_id,
                        pair_id,
                    });
                }
                if self.policy.strict_in_place_symmetry
                    && peer.in_place_pair_id != Some(port.port_id)
                {
                    return Err(AudioPortsConfigError::InPlacePairAsymmetric {
                        config_id: preset.config_id,
                        port_id: port.port_id,
                        pair_id,
                    });
                }
            }
        }
        for port in &preset.output_ports {
            if let Some(pair_id) = port.in_place_pair_id {
                let Some(peer) = inputs.get(&pair_id) else {
                    return Err(AudioPortsConfigError::InvalidInPlacePair {
                        config_id: preset.config_id,
                        port_id: port.port_id,
                        pair_id,
                    });
                };
                if peer.channel_count != port.channel_count {
                    return Err(AudioPortsConfigError::InvalidInPlacePair {
                        config_id: preset.config_id,
                        port_id: port.port_id,
                        pair_id,
                    });
                }
                if self.policy.strict_in_place_symmetry
                    && peer.in_place_pair_id != Some(port.port_id)
                {
                    return Err(AudioPortsConfigError::InPlacePairAsymmetric {
                        config_id: preset.config_id,
                        port_id: port.port_id,
                        pair_id,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn validate_and_prepare_switch(
        &self,
        state: PluginActivityState,
        target_config_id: u32,
        plugin_supports_select: bool,
    ) -> Result<ConfigSwitchPlan, AudioPortsConfigError> {
        if !plugin_supports_select {
            return Err(AudioPortsConfigError::PluginSelectUnsupported);
        }
        if state != PluginActivityState::Inactive {
            return Err(AudioPortsConfigError::PluginMustBeInactive { state });
        }
        let target =
            self.presets
                .get(&target_config_id)
                .ok_or(AudioPortsConfigError::PresetNotFound {
                    config_id: target_config_id,
                })?;
        let is_noop = self.current_config_id == Some(target_config_id);
        Ok(ConfigSwitchPlan {
            from_config_id: self.current_config_id,
            target_config_id,
            is_noop,
            rescan_audio_ports: !is_noop,
            rescan_latency: !is_noop,
            rescan_tail: !is_noop,
            rebuild_audio_buffers: !is_noop,
            target_input_channels: target.total_input_channels(),
            target_output_channels: target.total_output_channels(),
            target_revision: self.revision,
        })
    }

    pub fn commit_switch(
        &mut self,
        plan: &ConfigSwitchPlan,
        timestamp_ms: u64,
    ) -> Result<ConfigSwitchAuditEntry, AudioPortsConfigError> {
        if plan.target_revision != self.revision {
            return Err(AudioPortsConfigError::RevisionMismatch {
                expected: plan.target_revision,
                actual: self.revision,
            });
        }
        if !self.presets.contains_key(&plan.target_config_id) {
            return Err(AudioPortsConfigError::PresetNotFound {
                config_id: plan.target_config_id,
            });
        }
        self.current_config_id = Some(plan.target_config_id);
        self.revision = self.revision.saturating_add(1);
        let entry = ConfigSwitchAuditEntry {
            revision: self.revision,
            timestamp_ms,
            from_config_id: plan.from_config_id,
            to_config_id: plan.target_config_id,
            was_noop: plan.is_noop,
        };
        self.audit_log.push(entry.clone());
        Ok(entry)
    }

    pub fn build_report(&self) -> Result<ConfigCatalogReport, AudioPortsConfigError> {
        let mut config_ids = BTreeSet::new();
        let mut total_input_ports = 0usize;
        let mut total_output_ports = 0usize;
        let mut max_input_channels = 0u32;
        let mut max_output_channels = 0u32;
        let mut presets_with_main_input = 0usize;
        let mut presets_with_main_output = 0usize;
        for preset in self.presets.values() {
            self.validate_preset(preset)?;
            config_ids.insert(preset.config_id);
            total_input_ports += preset.input_ports.len();
            total_output_ports += preset.output_ports.len();
            max_input_channels = max_input_channels.max(preset.total_input_channels());
            max_output_channels = max_output_channels.max(preset.total_output_channels());
            if preset.has_main_input {
                presets_with_main_input += 1;
            }
            if preset.has_main_output {
                presets_with_main_output += 1;
            }
        }
        Ok(ConfigCatalogReport {
            preset_count: self.presets.len(),
            config_ids,
            total_input_ports,
            total_output_ports,
            max_input_channels,
            max_output_channels,
            presets_with_main_input,
            presets_with_main_output,
            current_config_id: self.current_config_id,
        })
    }
}

#[cfg(test)]
mod tests;
