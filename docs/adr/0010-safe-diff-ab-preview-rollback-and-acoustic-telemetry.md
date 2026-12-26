# 0010：安全结构化 Diff、无破坏 A/B 试听回滚闭环与无头声学遥测自验证

**Status**: accepted

我们决定在 `unbound-daw-core` 既有不可变快照、`ProjectDiff` 与 `PreviewSession` 基础上，建立面向 Agent 与人类协同的完整安全修改闭环（结构化字段级 Diff → 无破坏 A/B 试听会话 → 原子化一键回滚），并直接对接 `unbound-daw-dsp::OfflineRenderer` 与主线 `#6` 扩展的可序列化 `AcousticReport`，提供带可配置门禁阈值的无头声学自验证能力。具体确立五项架构决策：

1. **向后兼容的结构化字段级 Diff（`DetailedProjectDiff`）**：
   - 保留 `unbound-daw-core` 现有实体级 `ProjectDiff` 与 `EntityChange` 不变以确保零破坏兼容；在 Wave 0 增量新增 `FieldChange { entity_kind, entity_id, path, before, after }`、`DiffSummary`（按轨道、Clip、Note、Patch 参数统计增删改计数）及 `DetailedProjectDiff { before_revision, after_revision, summary, entity_changes, field_changes }`，由 `compute_detailed_project_diff(&Project, &Project)` 基于两份不可变快照确定性计算（全字段按 `BTreeMap` 字典序输出）。
   - Agent 在提交或试听后可立即读取结构化字段级差异，桌面端在 Wave 2 亦可直接消费同一结构渲染面向人类的「变更对比」面板。
2. **无破坏 A/B 试听会话（`PreviewSession`）生命周期与单会话护栏**：
   - 在 Wave 0 为 `unbound-daw-core::PreviewSession` 增量补充 `PreviewSessionId`、只读元数据访问器（`id()`、`actor()`、`label()`、`last_transaction_id()`、`step_count()`）与 `detailed_diff()`。
   - `McpSessionHost` 同一时刻**最多允许存在 1 个活动 `PreviewSession`**（重复调用 `daw_preview_begin` 未先提交或放弃时显式返回 `-32004` 会话冲突错误，拒绝静默覆盖未决草稿）。
   - 试听会话支持多步累计修改（`daw_preview_begin` → `daw_preview_apply` × N）、无破坏 A/B 槽位切换（`daw_preview_switch_slot("baseline_a" | "candidate_b")`）、随时查看累计差异（`daw_preview_diff`）、原子提交（`daw_preview_commit`）或零污染放弃（`daw_preview_discard`）。
   - **乐观锁防覆盖**：`commit_preview` 严格校验 `current.revision == session.base_revision()`；若试听期间人类用户在 UI 推进了主线修订号，强制返回 `BaseRevisionConflict`（`-32001`），严禁静默覆盖人类编辑。
3. **原子化一键回滚机制与字节级还原保障**：
   - 在 Wave 0 为 `unbound-daw-core::TransactionBus` 增量新增只读历史查询 `history_entries() -> Vec<HistoryEntrySummary>`（返回 `revision`、`transaction_id`、`actor`、`label`）与原子定向回滚 `rollback_to_revision(target_revision: ProjectRevision, actor: Actor, label: NonEmptyString) -> Result<CommitOutcome, BusError>`。
   - `rollback_to_revision` 从 Undo 栈检索目标修订号对应的不可变快照，生成新快照（仅递增 `ProjectRevision` 以维持单调历史语义，其余业务字段与目标快照**逐字段字节级一致**），并将回滚前状态压入 Undo 栈以便用户可反悔重做；目标修订号不在历史栈内时显式返回 `RevisionNotFound`。
   - 对未提交的 A/B 试听，`daw_preview_discard` 直接丢弃候选快照，连 `ProjectRevision` 与 Undo/Redo 栈都保持零变化，实现零痕迹撤回。
