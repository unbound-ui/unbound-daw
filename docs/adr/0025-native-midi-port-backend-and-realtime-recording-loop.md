# 0025：原生硬件 MIDI 端口接入、虚拟回环后端与实时录谱/过录事务闭环

**Status**: accepted

我们决定在 `unbound-daw-audio` 中基于 Epoch 4 已建立的纯 Rust 零分配 MIDI 输入事件队列（`ADR-0019` / `midi_input.rs`），构建跨平台 `MidiPortBackend` / `MidiInputPort` 端口抽象、默认启用的确定性无头 `VirtualLoopbackMidiBackend`、可选 `midi-hardware` 特性隔离的原生硬件 MIDI 接入层，并在 `unbound-daw-core` 与 `unbound-daw-audio` 之间建立覆盖 Record Arm、预备拍（Count-in）、实时输入监听、Replace / Overdub 模式、网格量化与事务级一键 Undo/Redo 的实时录谱闭环；同时严格恪守全仓 `0 unsafe` / `0 extern`、`core` / `dsp` / `mcp` 零音频或 MIDI 驱动依赖以及实时回调零堆分配红线。具体确立五项架构决策：

1. **纯 Rust 硬件/虚拟 MIDI 端口抽象与热插拔快照差分（`crates/unbound-daw-audio/src/midi_ports.rs`）**：
   - **端口后端抽象（`MidiPortBackend` / `MidiInputPort`）**：
     - 定义纯 Rust 后端 Trait `MidiPortBackend`：
       - `fn backend_kind(&self) -> MidiBackendKind`（`VirtualLoopback` / `NativeHardware`）；
       - `fn list_input_ports(&self) -> Result<Vec<MidiPortDescriptor>, MidiPortError>`（按稳定 `port_id` 排序，确保跨平台枚举确定性）；
       - `fn open_input_port(&mut self, port_id: &str, producer: MidiInputProducer) -> Result<Box<dyn MidiInputPort>, MidiPortError>`；
     - 定义已打开端口句柄 Trait `MidiInputPort: Send`：提供 `descriptor(&self) -> &MidiPortDescriptor`、`is_connected(&self) -> bool` 与显式关闭方法 `close(self: Box<Self>)`。
     - 硬件或虚拟端口回调收到原始 MIDI 字节流时，调用 `MidiInputEvent::from_short_bytes` 在零堆分配路径下解析为 `Copy` POD 事件并压入 `MidiInputProducer`（队列满时静默计数丢弃并递增 `dropped_queue_full`，绝不阻塞驱动回调线程）。
   - **无隐式线程的热插拔轮询器（`MidiPortWatcher`）**：
     - `unbound-daw-audio` 严禁依赖 `tokio` 或在库内私自派生常驻轮询线程；提供纯同步状态机 `MidiPortWatcher::poll_diff(&mut self, backend: &dyn MidiPortBackend) -> Result<MidiPortDelta, MidiPortError>`，输出 `{ added: Vec<MidiPortDescriptor>, removed: Vec<MidiPortDescriptor>, current: Vec<MidiPortDescriptor> }`。
     - 当当前选定输入端口出现在 `removed` 列表或 `is_connected() == false` 时，由桥接层安全关闭旧句柄、向 `AudioEngineController` 下发 `EngineCommand::AllNotesOff` 防止挂音，并将连接状态切回 `Disconnected` 等待重连。

