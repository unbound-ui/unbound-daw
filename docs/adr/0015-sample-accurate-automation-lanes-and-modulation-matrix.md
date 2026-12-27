# 0015：样本精确无锁扁平自动化段表、LFO/包络调制矩阵与高频增量参数通道

**Status**: accepted

我们决定在 `unbound-daw-core`、`unbound-daw-dsp` 与 `unbound-daw-audio` 现有 `CompiledRenderPlan`、`BLOCK_FRAMES = 128` 确定性渲染底座与三通道无锁音频桥接（ADR-0003 / ADR-0004 / ADR-0011 / ADR-0012）之上，建立样本精确的无锁扁平自动化段表（Automation Lanes）、LFO/包络调制矩阵与高频增量参数更新通道：

1. **Schema v1 兼容的核心增量契约（由 Wave 0 落地至 `crates/unbound-daw-core`）**：
   - **`id.rs` 新增实体标识**：新增 `AutomationLaneId`、`AutomationPointId`、`ModulatorId`、`ModulationRouteId`（沿用 `define_id!` 透明 `u64` 新类型）及 `IdAllocator::{allocate_automation_lane, allocate_automation_point, allocate_modulator, allocate_modulation_route}`。
   - **新增 `crates/unbound-daw-core/src/automation.rs`**：
     - **统一可自动化/可调制目标（`AutomationTarget`）**：覆盖轨道/总线混音参数与任意白盒节点连续浮点参数：
       - `TrackGainDb { track_id: TrackId }`、`TrackPan { track_id: TrackId }`、`TrackSendGainDb { track_id: TrackId, send_id: SendId }`、`TrackNodeParam { track_id: TrackId, node_id: PatchNodeId, param_key: ParamKey }`；
       - `BusGainDb { bus_id: BusId }`、`BusPan { bus_id: BusId }`、`BusNodeParam { bus_id: BusId, node_id: PatchNodeId, param_key: ParamKey }`；
       - `MasterNodeParam { node_id: PatchNodeId, param_key: ParamKey }`。
     - **自动化曲线与段点模型**：
       - `AutomationCurve::{Step, Linear, Exponential { tension: FiniteF64 }}`（`tension ∈ [-1.0, 1.0]`，`0.0` 退化为线性；正/负值分别对应凹/凸指数插值，严禁负值开方或除零）；
       - `AutomationPoint { id: AutomationPointId, tick: Tick, value: FiniteF64, curve: AutomationCurve, extra_fields }`；
       - `AutomationLane { id: AutomationLaneId, target: AutomationTarget, enabled: bool, points: BTreeMap<AutomationPointId, AutomationPoint>, extra_fields }`。
     - **调制源与调制路由模型**：
       - `LfoWaveform::{Sine, Triangle, SawUp, SawDown, Square, SampleAndHold}`；
       - `ModSourceSpec`：
         - `Lfo { waveform: LfoWaveform, rate_hz: FiniteF64, phase_offset: FiniteF64, sync_bpm: bool, sync_beats: Option<FiniteF64>, bipolar: bool }`（`rate_hz ∈ [0.01, 40.0]`、`phase_offset ∈ [0.0, 1.0]`）；
         - `EnvelopeFollower { source_track_id: TrackId, attack_ms: FiniteF64, release_ms: FiniteF64, gain: FiniteF64 }`（跟踪指定音轨后级输出包络，输出归一化 `[0.0, 1.0]`）；
         - `AdsrMod { track_id: TrackId, attack_ms: FiniteF64, decay_ms: FiniteF64, sustain: FiniteF64, release_ms: FiniteF64 }`（由指定音轨 MIDI `NoteOn`/`NoteOff` 触发的独立调制包络，输出 `[0.0, 1.0]`）。
       - `Modulator { id: ModulatorId, name: NonEmptyString, source: ModSourceSpec, enabled: bool, extra_fields }`；
       - `ModulationRoute { id: ModulationRouteId, source_id: ModulatorId, target: AutomationTarget, depth: FiniteF64, enabled: bool, extra_fields }`（`depth ∈ [-1.0, 1.0]`，按目标参数合法跨度 `max - min` 比例偏移并硬钳制在 `[min, max]`）。
   - **`Project` 与 `TransactionBus` 增量扩展（严格向后兼容 Schema v1）**：
     - `Project` 新增三个 `#[serde(default)]` 字段：`automation_lanes: BTreeMap<AutomationLaneId, AutomationLane>`、`modulators: BTreeMap<ModulatorId, Modulator>`、`modulation_routes: BTreeMap<ModulationRouteId, ModulationRoute>`，确保 Schema v1 旧工程零迁移无损加载。
     - `Project::validate` 增量校验：检查所有 `AutomationTarget` 引用的轨道/总线/发送/节点/参数存在且为 `ParamSpec::Float`（或 `GainDb`/`Pan`），检查控制点 `value` 落入目标 `[min, max]` 合法范围，禁止对同一 `AutomationTarget` 启用两条冲突的 `AutomationLane`，检查 `ModulationRoute.source_id` 存在且 `depth ∈ [-1.0, 1.0]`，禁止 `EnvelopeFollower` 形成跨轨调制反馈环（若 `source_track_id` 与目标位于同一音轨则使用前一样本已计算包络状态保证因果无环），并将新增 ID 纳入 `IdAllocator` 一致性校验。
     - `Command` 新增原子事务命令：`UpsertAutomationLane`、`RemoveAutomationLane`、`UpsertAutomationPoint`、`RemoveAutomationPoint`、`UpsertModulator`、`RemoveModulator`、`UpsertModulationRoute`、`RemoveModulationRoute`，同步纳入 `ProjectDiff` 与 `DetailedProjectDiff`。

