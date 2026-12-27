# 0039：MCP Optimizer 高水位模块化拆解与变速/多拍号事务写入工具契约

**Status**: accepted

我们决定在 Epoch 7 Track B（Milestone `#20`，Spec Issue `#147`）中完成两项核心工程冻结：一是前置拆解高水位文件 `crates/unbound-daw-mcp/src/optimizer/mod.rs`（基线 `main` @ `16a52ba9` 实测 `593` LOC，距离 `< 600` LOC 硬红线仅余 `7` 行），将其按职责域拆分为 `< 450` LOC 的清晰子模块（`A7-1` MCP 部分）；二是基于 Wave 0 冻结的 `TempoWriteOp` / `TimeSignatureWriteOp` / `AudioStretchMode::TransientPhaseVocoder` 共享契约，落地 MCP 变速轨、多拍号与音频片段伸缩模式写入/查询工具族（`A7-3` MCP 部分 / `A6-5 Phase 2`），全部走 `TransactionBus` 乐观并发与一键 Undo/Redo 安全边界。具体确立五项架构决策：

1. **`crates/unbound-daw-mcp/src/optimizer/mod.rs`（593 LOC）高水位前置拆解方案（`A7-1`）**：
   - **现状根因**：基线 `optimizer/mod.rs` 单文件混杂了公开常量与配置/结果数据类型、参数校验（`validate_config`）、预算判定（`has_budget`）、离线快照评估与迹线记录（`evaluate_snapshot` / `evaluate_and_record` / `finalize_outcome`）、单维步长探针生成（`generate_dimension_probes`）以及主优化循环（`run_audio_to_patch_optimization`）。在任何微小扩展下都极易突破 `600` LOC 门禁。
   - **目标目录结构（全目录所有 `.rs` 文件严格 `< 450` LOC，公开 API 与 JSON-RPC Schema 100% 向后兼容）**：
     - `crates/unbound-daw-mcp/src/optimizer/mod.rs`（目标 `<= 220` LOC）：声明子模块 `config`、`evaluator`、`features`、`probes`、`search`、`session`；100% 重导出既有公开符号（`DEFAULT_MAX_ITERATIONS`、`HARD_MAX_ITERATIONS`、`DEFAULT_TARGET_DISTANCE_THRESHOLD`、`DEFAULT_PATIENCE`、`DEFAULT_MAX_TOTAL_RENDER_SECS`、`DEFAULT_SINGLE_RENDER_MAX_SECS`、`OptimizationStopReason`、`OptimizationApplyMode`、`OptimizationStatus`、`OptimizedParamChange`、`OptimizationTraceEntry`、`OptimizationConfig`、`OptimizationOutcome`、`AudioToPatchInputSource`、`AudioToPatchSession`、`AudioToPatchSessionConfig`、`DEFAULT_STEP_BATCH_SIZE`、`MAX_SESSION_CANDIDATES`、`MAX_STEP_BATCH_SIZE`、`compute_candidate_confidence`）与 `pub(crate)` 符号，仅保留 `run_audio_to_patch_optimization` 主编排循环。
     - `crates/unbound-daw-mcp/src/optimizer/config.rs`（目标 `<= 180` LOC）：承载公开常量、`pub(crate)` 步长阈值常量（`MIN_IMPROVEMENT`、`INITIAL_STEP_SIZE`、`MIN_STEP_SIZE`）、全部公开配置/状态/结果结构体与枚举，以及 `pub(crate) fn validate_config`。
     - `crates/unbound-daw-mcp/src/optimizer/evaluator.rs`（目标 `<= 190` LOC）：承载内部 `pub(crate) struct EvalResult`、`pub(crate) struct SearchState`、`pub(crate) fn has_budget`、`pub(crate) fn evaluate_snapshot`、`pub(crate) fn evaluate_and_record` 与 `pub(crate) fn finalize_outcome`。
     - `crates/unbound-daw-mcp/src/optimizer/probes.rs`（目标 `<= 120` LOC）：承载 `pub(crate) fn generate_dimension_probes` 以及暖启动分层采样（`sample_warm_start_candidate`）和局部随机扰动采样（`sample_local_perturbation`）纯函数。
     - 既有 `features.rs`、`search.rs`、`session/{mod,preview,runner,snapshot,state}.rs` 保持职责不变，目录内零文件超过 `450` LOC。
   - **行为等价不变量**：拆解为纯结构重构，相同 `(base_project, OptimizationConfig, optimizer_seed, render_seed)` 必须产出逐字段、逐迭代迹线完全一致的 `OptimizationOutcome`；`crates/unbound-daw-mcp/src/lib.rs` 对外重导出签名零破坏。

