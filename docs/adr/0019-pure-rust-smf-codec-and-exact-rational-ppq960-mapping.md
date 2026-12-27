# 0019：纯 Rust `.mid` SMF Format 0/1 编解码、`PPQ=960` 精确有理数映射与纯 Rust MIDI 输入事件抽象

**Status**: accepted

我们决定在 `unbound-daw-core` 中以纯 Rust 零第三方依赖实现标准 MIDI 文件（Standard MIDI File, SMF Format 0 / Format 1）编解码器，统一采用 `PPQ = 960` 精确有理数拍点映射；并在 `unbound-daw-audio` 中建立纯 Rust 零分配硬件 MIDI 输入事件抽象与无锁路由契约，同时保持 `unbound-daw-core` 零 `cpal` / `tokio` / `rtrb` 依赖与全仓零 `unsafe`：

1. **纯 Rust 零第三方依赖 SMF Format 0/1 编解码契约（`crates/unbound-daw-core/src/smf.rs`）**：
   - **严格二进制解析与预算防护（防 OOM / 防畸形文件崩溃）**：
     - **VLQ（Variable-Length Quantity）**：严格实现 1–4 字节大端 7-bit 变长整数编解码（每字节 `0x80` 为延续标志，合法值域 `0..=0x0FFF_FFFF`）；超过 4 字节或数据提前截断一律返回 `SmfError::InvalidVlq`。
     - **`MThd` 头部校验**：魔数必须为 `b"MThd"` 且块长 `>= 6`（标准 6 字节，超出部分按声明长度安全跳过）；`format` 仅接受 `0`（单轨）与 `1`（多轨同步），遇到 Format 2 或未知格式返回 `SmfError::UnsupportedFormat(raw)`；`ntrks == 0` 返回 `SmfError::ZeroTracks`；`division` 最高位为 `0` 时提取 15-bit `source_ppq`（`0` 返回 `SmfError::InvalidDivision`），最高位为 `1`（SMPTE 时间码）明确拒止返回 `SmfError::UnsupportedSmpteDivision(raw)`。
     - **`MTrk` 与未知块边界校验**：校验 `b"MTrk"` 与 32-bit 大端块长，严禁越界切片；遇到非 `MTrk` 未知块在剩余长度充足时安全跳过；强制执行 `SmfImportOptions` 中的 `max_bytes`、`max_tracks`、`max_events_per_track` 上限检查，超限立即返回 `SmfError::LimitExceeded { kind, limit }`。
   - **Running Status 状态机与事件解析**：
     - 每条轨道独立维护 `running_status: Option<u8>`：仅 `0x80..=0xEF`（Channel Voice）状态字节刷新 Running Status；Meta 事件（`0xFF`）与 SysEx（`0xF0` / `0xF7`）严格清除 `running_status = None`；System Real-Time（`0xF8..=0xFE`）不改变 Running Status；若在 `running_status.is_none()` 时遇到数据字节（`< 0x80`），立即返回 `SmfError::MissingRunningStatus`。
     - **音符事件**：完整解析 `NoteOn (0x9n)` 与 `NoteOff (0x8n)`，按 MIDI 1.0 规范将 `NoteOn` 且 `velocity == 0` 归一化为 `NoteOff`；`PolyPressure (0xAn)`、`ControlChange (0xBn)`、`ProgramChange (0xCn)`、`ChannelPressure (0xDn)`、`PitchBend (0xEn)` 按规范数据字节数跳过并累计到 `SmfImportReport::ignored_event_count`。
     - **Meta 事件**：
       - `0x51` `SetTempo`（长度固定 `3`）：解析 24-bit 大端微秒/四分音符 `us_per_quarter`（`0` 返回 `SmfError::ZeroTempo`），使用 `u128` 有理数公式 $\text{bpm\_milli} = \operatorname{round}_{u128}(60{,}000{,}000{,}000 / \text{us\_per\_quarter})$ 映射至 `BpmMilli`；越出 `[MIN_BPM_MILLI, MAX_BPM_MILLI]` 时钳制并记录 `SmfImportWarning::ClampedTempoBpm`。首个（优先 tick=0）有效速度写入 `Project::timebase`，总速度事件数记录于 `SmfImportReport::tempo_event_count`。导出时逆换算为 $\operatorname{round}_{u128}(60{,}000{,}000{,}000 / \text{bpm\_milli})$。
       - `0x58` `TimeSignature`（长度固定 `4`）：`nn` 为分子（`0` 拒止），`dd` 映射分母 $2^{dd}$ 至 `BeatUnit::{Whole, Half, Quarter, Eighth, Sixteenth}`（`dd ∈ 0..=4`）；不支持分母记录 `SmfImportWarning::UnsupportedTimeSignatureDenominator` 并回退默认拍号。
       - `0x03` `TrackName`：UTF-8 容错解码裁剪空白后作为音轨名称。
       - `0x2F` `EndOfTrack`（长度固定 `0`）：正常结束轨道解析；若缺失则容错结束并记录 `SmfImportWarning::MissingEndOfTrack`；导出时每条 `MTrk` 末尾强制写入 `00 FF 2F 00`。
   - **`PPQ = 960` 精确有理数拍点映射与音符配对不变量**：
     - 与 `ADR-0001` 双时基一致，所有源 SMF 绝对 tick $t_{\text{src}}$ 均采用 `u128` 整数有理数缩放至内部 `PPQ = 960`（严禁浮点累乘）：
       $$t_{\text{dst}} = \operatorname{div\_rounded}_{u128}\!\left(t_{\text{src}} \cdot 960,\; D_{\text{src}},\; \text{rounding\_mode}\right)$$
       溢出 `u64` 时返回 `SmfError::Overflow`。
     - 音符配对按 `(channel, pitch)` 维护 FIFO 队列；轨尾未闭合音符按 `UnclosedNotePolicy::{TrimToTrackEnd, DropNote}` 处理并计入 `SmfImportReport::unclosed_notes_fixed`；若缩放塌缩导致 `end_tick <= start_tick`，钳制 `duration = TickDuration::new(1)` 并记录 `SmfImportWarning::ZeroDurationNoteClamped`。
     - 多轨拆分支持 `SmfTrackSplitMode::{BySmfTrack, ByMidiChannel, SingleTrack}`，导入产出的 `Project` 必须通过 `Project::validate(registry)`。
     - **无损往返不变量**：以 `SmfFormat::Format1`、`PPQ = 960` 导出合法 `Project` 后再导入，所有含音符轨道的名称、全部音符 `(abs_start_tick, duration, pitch, velocity)` 及 `TimeSignature` 100% 精确一致，`BpmMilli` 偏差 `<= 1`（SMF 整数微秒量化极限）。