4. **无头声学遥测自验证闭环与分层可配置门禁（`AcousticGatePolicy`）**：
   - **渲染契约**：`daw_render_telemetry` 与 `daw_compare_preview_acoustics` 直接调用 `unbound-daw-dsp::OfflineRenderer::render_buffer`，强制使用显式 `SampleRate`、显式 `RenderSeed` 与半开音乐刻度区间 `[start_tick, end_tick)`（经 `Timebase` 无漂移换算为 `SampleFrame` 区间），并强制校验最大渲染时长上限（默认 `<= 60s`，防异常超长区间耗尽内存）。
   - **跨主线 `#6` 声学契约**：消费 `unbound-daw-dsp` 暴露且派生 `Serialize`/`Deserialize` 的扩展 `AcousticReport`，核心字段包含：集成响度 `integrated_lufs`（兼容既有 `approx_lufs`）、4x 过采样真峰值 `true_peak_dbtp`（兼容 `peak_dbfs`）、均方根 `rms_dbfs`、左右声道直流偏移 `dc_offset_l/r`、硬削波样本计数 `clip_sample_count`、非有限值计数 `nan_inf_count`、多频段能量分布 `band_energies`（低/中/高频及主线 `#6` 扩展子频段）与最大步进跳变 `max_step_delta`。
   - **分层可配置门禁策略（防止误杀有意饱和/失真音色）**：
     - **致命健康红线（默认阻断 `fail`）**：`nan_inf_count == 0`、`frame_count > 0`、非静音下限（`rms_dbfs >= min_rms_dbfs`，默认 `-60.0 dBFS`）、直流偏移上限（`|dc_offset| <= max_dc_offset`，默认 `0.02`）；
     - **听感预设档位（`AcousticGateProfile`）**：
       - `clean_mix`（默认混音基线）：`true_peak_dbtp <= -1.0 dBTP`、`clip_sample_count == 0`、`integrated_lufs ∈ [-24.0, -6.0]`；
       - `saturated_sound_design`（有意饱和/过载/重低音音色）：允许受控削波比例（`clip_ratio <= 0.005` 即 `<= 0.5%` 总样本）与 `true_peak_dbtp <= -0.1 dBTP`、`integrated_lufs ∈ [-24.0, -3.0]`，超出干净混音线但未越过饱和上限时产出结构化 `warning` 而非误杀 `fail`；
       - `custom`：允许调用方按场景显式覆写全部数值阈值，并可选附加频段能量区间或 A/B Delta 断言（例如验证滤波截止频率下调后 `high_dbfs` 相对基线显著衰减）。
   - **A/B 对比声学评估**：`daw_compare_preview_acoustics` 使用完全相同的 `RenderSeed`、采样率与时间区间先后渲染 `BaselineA` 与 `CandidateB`，返回双份 `AcousticReport`、各自门禁裁决及结构化差值 `AcousticDelta`（`delta_integrated_lufs`、`delta_true_peak_dbtp`、`delta_rms_dbfs`、`delta_band_energies`），形成 Agent“改参 → 无头渲染 → 量化验证 → 决定提交或回滚”的闭环。
5. **桌面控制面接入与用户态文案隔离（Wave 2 Consolidator 边界）**：
   - Wave 2 由专职 `Consolidator` 在 `crates/unbound-daw/src/{control.rs,bridge.rs,app.rs}` 接入外部控制面（保持 `--ctl --ctl-http --ctl-no-auth` 约定），同步向音频引擎热切换当前试听槽位快照（`BaselineA` / `CandidateB`），使桌面端与外部 Agent 共享同一份实时试听与回滚状态。
   - 桌面 UI 面向用户展示的所有提示与操作标签严格遵守 `.pengj-templates/gate.toml [ui_copy]`，统一使用自然中文（「智能协同」「变更对比」「A/B 试听」「应用变更」「一键回滚」），严禁泄露 `MCP`、`PatchGraph`、`EngineSnapshot` 等内部术语，并通过 Windows VDD + Linux Lavapipe 双平台无豁免（零 `[skip-visual]`）实拍验收。

## Considered Options

- **仅在 `unbound-daw-mcp` 内部私有实现 Diff 与多版本回滚**：可避免改动 `unbound-daw-core`，但会导致桌面 UI 无法复用相同的字段级 Diff 与定向修订号回滚能力，造成人类与 Agent 能力不对称。
- **对所有音频强制一刀切 `clip_sample_count == 0` 且不可配置阈值**：虽可拦住爆音，但会高频误杀有意设计的软饱和/过载 Bass 与打击乐瞬态，迫使 Agent 在调音色时被迫调低动态或放弃饱和效果。
- **允许同时打开多个并发 `PreviewSession` 并尝试自动三方合并**：实现复杂度高且在 MIDI 音符与 Patch 拓扑冲突时极易引入隐式启发式合并，违背“显式优于隐式”与防呆设计原则。
- **通过实时音频回调录制 A/B 对比并计算遥测**：耗时与实时播放时长成正比且受硬件回调抖动影响；复用 `OfflineRenderer` 可在百毫秒级完成确定性无头渲染与逐比特可复现分析。

## Consequences

- `unbound-daw-core` 在 Wave 0 仅需极小范围的纯增量、向后兼容类型扩展（`DetailedProjectDiff`、`PreviewSessionId`/元数据、`HistoryEntrySummary`/`rollback_to_revision`），不破坏任何 Epoch 1 现有接口与测试。
- 主线 `#6`（`E2-whitebox-synth-mixer-fx`）与主线 `#5`（`E2-agent-mcp-telemetry`）通过可序列化的 `AcousticReport` 与 `DspNodeRegistry` 元数据契约清晰解耦，Wave 1 可在目录零交集下完全并行推进。
- 面向高阶单音干声自动拟合的 Audio-to-Patch 优化器与跨工程分段 `TempoMap` 仍保持在范围之外，留待 Epoch 3 在本遥测自验证底座之上自然演进。