2. **Wave 0 共享变速/拍号写契约与 `Command` 扩展（由 Wave 0 在 `core` 冻结，Track A / B / C 共同只读消费）**：
   - **Core 数据类型（`crates/unbound-daw-core/src/tempo_map.rs` 扩展，由 `core/src/lib.rs` 重导出）**：
     ```rust
     #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
     #[serde(rename_all = "snake_case")]
     pub enum AudioStretchMode {
         #[default]
         Off,
         Wsola,
         TransientPhaseVocoder,
     }

     #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
     #[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
     pub enum TempoWriteOp {
         ReplaceAll {
             points: Vec<TempoPoint>,
         },
         UpsertPoint {
             point: TempoPoint,
         },
         RemovePoint {
             tick: Tick,
         },
         SmoothRange {
             start_tick: Tick,
             end_tick: Tick,
             target_bpm_milli: BpmMilli,
         },
     }

     #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
     #[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
     pub enum TimeSignatureWriteOp {
         ReplaceAll {
             points: Vec<TimeSignaturePoint>,
         },
         UpsertPoint {
             point: TimeSignaturePoint,
         },
         RemovePoint {
             tick: Tick,
         },
     }

     #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
     pub struct TempoMapWriteSummary {
         pub tempo_point_count_before: usize,
         pub tempo_point_count_after: usize,
         pub time_signature_point_count_before: usize,
         pub time_signature_point_count_after: usize,
         pub affected_bar_start: Option<u64>,
         pub affected_bar_end: Option<u64>,
     }
     ```
     - 全部字段显式声明且开启 `deny_unknown_fields`，拒绝隐式默认或未知字段静默忽略。
   - **TransactionBus 命令扩展（`crates/unbound-daw-core/src/bus/command.rs`）**：
     - `Command::ApplyTempoWriteOps { ops: Vec<TempoWriteOp> }`
     - `Command::ApplyTimeSignatureWriteOps { ops: Vec<TimeSignatureWriteOp> }`
     - `Command::SetAudioClipStretchMode { track_id: TrackId, clip_id: AudioClipId, stretch_mode: AudioStretchMode, stretch_ratio_milli: Option<StretchRatioMilli> }`
   - **核心校验不变量（与 Track A Spec `#146` 严格对齐）**：
     - `TempoPoint.bpm_milli` 严格遵守 `BpmMilli` 合法边界（与 Track A `tempo_ops.rs` 统一，拒绝零值、负值、非有限数或超界 BPM）；
     - 禁止删除 `tick == 0` 初始速度点或初始拍号点；
     - 速度点与拍号点严格按 `tick` 升序无重复；
     - 任意新增或替换的拍号变化点（`tick > 0`）必须严格对齐前一段拍号的小节边界：`(tick - prev_tick) % prev_ticks_per_bar == 0`，且分母必须为合法 `BeatUnit`（`1`/`2`/`4`/`8`/`16`）；
     - `stretch_ratio_milli` 若显式提供则严格限定于 `500..=2_000`（`0.5x..=2.0x`）；省略时保留片段既有 `stretch_ratio_milli`。