2. **Wave 0 冻结的 `unbound-daw-core::smf` 共享类型与函数签名**：
   - 类型：`SmfFormat`、`SmfTrackSplitMode`、`UnclosedNotePolicy`、`SmfImportOptions`、`SmfImportWarning`、`SmfImportReport`、`SmfImportOutput`、`SmfExportOptions`、`SmfError`；
   - 顶层 API：
     - `pub fn import_smf_bytes(bytes: &[u8], options: &SmfImportOptions, registry: &dyn NodeRegistry) -> Result<SmfImportOutput, SmfError>`
     - `pub fn export_smf_bytes(project: &Project, options: &SmfExportOptions) -> Result<Vec<u8>, SmfError>`
   - 由 Wave 0 在 `crates/unbound-daw-core/src/lib.rs` 统一重导出，Wave 1A 在 `smf.rs` 内完成全部实现与集成测试。

3. **`unbound-daw-audio` 纯 Rust 硬件 MIDI 输入事件抽象与零分配队列契约（`crates/unbound-daw-audio/src/midi_input.rs`）**：
   - 定义纯 `Copy` POD 事件 `MidiInputEvent`（`NoteOn`、`NoteOff`、`ControlChange`、`PitchBend`、`AllNotesOff`，均附带块内 `sample_offset: u32`），并提供零分配 3 字节短消息解析 `MidiInputEvent::from_short_bytes(bytes: [u8; 3], sample_offset: u32) -> Option<Self>`（自动将 `NoteOn` velocity=0 转为 `NoteOff`）。
   - 定义 `MidiChannelFilter::{All, Channel(u8)}` 与 `MidiInputRoute { filter, target_track: TrackId }`；复用 `unbound-daw-audio` 既有 `rtrb` 依赖提供 `create_midi_input_queue(capacity) -> (MidiInputProducer, MidiInputConsumer)` 及 `drain_into_slice` / `drain_to_engine_commands` 路由方法，热路径严格 **0 堆分配 / 0 锁 / 0 `unsafe`**，并纳入 `assert_no_alloc` 1024-block 硬门禁。
   - `unbound-daw-core` 不引入 `cpal`、`tokio` 或 `rtrb`，保持领域内核纯粹性。

## Considered Options

- **引入第三方 SMF crate（如 `midly`）或硬件 MIDI crate（如 `midir`）**：违背 Epoch 4 零新增外部依赖与 `Cargo.lock`/`workspace-hack` 冻结纪律，且 `midir` 依赖原生 OS/C 绑定（ALSA/CoreMIDI/WinMM）可能引入 FFI 或跨平台 CI 编译负担；SMF Format 0/1 与短消息解析规范简洁稳定，纯 Rust 零依赖实现可控、可审计且 100% `0 unsafe`。
- **使用 `f64` 浮点数按 `source_ppq` 缩放 tick 坐标**：大曲目长时程下易产生浮点舍入漂移与音符边界错位；采用与 `ADR-0001` 一致的 `u128` 精确有理数运算彻底消除累积误差，并在 `source_ppq == 960` 时保证严格恒等无损往返。
- **在 `unbound-daw-core` 中直接放置 `rtrb` 硬件 MIDI 实时队列**：会污染 `core` 依赖树并打破 `core` 仅承载纯领域模型与序列化的分层边界；将 `MidiInputEvent` 与 `rtrb` 队列归属 `unbound-daw-audio/src/midi_input.rs` 既保持零新增依赖，又与 `EngineCommand` / `AudioEngineController` 天然衔接。

## Consequences

- Wave 0 冻结 `unbound_daw_core::smf` 契约后，Wave 1A 可在 `crates/unbound-daw-core/src/smf.rs` 与 `crates/unbound-daw-audio/src/midi_input.rs` 独占围栏内并行落地，与 Wave 1B / Wave 1C 零冲突。
- Wave 2 桌面壳层可直接通过 `import_smf_bytes` / `export_smf_bytes` 接入标准 `.mid` 导入导出闭环，并预留零分配硬件 MIDI 输入队列供实时演奏与录制扩展。
- 全仓维持零新增外部依赖、零 `unsafe`、零 `.rs` 解释性注释，单一集成测试入口覆盖 SMF 往返、畸形拒止及 1024-block 零分配门禁。