2. **编译期无锁扁平段表与样本精确求值模型（`unbound-daw-dsp`）**：
   - **非实时线程扁平编译**：
     - `CompiledRenderPlan::compile` 将每条 `AutomationLane` 编译为连续扁平的 `CompiledAutomationLane`：所有控制点经 `Timebase::tick_to_frame(point.tick, sample_rate, RoundingMode::Floor)` 映射为绝对样本帧并按 `(frame, point_id)` 升序去重/构段，产出定长连续数组 `segments: Vec<CompiledAutomationSegment>`（每段包含 `start_frame: u64`、`end_frame: u64`、`start_value: f64`、`end_value: f64`、`curve: AutomationCurve`）、目标扁平索引 `target: CompiledParamTarget`（仅含 `usize` 数组下标与 `u64` 参数 FNV-1a 哈希，彻底消除运行时 `BTreeMap`/字符串查找）、目标合法范围 `(min_val, max_val)` 及单调推进游标 `cursor_idx: usize`。
     - 首段之前保持首点 `start_value`，末段之后保持末点 `end_value`；同一 `frame` 出现两点时形成零长度瞬时跳变段（仅在越过该帧后采用后点值），与离线渲染完全一致。
   - **实时热路径 $O(1)$ 均摊样本精确求值**：
     - 顺序播放时 `CompiledAutomationLane::evaluate_at(abs_frame)` 沿 `cursor_idx` 向前推进（均摊 $O(1)$）；当 `SeekFrame` 或 `LoopRegion` 回绕导致 `abs_frame < segments[cursor_idx].start_frame` 时，执行一次 `partition_point`（$O(\log N)$）重定位游标，**零堆分配、零哈希、零锁**。
     - `Exponential { tension }` 采用闭合解析归一化曲线 $y(t) = v_0 + (v_1 - v_0) \cdot \frac{e^{k t} - 1}{e^{k} - 1}$（其中 $k = 6.0 \cdot \text{tension}$，当 $|k| < 10^{-6}$ 时退化为线性 $t$），确保两端点严格精确通过 $(0, v_0)$ 与 $(1, v_1)$ 且在 $t \in [0, 1]$ 上单调无溢出。
   - **LFO / 包络调制矩阵确定性求值与双路径 `0.0` 一致性**：
     - `CompiledModulator` 在编译期按 `RenderSeed` 与 `modulator_id` 派生确定性 `DeterministicRng`（供 `SampleAndHold` 使用），所有调制器与调制路由存入扁平数组 `modulators: Vec<CompiledModulator>` 与 `mod_routes: Vec<CompiledModulationRoute>`，并预分配块级调制值缓冲 `mod_values: Vec<[f64; BLOCK_FRAMES]>`。
     - `Lfo` 的瞬时相位按绝对样本帧确定性求值：若未覆盖实时速率微调，采用 `phase = ((abs_frame as f64) * effective_rate_hz / sr + phase_offset).rem_euclid(1.0)`；`SampleAndHold` 以周期索引 `cycle = floor((abs_frame as f64) * effective_rate_hz / sr + phase_offset)` 经确定性哈希函数直接映射至 `[-1.0, 1.0]`，使 `SeekFrame` 与 `LoopRegion` 回绕在任意起始帧均与 `OfflineRenderer` **逐样本 `max_abs_diff == 0.0` 一致**。
     - 同一目标同时存在自动化基值与多条调制路由时，严格按公式：
       $$\text{effective}(t) = \text{clamp}\!\left(\text{base\_or\_auto}(t) + \sum_{r} \text{depth}_r \cdot (\text{max} - \text{min}) \cdot m_r(t),\; \text{min},\; \text{max}\right)$$
       求值后直接写入目标参数平滑器（自动化/调制驱动的目标采用即时跟踪或短时间常数防冲突）或样本级缓冲，并在 `RenderKernel::process_block` 内按子段切分（与 MIDI 事件、循环边界统一对齐）实现真正样本精确调制。