2. **默认启用的确定性 `VirtualLoopbackMidiBackend` 与 `midi-hardware` 可选特性隔离**：
   - **无头确定性虚拟回环后端（默认编译启用）**：
     - 在 `crates/unbound-daw-audio/src/midi_ports.rs` 实现纯 Rust 内存态 `VirtualLoopbackMidiBackend`，默认预置稳定端口 `port_id = "virtual:loopback-0"`（显示名 `"Virtual MIDI Loopback 1"`），并允许测试动态注册/移除虚拟端口以模拟热插拔。
     - 暴露 `VirtualMidiInjectHandle`：支持以确定性 `sample_offset: u32` 注入原始 3 字节短消息（`inject_short_bytes`）或强类型 `MidiInputEvent`（`inject_event`），直接写入已连接端口的 `MidiInputProducer`。全链路零系统时钟、零 OS 驱动、零随机性，确保无物理 MIDI 外设的 Linux / Windows CI 环境 100% 确定性验证录谱、过录、量化与热插拔回归。
   - **可选 `midi-hardware` 特性与 `cargo-hakari` 边界防护**：
     - 仅在 `crates/unbound-daw-audio/Cargo.toml` 新增可选依赖 `midir = { workspace = true, optional = true }` 与特性 `midi-hardware = ["dep:midir"]`（与既有 `cpal-backend = ["dep:cpal"]` 完全对称，`default = []` 保持零硬件驱动默认构建）；仅在 `#[cfg(feature = "midi-hardware")]` 下编译 `crates/unbound-daw-audio/src/midir_backend.rs`（`MidirBackend` 实现 `MidiPortBackend`），工作区自身源码严格维持 `0 unsafe` / `0 extern` / 零 C++ FFI。
     - 在 `.config/hakari.toml` 的 `[final-excludes] third-party` 中将 `{ name = "midir" }` 与 `{ name = "cpal" }` 一并排除，确保 `crates/workspace-hack` 绝不将平台 MIDI 驱动特性渗入 `unbound-daw-core`、`unbound-daw-dsp` 或 `unbound-daw-mcp`，并经 `cargo hakari verify` 与 `cargo tree` 门禁强校验。

3. **Wave 0 冻结的 `unbound-daw-core::midi_record` 共享契约（`crates/unbound-daw-core/src/midi_record.rs` + `model.rs` / `bus.rs`）**：
   - 为确保 Wave 1A（`core` / `audio`）与 Wave 1C（桌面 `views/{tracks,transport}.rs` 录谱武装与端口选择 UI）零耦合并行开发，在 Wave 0 向 `unbound-daw-core` 沉淀纯数据与事务契约（零 DSP / 音频 / UI 依赖）：
     - **端口与设备选择**：
       - `MidiPortDescriptor { port_id: NonEmptyString, name: NonEmptyString, is_virtual: bool, connected: bool }`
       - `MidiInputDeviceSelection`：`#[serde(tag = "kind", rename_all = "snake_case")]` 枚举 `None | VirtualLoopback | SpecificPort { port_id: NonEmptyString }`（默认 `VirtualLoopback` 或按未武装态默认 `None`）
     - **录谱配置与音轨武装（Schema v1 零破坏兼容）**：
       - `MidiRecordMode`：`Overdub`（默认）| `Replace`
       - `MidiQuantizeGrid`：`Off`（默认）| `Quarter`（`960` tick）| `Eighth`（`480` tick）| `Sixteenth`（`240` tick）| `ThirtySecond`（`120` tick）| `TripletEighth`（`320` tick），提供 `step_ticks(self) -> Option<u64>` 精确整数步长映射；
       - `CountInBars(u8)`：强类型新类型（合法值 `0..=4`，默认 `1`，越界返回 `MidiRecordError::InvalidCountInBars(u8)`）；
       - `TrackRecordArm { armed: bool, monitor_input: bool, input_channel: Option<u8>, input_device: MidiInputDeviceSelection }`，以 `#[serde(default)]` 挂入 `Track::record_arm`，旧版 Schema v1 `.udaw` 文件无需迁移即可无损加载；校验 `input_channel` 若为 `Some(ch)` 必须满足 `ch < 16`。
     - **录谱结果与会话状态**：
       - `RecordedMidiNote { abs_start_tick: Tick, duration: TickDuration, pitch: MidiPitch, velocity: MidiVelocity }`
       - `MidiRecordSessionState`：`Idle | CountIn { remaining_ticks: u64 } | Recording { start_tick: Tick, active_note_count: usize, recorded_note_count: usize }`
     - **统一事务总线命令（`bus.rs`）**：
       - `Command::SetTrackRecordArm { track_id: TrackId, record_arm: TrackRecordArm }`
       - `Command::CommitRecordedMidiTake { track_id: TrackId, mode: MidiRecordMode, quantize: MidiQuantizeGrid, take_range: TickRange, notes: Vec<RecordedMidiNote>, new_clip_id: ClipId, clip_name: NonEmptyString, allocated_note_ids: Vec<NoteId> }`

