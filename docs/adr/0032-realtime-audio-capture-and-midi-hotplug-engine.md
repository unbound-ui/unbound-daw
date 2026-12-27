# 0032：`cpal` 实时硬件音频输入采集与硬件 MIDI 热插拔状态机引擎

**Status**: accepted

我们决定在严格恪守全仓 `0 unsafe` / `0 extern`、`unbound-daw-core` / `unbound-daw-dsp` / `unbound-daw-mcp` 零 `cpal` / `midir` / `tokio` / `rfd` 驱动依赖以及实时回调零堆分配红线的前提下，在 `unbound-daw-core` 冻结跨层纯数据音频录制与 MIDI 热插拔事件契约（`audio_record.rs`），并在 `unbound-daw-audio` 中构建与既有 `cpal-backend` / `midi-hardware` 可选特性体系完全对称的 `AudioInputBackend`、`AudioRecorderTap`（无锁 `rtrb` 采集环）、`VirtualLoopbackAudioInputBackend`、`CpalAudioInputBackend` 及 `MidiPortWatcher` 热插拔事件状态机。具体确立四项架构决策：

1. **Wave 0 冻结的 `unbound_daw_core::audio_record` 跨层纯数据契约（`crates/unbound-daw-core/src/audio_record.rs` + `lib.rs`）**：
   - 为确保 `core` / `dsp` / `mcp` 维持零音频与 MIDI 驱动依赖，同时让 Wave 1A（音频/MIDI 引擎）、Wave 1C（桌面录制状态栏与设备面板）及 Wave 2（桌面桥接与 `app.daw.*` 控制面）共享唯一权威类型，在 `crates/unbound-daw-core/src/audio_record.rs` 冻结以下纯数据状态、设备描述、Take 元数据、热插拔事件与错误枚举：
     - **采集常量**：`DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ: u32 = 48_000`、`DEFAULT_AUDIO_CAPTURE_CHANNELS: u16 = 2`、`MAX_AUDIO_CAPTURE_CHANNELS: u16 = 8`。
     - **录制状态机（`AudioRecordState`）**：`#[serde(tag = "kind", rename_all = "snake_case")]`
       - `Idle`（默认空闲态）；
       - `Armed { track_id: TrackId, device_id: NonEmptyString, monitor_input: bool }`（已武装指定轨道与输入设备）；
       - `Recording { track_id: TrackId, device_id: NonEmptyString, start_tick: Tick, captured_frames: u64, dropped_frames: u64, peak_l: FiniteF64, peak_r: FiniteF64 }`（实时采集中，携带只读统计与 L/R 峰值）；
       - `Finalizing { track_id: TrackId, captured_frames: u64 }`（停止采集后非实时落盘 WAV、计算哈希并生成 `AudioAssetRef` + `AudioClip` 事务）；
       - `Failed { reason: String }`（设备断开、流构建失败或落盘异常态，可一键复位至 `Idle`）。
       - 提供确定性纯函数状态迁移校验 `AudioRecordState::can_transition_to(&self, next: &Self) -> bool`、`AudioRecordState::validate_transition(&self, next: &Self) -> Result<(), AudioRecordError>` 以及只读查询 `is_recording()`、`is_armed()`、`active_track_id()`。
     - **音频输入设备描述（`AudioInputDeviceInfo`）**：
       - `{ device_id: NonEmptyString, name: NonEmptyString, channels: u16, default_sample_rate_hz: u32, is_default: bool, is_virtual: bool }`；校验 `channels ∈ 1..=8` 与 `default_sample_rate_hz ∈ 8_000..=192_000`。
     - **已录制音频 Take 摘要（`AudioCaptureTake`）**：
       - `{ track_id: TrackId, start_tick: Tick, sample_rate_hz: u32, channels: u16, frame_count: u64, dropped_frames: u64, peak_linear: FiniteF64, asset_name: NonEmptyString, suggested_clip_name: NonEmptyString }`；提供 `validate(&self) -> Result<(), AudioRecordError>` 拦截零帧空录制（`AudioRecordError::EmptyCapture`）或非法采样率/声道数。
     - **硬件 MIDI 热插拔事件（`MidiHotplugEvent`）**：`#[serde(tag = "kind", rename_all = "snake_case")]`
       - `Connected { port: MidiPortDescriptor }`
       - `Disconnected { port: MidiPortDescriptor, was_active: bool }`
     - **错误契约（`AudioRecordError`）**：`InvalidStateTransition { from, to }`、`InvalidSampleRate(u32)`、`InvalidChannelCount(u16)`、`EmptyCapture`、`DeviceNotFound(String)`、`Value(#[from] ValueError)`。