3. **高频自动化/参数微调无锁增量更新通道（避免全量重建 `CompiledRenderPlan`）**：
   - **纯 `Copy` POD 标量增量通道（复用既有 `cmd_tx` / `cmd_rx`）**：
     - 在 `unbound-daw-audio::EngineCommand` 增量扩展以下纯 `Copy` 变体（零堆分配、实时线程直接原地修改活跃 `CompiledRenderPlan` 对应平滑器或字段）：
       - `SetTrackSendGain { track_id: TrackId, send_id: SendId, gain_db: f64, enabled: bool }`；
       - `SetModulatorRate { modulator_id: ModulatorId, rate_hz: f64, enabled: bool }`；
       - `SetModulationRouteDepth { route_id: ModulationRouteId, depth: f64, enabled: bool }`；
       - `SetAutomationLaneEnabled { lane_id: AutomationLaneId, enabled: bool }`。
   - **独立轻量双向 `rtrb` 自动化段表增量替换通道（`lane_patch_tx` / `retired_lane_tx`）**：
     - 当用户在播放中高频拖拽单条自动化曲线的控制点时，非实时线程仅针对该单条 `AutomationLane` 编译轻量 `Box<CompiledAutomationLanePatch>`（仅含该条 `lane_id` 与新 `Vec<CompiledAutomationSegment>`，通常仅数百字节至数 KB），通过 `AudioEngineController::push_automation_patch` 经独立无锁 `rtrb` 队列发往音频线程。
     - 音频线程在每块入口排空 `lane_patch_rx`：若 `active_plan` 存在匹配 `lane_id` 且 `retired_lane_tx` 未满，则原地 `std::mem::swap` 替换 `segments` 向量并将旧 `Box<CompiledAutomationLanePatch>` 推入 `retired_lane_tx` 交由非实时线程回收 `Drop`；若新 `lane_id` 尚不存在（新增通道），则回退至标准 `CompiledRenderPlan` 计划热切换。
     - 此机制使 60fps 拖拽自动化控制点完全绕开全量 `CompiledRenderPlan::compile`（避免重复分配数 MB 延迟/混响缓冲与触发 64 帧整图交叉淡出），同时保持音频线程 **0 堆分配 / 0 堆释放**。

4. **1024-block 实时零分配与双路径确定性门禁**：
   - `unbound-daw-audio` 集成测试以 `assert_no_alloc` 连续驱动 `>= 1024` 个 `BLOCK_FRAMES = 128` 块（覆盖多条启用自动化曲线、LFO + 包络调制矩阵、增量段表热替换、高频 `EngineCommand` 注入、循环回绕与 Seek），强断言 **0 堆分配 / 0 堆释放**。
   - 同一含自动化曲线与 LFO/包络调制矩阵的多轨工程，经 `OfflineRenderer` 与 `NullClockBackend(ManualStep)` 渲染比对，同目标同档位强断言 `max_abs_diff == 0.0`。

## Considered Options

- **每次拖动自动化控制点都全量重建 `CompiledRenderPlan` 并走 64 帧交叉淡出**：虽然无需新增增量通道，但单次全量编译需重新预分配全部拨弦/吹管/延迟/混响缓冲（数 MB）并触发 64 帧双计划并行渲染，高频拖动时 CPU 与内存抖动显著且推高 `swap_deferred_count`；独立轻量 `CompiledAutomationLanePatch` 双向回收通道以极小复杂度彻底根治此瓶颈。
- **在实时音频线程直接读取 `Arc<BTreeMap<AutomationPointId, AutomationPoint>>` 或按 Tick 实时换算帧号**：违反数据局部性与确定性原则，且在 `BTreeMap` 中查找会产生指针跳转与有理数反复换算开销；编译期一次性转换为连续 `Vec<CompiledAutomationSegment>` + 扁平下标与单调游标，缓存友好且求值耗时稳定在纳秒级。
- **仅在块边界（每 128 帧）求值一次自动化与 LFO**：在 48 kHz 下控制率仅 375 Hz，快速滤波器扫频、高速 LFO（10–40 Hz）或瞬时阶跃自动化会产生明显拉链阶梯与音符触发相位错位；采用段边界子块切分 + 样本级求值彻底消除控制率伪影。
- **在调制矩阵中允许音频速率任意双向反馈环（Modulator A → Node → EnvelopeFollower → Modulator A）**：引入隐式数值不稳定与非因果求值歧义；强制单向因果求值序并在 `EnvelopeFollower` 形成自环时采用前一样本状态，兼顾表现力与数值绝对稳定。

## Consequences

- Wave 0 在 `crates/unbound-daw-core` 冻结 `automation.rs`、新增 ID 与 `Command` 变体后，主线 1（MCP 自动化/调制工具）、主线 2（DSP/Audio 实时求值与增量通道）与主线 3（时间轴自动化曲线编辑 UI）可在 Wave 1 零冲突并行推进。
- `unbound-daw-dsp` 维持零 UI / GPU / WebView / `cpal` / `tokio` 依赖；`unbound-daw-audio` 仅复用既有 `rtrb` 与 `triple_buffer`，不引入任何新第三方依赖，全仓维持零 `unsafe`。
- 自动化曲线与调制矩阵天然具备与 `OfflineRenderer` 逐样本 `0.0` 一致的确定性，使主线 1 Audio-to-Patch 与自动化无头测试能够精确复现实时听感。