3. **MCP 变速、多拍号与伸缩模式工具族契约（`crates/unbound-daw-mcp/src/tools/tempo.rs`，`< 450` LOC）**：
   - 遵循 `crates/unbound-daw-mcp/src/tools/mod.rs` 全量 `daw_*` 命名规范，与 Spec `#147` 逻辑名建立 1:1 映射：

     | 规范 MCP 工具名 | Spec `#147` 逻辑名 | 读/写 | 底层事务命令 |
     | --- | --- | --- | --- |
     | `daw_tempo_map_get` | `tempo_map_get` | 只读 | 无 |
     | `daw_tempo_map_set_points` | `tempo_map_set_points` | 事务写 | `Command::ApplyTempoWriteOps` |
     | `daw_time_signature_set_points` | `time_signature_set_points` | 事务写 | `Command::ApplyTimeSignatureWriteOps` |
     | `daw_clip_set_stretch_mode` | `clip_set_stretch_mode` | 事务写 | `Command::SetAudioClipStretchMode` |

   - **各工具 JSON Schema 与返回契约**：
     1. **`daw_tempo_map_get`**：
        - 入参（`additionalProperties: false`）：可选 `mode: "commit" | "preview"`（默认 `"commit"`，显式读取主总线快照或当前 A/B 试听候选快照）、可选 `query_ticks: u64[]`（最多 64 个采样点）。
        - 返回：`revision`、`is_constant`、`tempo_points`（每项含 `tick`、`bpm_milli`、`bpm`、`curve`）、`time_signature_points`（每项含 `tick`、`bar`、`numerator`、`beat_unit`），以及当提供 `query_ticks` 时的 `queries` 数组（`tick`、`bpm`、`time_signature`、`bar_beat_tick`、`seconds`）。
     2. **`daw_tempo_map_set_points`**：
        - 入参（`additionalProperties: false`）：必填 `ops: TempoWriteOp[]`（非空）；可选 `mode: "commit" | "preview"`（默认 `"commit"`）、`expected_revision: u64`、`label: string`（非空）。
        - 返回：`mode`、`outcome`（含新 `revision`、`transaction_id`、`diff`）、`detailed_diff`、`summary: TempoMapWriteSummary`（含 `affected_bar_start` / `affected_bar_end`）及更新后的 `tempo_map`。
     3. **`daw_time_signature_set_points`**：
        - 入参（`additionalProperties: false`）：必填 `ops: TimeSignatureWriteOp[]`（非空）；可选 `mode: "commit" | "preview"`、`expected_revision: u64`、`label: string`。
        - 返回：同 `daw_tempo_map_set_points`，附带按新拍号重算后的各变化点起始小节号。
     4. **`daw_clip_set_stretch_mode`**：
        - 入参（`additionalProperties: false`）：必填 `track_id: u64`、`clip_id: u64`、`stretch_mode: "off" | "wsola" | "transient_phase_vocoder"`；可选 `stretch_ratio_milli: u32`（`500..=2000`）、`mode: "commit" | "preview"`、`expected_revision: u64`、`label: string`。
        - 返回：`mode`、`outcome`、`detailed_diff` 及更新后的音频片段伸缩摘要（`track_id`、`clip_id`、`stretch_mode`、`stretch_ratio_milli`）。
   - **结构化错误码映射（对齐 `crates/unbound-daw-mcp/src/error.rs`）**：
     - 空 `ops`、非法枚举值、未知字段、无效 `label` → `JSONRPC_INVALID_PARAMS (-32602)`，`data.code = "invalid_params"`；
     - 越界 BPM、删除 `tick == 0` 锚点、重复/乱序 `tick`、非小节边界拍号点、非法 `stretch_ratio_milli` → `ERR_MODEL_OR_PATCH_INVARIANT (-32003)`，附带精确 `data.code`（`tempo_map_missing_initial_point` / `tempo_map_duplicate_tick` / `tempo_map_unsorted_points` / `tempo_map_unaligned_time_signature` / `tempo_map_invalid_bpm` / `invalid_stretch_ratio`）；
     - 不存在的 `track_id` / `clip_id` → `ERR_ENTITY_OR_ID (-32002)`；
     - 修订号不匹配 → `ERR_BASE_REVISION_CONFLICT (-32001)` 并返回 `RevisionConflict`。
   - **事务化 Undo / Redo / Preview 互操作**：三个写入工具均通过 `McpSessionHost::execute_commands` 执行，自动支持 `mode: "preview"`（写入隔离候选态并通过 `daw_preview_diff` / `daw_preview_commit` / `daw_preview_discard` 管控）以及提交后的 `daw_history_undo` / `daw_history_redo` / `daw_history_rollback_to_revision`。

