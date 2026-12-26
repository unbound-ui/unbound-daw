# unbound-daw 术语表

记录 `unbound-daw` 核心领域模型、双时基、白盒音源图、事务总线与持久化的权威术语。所有代码命名、ADR、Spec 与工单统一沿用本表定义。

## 双时基（Dual Timebase）

**Dual Timebase（双时基）**：
将音乐时间坐标（`Tick`）与物理采样时间坐标（`SampleFrame`）正交分离的时间模型，两者通过精确整数有理数换算关联。
_避免使用_：统一浮点时间轴、秒数主坐标

**PPQ（每四分音符刻度数）**：
音乐时基的离散化分辨率常量，Epoch 1 固定为 `960`。
_避免使用_：TPQN、可变分辨率

**Tick / TickDelta / TickDuration（音乐刻度 / 刻度偏移 / 音乐时长）**：
`Tick(u64)` 表示从工程起点起的非负绝对音乐位置；`TickDelta(i64)` 表示有符号相对偏移；`TickDuration(NonZeroU64)` 表示严格大于零的音乐时长。
_避免使用_：BeatFloat、ZeroDuration

**SampleFrame / SampleRate（采样帧 / 采样率）**：
`SampleFrame(u64)` 表示物理音频流中的非负采样帧索引；`SampleRate(NonZeroU32)` 表示每秒采样帧数且构造期拒绝 `0`。
_避免使用_：SampleIndex、裸 `u32` 采样率

**BpmMilli（千分之一 BPM）**：
以 `NonZeroU32` 定点整数表示的工程速度（单位千分之一拍/分钟，合法范围 `20_000..=400_000`），避免浮点速度漂移。
_避免使用_：浮点 BPM、隐式默认速度

**TimeSignature / BeatUnit（拍号 / 拍号分母）**：
描述小节节拍结构的显示契约；分子为非零整数，分母采用封闭枚举 `BeatUnit`（仅 `1 / 2 / 4 / 8 / 16`）。
_避免使用_：任意整数分母

## 工程模型与白盒音源（Project Model & White-Box Patch）

**Project / ProjectRevision（工程 / 工程修订号）**：
不可变快照形式的顶层工程根对象；每次事务提交、Undo 或 Redo 均单调递增 `ProjectRevision(u64)`，供音频引擎与 UI 在 O(1) 判定状态变化。
_避免使用_：可变全局文档、版本号混用 SchemaVersion

**IdAllocator（确定性 ID 分配器）**：
随工程序列化的单调 `u64` 分配器，用于生成 `TrackId`、`ClipId`、`NoteId`、`PatchNodeId`、`PatchEdgeId` 与 `TransactionId` 等强类型 Newtype ID。
_避免使用_：随机 UUID、裸 `u64` / `String` ID

**Track（轨道）**：
承载非空名称、静音/独奏状态、增益（`gain_db`）、声像（`pan`）、一条白盒 `PatchGraph` 以及互不重叠 `MidiClip` 集合的编曲单元。
_避免使用_：Channel（与声道混淆）

**MidiClip（MIDI 片段）**：
轨道上以半开区间 `[start, start + duration)` 定位的 MIDI 音符容器；同轨片段禁止区间重叠。
_避免使用_：Region、重叠片段

**MidiNote（MIDI 音符）**：
归属某个 `MidiClip` 的离散演奏事件，包含相对起点 `start_offset`、正时长 `duration`（不超出所属 Clip 终点）、`MidiPitch(0..=127)` 与 `MidiVelocity(1..=127)`；同 Clip 内允许复音重叠。
_避免使用_：velocity=0 音符、越界裁剪音符

**PatchGraph / NodeRegistry（白盒连线图 / 节点注册表）**：
`PatchGraph` 是表达乐器与效果器参数拓扑的纯数据有向无环图，显式指定 `output_node`；`NodeRegistry` 由下游 DSP 层提供，用于在事务提交期校验节点类型、端口匹配（`Audio | Control | Midi`）与必填参数范围。
_避免使用_：黑盒音色权重、隐式默认参数

## 事务总线与持久化（Transaction Bus & Persistence）

**Transaction / Actor（事务 / 操作者）**：
人类 UI（`Actor::Human`）与 AI Agent（`Actor::Agent`）修改工程的唯一原子边界，包含非空强类型 `Command` 序列与摘要标签；任一命令或校验失败时整笔事务零副作用回滚。
_避免使用_：旁路直接修改、空事务静默成功

**ProjectDiff（结构化工程差异）**：
事务成功提交后产出的强类型、确定性有序实体级变更清单，用于 Agent 审查、测试断言与下游增量同步。
_避免使用_：非结构化文本 Diff

**PreviewSession（A/B 试听会话）**：
基于特定 `base_revision` 创建的隔离候选快照视图，支持在不污染主 Undo 栈与 `IdAllocator` 的前提下切换 A/B 试听；确认提交时以乐观锁校验修订号是否过期。
_避免使用_：临时写入主历史栈再回退

**ProjectEnvelope / LoadOutcome（工程信封 / 加载结果）**：
Schema v1 JSON 持久化的顶层容器，强制携带 `schema_version = 1`；加载时无损保留未知字段并通过 `LoadOutcome` 中的有序 `LoadWarning::UnknownField` 显式上报。
_避免使用_：静默丢弃未知字段、隐式 Schema 降级