2. **零分配无锁音频采集环与后端抽象（`crates/unbound-daw-audio/src/audio_input.rs`）**：
   - **固定容量无锁采集环（`AudioRecorderTap` / `AudioCaptureConsumer`）**：
     - 复用既有 `rtrb::RingBuffer<f32>`，提供 `create_audio_capture_ring(capacity_frames: usize) -> (AudioRecorderTap, AudioCaptureConsumer)`（默认容量 `DEFAULT_AUDIO_CAPTURE_RING_FRAMES = 65_536` 帧，即 `131_072` 个交错立体声 `f32` 样本，48 kHz 下约 `1.36 s` 抗抖动缓冲）。
     - `AudioRecorderTap` 驻留实时输入回调线程，仅持有 `rtrb::Producer<f32>` 与 `Arc<AudioCaptureCounters>`（内部全为 `AtomicU64` / `AtomicU32` 原子量，零互斥锁）：
       - `push_interleaved_f32(&mut self, samples: &[f32], input_channels: u16)`：按声道数执行零分配归一化——单声道复制到 `(s, s)`、立体声直通 `(l, r)`、3–8 声道按偶/奇声道等权归并至 `(l, r)`，同时过滤 `NaN`/`±Inf` 为 `0.0` 并原子更新 `captured_frames`、`dropped_frames`、`peak_l_bits`、`peak_r_bits`；当 `rtrb` 剩余槽位不足 `2` 时直接丢弃该帧并递增 `dropped_frames`，绝不阻塞或触发堆分配。
       - 同步提供 `push_interleaved_i16(&mut self, samples: &[i16], input_channels: u16)` 与 `push_interleaved_u16(&mut self, samples: &[u16], input_channels: u16)` 标量归一化入口，覆盖全部 `cpal` 常见硬件采样格式且零临时 `Vec` 分配。
       - `AudioRecorderTap::push_interleaved_*` 热路径严格满足 **0 堆分配 / 0 锁 / 0 文件 I/O / 0 `unsafe` / 0 `extern`**，纳入 `crates/unbound-daw-audio/tests/integration/` 的 **1024-block `assert_no_alloc`** 硬门禁测试。
     - `AudioCaptureConsumer` 驻留非实时控制/落盘线程，通过 `drain_stereo(&mut self, left: &mut Vec<f32>, right: &mut Vec<f32>) -> usize` 周期性拉取已采集样本，并通过 `counters()` 读取实时峰值与丢帧遥测以更新 `AudioRecordState::Recording`；停止录制后由非实时层编码为标准 PCM/Float WAV、写入 `.udaw` 工程资产并构造 `Command::RegisterAudioAsset` + `Command::AddAudioClip` 原子提交至 `TransactionBus`。
   - **纯 Rust 音频输入后端抽象（`AudioInputBackend` / `AudioInputStream`）**：
     - 定义 `AudioInputBackendKind { VirtualLoopback, NativeHardware }` 与 `AudioInputConfig { device_id: String, sample_rate_hz: u32, channels: u16, ring_capacity_frames: usize }`。
     - 定义 `AudioInputStream: Send` Trait：`device_info(&self) -> &AudioInputDeviceInfo`、`sample_rate_hz(&self) -> u32`、`channels(&self) -> u16`、`is_active(&self) -> bool`、`captured_frames(&self) -> u64`、`dropped_frames(&self) -> u64`、`stop(self: Box<Self>)`。
     - 定义 `AudioInputBackend` Trait：`backend_kind(&self) -> AudioInputBackendKind`、`list_input_devices(&self) -> Result<Vec<AudioInputDeviceInfo>, AudioError>`、`open_input_stream(&mut self, config: &AudioInputConfig, tap: AudioRecorderTap) -> Result<Box<dyn AudioInputStream>, AudioError>`。

3. **确定性 `VirtualLoopbackAudioInputBackend` 与 `cpal-backend` 原生硬件采集隔离（`audio_input.rs` + `cpal_input.rs`）**：
   - **无头确定性虚拟回环后端（默认编译启用）**：
     - 在 `crates/unbound-daw-audio/src/audio_input.rs` 实现 `VirtualLoopbackAudioInputBackend`，默认预置稳定设备 `DEFAULT_VIRTUAL_AUDIO_INPUT_ID = "virtual:audio-in-0"`（显示名 `"Virtual Audio Loopback 1"`，2 声道 `48_000 Hz`，`is_virtual = true`）。
     - 暴露 `VirtualAudioInjectHandle`：支持在测试中以零系统时钟、零随机性的方式注入确定性交错波形块（`inject_interleaved_f32` / `inject_sine_block`）或模拟设备热拔出（`disconnect`），使无声卡 Linux / Windows CI 可 100% 确定性验证：设备枚举 → 武装 → 实时无分配写入 `rtrb` → 消费端拉取 → `AudioCaptureTake` 校验 → WAV 资产打包与 `AudioAssetRef` 绑定闭环。
   - **`#[cfg(feature = "cpal-backend")]` 隔离的原生硬件采集（`crates/unbound-daw-audio/src/cpal_input.rs`）**：
     - 严格复用既有 `cpal-backend = ["dep:cpal"]` 可选特性（`default = []`，`.config/hakari.toml` 维持排除 `cpal`），确保工作区自身源码 **0 `unsafe` / 0 `extern`**。
     - `CpalAudioInputBackend` 通过 `cpal::default_host()` 枚举 `input_devices()`，生成稳定 `device_id = format!("hw:audio-in:{idx}:{display_name}")` 并按 `device_id` 升序排序（默认设备 `is_default = true`）。
     - 构建输入流时优先匹配目标采样率与 `SampleFormat::F32`（其次回退 `I16` / `U16`），分别委托 `tap.push_interleaved_f32` / `push_interleaved_i16` / `push_interleaved_u16`；错误回调仅原子递增 `stream_errors: AtomicU64` 并将 `active: AtomicBool` 置 `false`，绝不在回调线程 panic 或写日志。