4. **Wave 1B 独占文件围栏与服务入口说明**：
   - 经核查 `main @ 16a52ba9`，`crates/unbound-daw-mcp/src/server.rs` 并不存在；MCP JSON-RPC 主机与工具/Schema 注册分布在 `crates/unbound-daw-mcp/src/service/mod.rs`、`crates/unbound-daw-mcp/src/tools/mod.rs`、`crates/unbound-daw-mcp/src/protocol/schema/{mod.rs,tools.rs}` 与 `crates/unbound-daw-mcp/src/resources/`。Wave 1B 严格沿用该既有分层，绝不新建游离的 `server.rs`。
   - **Wave 1B 允许修改/新增**：`crates/unbound-daw-mcp/src/optimizer/**`、`crates/unbound-daw-mcp/src/tools/tempo.rs`、`crates/unbound-daw-mcp/src/tools/arrangement/**`、`crates/unbound-daw-mcp/src/tools/mod.rs`、`crates/unbound-daw-mcp/src/service/**`、`crates/unbound-daw-mcp/src/protocol/schema/**`、`crates/unbound-daw-mcp/src/error.rs`、`crates/unbound-daw-mcp/tests/integration/**`、`docs/adr/0039-*.md`、`docs/adr/0040-*.md`。
   - **严禁触碰**：`crates/unbound-daw-core/**`、`crates/unbound-daw-dsp/**`、`crates/unbound-daw-audio/**`、`crates/unbound-daw/**`、`.github/**`、`Cargo.toml`、`Cargo.lock`。
   - 集成测试严格以子模块挂载至单一入口 `crates/unbound-daw-mcp/tests/integration/main.rs`（如 `mod e7_optimizer_split_and_tempo_tools;`），禁止在 `tests/` 根目录散落独立 `.rs` 文件。

5. **不可妥协红线**：
   - 全仓 0 `unsafe` / 0 `extern` / 0 解释性注释（严禁 `.rs` 中出现 `//`、`///`、`//!`、`/* */`）；
   - `unbound-daw-mcp` 零 UI/GPU 依赖、零 `cpal` / `tokio` / `midir` / `rfd` 依赖；
   - `crates/unbound-daw-mcp/src/` 全部文件严格 `< 600` LOC（`optimizer/` 全目录目标 `< 450` LOC）。

## Considered Options

- **仅对 `optimizer/mod.rs` 抽取零散 helper 函数但不做子模块目录拆分**：`593` LOC 距红线仅差 `7` 行，小修小补无法为后续优化器扩展留出空间，且配置校验、快照评估与探针采样仍强耦合在同一文件；拆为 `config.rs` / `evaluator.rs` / `probes.rs` 职责正交，单文件稳定 `< 220` LOC。
- **MCP 变速工具省略 `daw_` 前缀（直接使用 `tempo_map_get`）**：当前 `crates/unbound-daw-mcp/src/tools/mod.rs` 全部 40 个工具统一采用 `daw_` 前缀；若唯独 Epoch 7 新增工具省略前缀将割裂协议命名体系。统一采用 `daw_` 前缀并在 ADR 中明确与 Spec `#147` 逻辑名的 1:1 映射，兼顾协议一致性与规格可追溯性。
- **允许 MCP 变速工具直接修改 `Project.tempo_map` 而不经由 `Command` / `TransactionBus`**：将破坏乐观并发锁（`expected_revision`）、A/B 试听隔离与撤销栈一致性；统一经由 Wave 0 冻结的 `Command::ApplyTempoWriteOps` / `ApplyTimeSignatureWriteOps` / `SetAudioClipStretchMode` 路由，彻底消除旁路写入风险。

## Consequences

- `crates/unbound-daw-mcp/src/optimizer/` 全目录单文件 `< 450` LOC，彻底解除 `593` LOC 高水位告警，且 100% 保持既有公开 API 与寻优确定性。
- Agent 可通过标准化、强校验、事务化的 MCP 工具读写可变速度轨、多拍号与 `TransientPhaseVocoder` 伸缩模式，并与现有 A/B 试听及 Undo/Redo 历史栈无缝协同。
- Wave 0 冻结共享契约后，Track A（Core/DSP）、Track B（MCP）与 Track C（桌面速度轨 UI）可在零合并冲突前提下完全并行施工。