4. **零分配实时采集与预备拍（Count-in）管线（`crates/unbound-daw-audio/src/midi_recorder.rs`）**：
   - 定义纯 `Copy` 采样级事件 `TimestampedMidiEvent { frame: SampleFrame, event: MidiInputEvent }` 与预分配固定容量无锁采集环 `create_midi_record_ring(capacity: usize) -> (MidiRecordProducer, MidiRecordConsumer)`（基于既有 `rtrb`，默认容量 `4096` 事件）。
   - 定义 `MidiRecorderTap`：挂载于实时消费循环，输入当前块起始 `block_start_frame: SampleFrame`、`block_frames: u32`、当前 `MidiInputRoute`、`monitor_input: bool` 与 `record_start_frame: Option<SampleFrame>`：
     - **输入监听（Monitor）**：当 `monitor_input == true` 时，匹配 `MidiChannelFilter` 的 `NoteOn` / `NoteOff` / `AllNotesOff` 实时转发至 `AudioEngineController`，即使处于预备拍期间也可零延迟听到演奏音色；
     - **预备拍门控（Count-in）**：根据 `CountInBars` 与 `Timebase` 预先换算 `count_in_frames` 并设定 `record_start_frame = punch_in_frame`；事件绝对帧 `event_frame = block_start_frame + event.sample_offset` 早于 `record_start_frame` 时仅执行监听、不写入录谱采集环；到达或超过 `record_start_frame` 时精确写入 `MidiRecordProducer`；
     - **零分配硬门禁**：`MidiRecorderTap::process_block` 热路径严格 **0 堆分配 / 0 锁 / 0 `unsafe`**，纳入 `crates/unbound-daw-audio/tests/integration/main.rs` 1024-block `assert_no_alloc` 门禁。

5. **核心音符配对、网格量化与 Overdub / Replace 事务级归并（`crates/unbound-daw-core/src/midi_record.rs`）**：
   - **采样帧到 `PPQ = 960` 精确拍点换算与配对（`assemble_recorded_notes`）**：
     - 停止录谱时，在非实时线程按 `Timebase::sample_to_tick(frame, sample_rate, RoundingMode::Nearest)` 将采集到的 `(SampleFrame, MidiPitch, velocity, is_note_on)` 序列映射至 `PPQ = 960` 拍点；
     - 按 `pitch` 维护确定性 FIFO 队列配对 `NoteOn` 与 `NoteOff`；录谱结束时仍未抬键的音符自动截断至 `take_range.end()`，若起止重合则钳制为 `TickDuration::new(1)`；
   - **整数网格量化（`quantize_recorded_notes`）**：
     - 当 `quantize != MidiQuantizeGrid::Off` 且步长为 $G$ 时，起音按精确整数四舍五入 $t' = \lfloor (t + G/2) / G \rfloor \cdot G$ 吸附至最近网格点，并钳制在 `[take_range.start(), take_range.end() - 1]` 内，音符时值至少为 `1` tick 且右边界不超过 `take_range.end()`；
   - **Overdub（过录）与 Replace（替换）合并语义**：
     - **`MidiRecordMode::Overdub`**：保留轨道上所有既有 `MidiClip` 及其音符；将新录制的音符按时间位置归并——若 `take_range` 与一个或多个既有 Clip 重叠，则将重叠 Clip 区间扩展合并为单一连续非重叠 `MidiClip`（保持既有音符不变，若新录音符与旧音符 `(abs_start_tick, pitch)` 完全重合则以新录音符覆盖，防止双触发叠音）；若无重叠则创建新 `MidiClip(new_clip_id)`；
     - **`MidiRecordMode::Replace`**：清除轨道上完全落入 `take_range` 的既有 `MidiClip`；对部分跨过 `take_range.start()` 或 `take_range.end()` 的既有 `MidiClip`，自动按边界裁剪并保留区间外音符（跨边界音符同步截断至裁剪边界）；随后在 `take_range` 内写入新录制的 `MidiClip(new_clip_id)`；
   - **单一事务原子提交与对称 Undo/Redo**：
     - `Command::CommitRecordedMidiTake` 在 `TransactionBus::dispatch` 中作为单条原子事务执行并经 `Project::validate` 校验（保证同轨无重叠 Clip、所有音符位于 Clip 边界内、`IdAllocator` 单调推进）；
     - 一次 `bus.undo()` 100% 还原录谱前工程状态（包括 Replace 被裁掉的旧 Clip），一次 `bus.redo()` 100% 精确重放本次 Take。