4. **硬件 MIDI 热插拔状态机扩展（`crates/unbound-daw-audio/src/midi_ports.rs` + `midir_backend.rs`）**：
   - 沿用 Epoch 5 `ADR-0025` 建立的零隐式线程原则（`unbound-daw-audio` 严禁引入 `tokio` 或后台常驻轮询线程），扩展 `MidiPortWatcher` 为确定性热插拔事件发射器：
     - 新增 `MidiPortWatcher::poll_hotplug_events(&mut self, backend: &dyn MidiPortBackend, active_port_id: Option<&str>) -> Result<Vec<MidiHotplugEvent>, MidiPortError>`：
       1. 内部调用 `self.poll_diff(backend)?` 计算有序端口差分；
       2. 先按 `port_id` 升序将 `delta.removed` 映射为 `MidiHotplugEvent::Disconnected { port, was_active }`（其中 `was_active = active_port_id == Some(port.port_id.as_str())`），确保先断旧连新；
       3. 再按 `port_id` 升序将 `delta.added` 映射为 `MidiHotplugEvent::Connected { port }`。
     - **活动端口拔出防挂音不变量**：当事件流出现 `MidiHotplugEvent::Disconnected { was_active: true, .. }` 时，上层桥接必须立即调用既有 `midi_recorder::handle_midi_port_disconnect` 关闭旧句柄并向 `AudioEngineController` 下发 `EngineCommand::AllNotesOff`，防止悬空延音；随后若同类 `port_id` 再次触发 `MidiHotplugEvent::Connected`，上层可无损恢复重连。
     - **虚拟与原生双路径统一**：`VirtualLoopbackMidiBackend`（支持 `register_port` / `remove_port`）与 `#[cfg(feature = "midi-hardware")] MidirBackend`（保持 `midir = "0.11"` 且在 `.config/hakari.toml` 中维持排除）共享同一 `MidiPortWatcher::poll_hotplug_events` 状态机，确保无物理硬件 CI 100% 回归覆盖热插拔连接、活动端口断开防挂音与重连全路径。

## Considered Options

- **在 `unbound-daw-core` 中直接暴露 `cpal::Stream` 或 `midir::MidiInputConnection` 类型**：会破坏全仓最核心的分层隔离红线（`core`/`dsp`/`mcp` 零音频与 MIDI 驱动依赖），并导致纯算法/MCP 构建拉取平台音频与 MIDI 系统库；通过 `core::audio_record` 仅定义纯数据状态/设备描述/Take/热插拔事件，而将 `cpal` 与 `midir` 严格隔离在 `unbound-daw-audio` 的可选特性模块下，保持架构边界清晰无渗漏。
- **在 `cpal` 输入回调中直接向磁盘流式写 WAV 文件**：磁盘写入存在不可预测的系统调用阻塞与页缓存抖动，直接破坏实时音频回调确定性并违背零分配/零 I/O 红线；通过预分配无锁 `rtrb` 环形缓冲将实时采集与非实时消费/落盘彻底解耦，确保 1024-block `assert_no_alloc` 门禁稳定全绿。
- **在 `unbound-daw-audio` 内启动独立后台 `std::thread` 轮询 MIDI 与音频设备热插拔**：会引入不可控线程生命周期、增加无头测试竞态与关停悬挂风险；保持 `MidiPortWatcher` 为纯同步确定性状态机，由桌面 UI 主循环（Wave 2）按固定节拍（如 `500 ms`）或显式刷新指令驱动，既零竞态又 100% 可单测。

## Consequences

- Wave 0 冻结 `crates/unbound-daw-core/src/audio_record.rs`（`AudioRecordState`、`AudioInputDeviceInfo`、`AudioCaptureTake`、`MidiHotplugEvent`、`AudioRecordError`）与 `lib.rs` 导出后，Wave 1A 可在 `crates/unbound-daw-audio/src/{audio_input.rs, cpal_input.rs, midi_ports.rs, lib.rs}` 独立落地并补齐 1024-block `assert_no_alloc` 与虚拟 MIDI 热插拔集成测试，Wave 2 可直接消费冻结契约完成桌面控制面与状态栏接线。
- 无声卡、无 MIDI 硬件的 Linux / Windows CI 可通过 `VirtualLoopbackAudioInputBackend` 与 `VirtualLoopbackMidiBackend` 确定性验证全链路采集与热插拔回归；启用 `--features cpal-backend,midi-hardware` 时无缝对接真实声卡与 USB MIDI 硬件。
- 全仓持续保持 `0 unsafe` / `0 extern` / `.rs` 零注释、`core`/`dsp`/`mcp` 零驱动依赖以及单文件 `< 600` LOC 红线。