## Considered Options

- **直接将 `midir` 设为 `unbound-daw-audio` 的默认强依赖并在 `core` 中暴露硬件端口句柄**：会迫使无头 Linux/Windows CI 与纯算法测试拉取 OS 原生 MIDI 驱动（ALSA / WinMM / CoreMIDI）构建依赖，且破坏 `core`/`dsp`/`mcp` 零驱动依赖的分层红线；采用 `MidiPortBackend` Trait + 默认 `VirtualLoopbackMidiBackend` + 可选 `midi-hardware` 特性（并同步写入 `.config/hakari.toml` 排除）兼顾了真机原生硬件接入与 CI 100% 确定性测试。
- **在实时音频回调中直接执行 `BTreeMap` 音符配对、量化与 `TransactionBus` 提交**：会引入堆分配与锁竞争，违背实时回调零分配红线并引发爆音/XRun；采用预分配 `rtrb` 采样时间戳环形采集 + 停止录谱后在非实时线程一次性归并提交为 `Command::CommitRecordedMidiTake`，既保实时确定性，又天然获得单步事务 Undo/Redo 语义。
- **将 Overdub / Replace 拆分为多条零散 `RemoveMidiClip` + `AddMidiClip` + `AddMidiNote` 外部拼装命令**：会让调用方（桌面桥接与测试）各自重复实现跨边界 Clip 裁剪、重叠合并与 ID 分配逻辑，且容易遗漏不变量校验；收敛为 `core::midi_record` 内的单一权威命令 `Command::CommitRecordedMidiTake` 符合 Pit of Success 原则。

## Consequences

- Wave 0 冻结 `unbound_daw_core::midi_record` 共享类型、`Track::record_arm`、`Command::{SetTrackRecordArm, CommitRecordedMidiTake}` 以及 `midir` 可选依赖与 `.config/hakari.toml` 排除后，Wave 1A 可在 `core/src/midi_record.rs` 与 `audio/src/{midi_ports,midi_recorder,midir_backend}.rs` 独立推进，Wave 1C 可并行开发录谱武装/端口选择/预备拍视图，二者零文件冲突。
- 无硬件 CI 通过 `VirtualLoopbackMidiBackend` 可端到端验证 Record Arm → Count-in → 实时输入监听 → Overdub / Replace → 网格量化 → 事务提交与一键 Undo/Redo 完整闭环；开启 `--features midi-hardware` 时无缝对接真实 USB/虚拟 MIDI 键盘。
- 全仓继续保持 `0 unsafe` / `0 extern` / `.rs` 零注释、`core`/`dsp`/`mcp` 零驱动依赖以及 `assert_no_alloc` 实时零分配门禁。
