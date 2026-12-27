# 0022：Audio-to-Patch 协同事务语义与 MCP 工具扩展

**Status**: accepted

我们决定将 `AudioToPatchSession`（定义于 ADR-0021）完整接入 `unbound-daw-mcp` 的 `McpSessionHost` 事务与预览宿主，确立 A/B/R 三模式试听隔离语义、基于 `expected_revision` 与 `base_revision` 的乐观并发冲突裁决、原子一键应用与回滚事务契约，并扩展会话级 MCP 工具族与只读资源，同时严守 `unbound-daw-mcp` 绝对零 UI / GPU / WebView / `cpal` / `tokio` 依赖的架构红线。具体确立五项架构决策：

1. **单活动会话隔离与 `PreviewSession` 协同生命周期**：
   - **单活动会话互斥约束**：同一 `McpSessionHost` 实例在同一时刻最多允许存在 1 个未终结（`AnalyzingReference` / `Optimizing` / `ReadyForReview` / `PreviewingCandidate`）的 Audio-to-Patch 会话；若已存在未终结的 Audio-to-Patch 会话，或已存在外部独立开启的 `PreviewSession`，再次发起新会话必须立即拒绝并返回 JSON-RPC 错误码 `-32004`（`ERR_PREVIEW_SESSION_CONFLICT`，`data.code = "preview_session_conflict"`），要求先 `apply` 或 `rollback`/丢弃现有会话。
   - **与 `PreviewSession` 的统一承载**：
     - 寻优阶段（`Optimizing`）全程在内存克隆的候选 `Project` 快照上执行离线渲染与门禁评估，**严禁提前开启或修改 `PreviewSession`，也严禁触碰 `TransactionBus`**；
     - 进入 `ReadyForReview` 或 `PreviewingCandidate` 时，宿主将当前选中候选（默认 `candidate_index = 0`）的 `SetPatchNodeParam` 命令打包挂载至内部 `PreviewSession`，同步导出结构化 `DiffOverlaySnapshot`（复用 `core::diff::build_diff_overlay_snapshot`），确保桌面端既有「智能协同」参数幽灵态与 Audio-to-Patch 面板数据同源；
     - 切换 `candidate_index` 时，先无损释放旧候选 `PreviewSession` 并基于同一 `base_revision` 重新构建新候选的 `PreviewSession` 与 `DiffOverlaySnapshot`，确保基线快照与 `base_revision` 始终锚定会话起点。

2. **A/B/R 三模式试听切换语义（`AudioToPatchPreviewMode`）**：
   - 桌面与 MCP 统一使用 `AudioToPatchPreviewMode` 表达试听目标：
     - `original_patch`（A 槽）：映射至 `PreviewSlot::BaselineA`，`McpSessionHost::active_audio_snapshot()` 返回会话基线快照，供用户试听优化前原始音色；
     - `candidate_patch`（B 槽）：映射至 `PreviewSlot::CandidateB`，`active_audio_snapshot()` 返回选中候选 Patch 快照，供用户对比白盒寻优后的新音色；
     - `reference_audio`（R 槽）：仅当会话存在 `ReferenceAudioMeta`（由参考 WAV 导入发起）时允许切换，否则返回 `-32602`（`invalid_params`）。在 MCP 无头模式下，记录 `preview_mode = ReferenceAudio` 并返回参考音频元数据与权威 `DetailedAcousticReport`；在 Wave 2 桌面端，音频桥接层据此将播放源切换为已解码的单声道参考 WAV 缓冲循环试听，零污染工程 `Project` 与实时 DSP 图。

3. **一键应用（Apply）与一键回滚（Rollback）原子事务语义及乐观并发冲突裁决**：
   - **乐观并发冲突裁决（`-32001`）**：
     - `start` 支持可选 `expected_revision: Option<ProjectRevision>`；若不等于当前 `bus.revision()`，立即拒绝并返回 `-32001`（`ERR_BASE_REVISION_CONFLICT`）及完整 `RevisionConflict`（含 `expected_revision`、`actual_revision`、`latest_actor`、`latest_label`、`affected_entities`）；
     - `apply` 强制校验两重版本条件：(a) 若调用方传入 `expected_revision`，必须等于当前 `bus.revision()`；(b) 当前 `bus.revision()` 必须等于会话锁定起点 `session.base_revision`。只要会话期间人类或外部 stdio 客户端推进了主干版本，**严禁静默覆盖**，立即返回 `-32001` 与指向目标轨道 `patch` 的 `RevisionConflict`，会话保持 `ReadyForReview` / `PreviewingCandidate` 供调用方决定重跑或丢弃。
   - **一键应用（`apply`）**：
     - 仅允许在 `ReadyForReview` 或 `PreviewingCandidate` 阶段执行（且选中候选必须 `feasible == true`）；
     - 将选中候选的 `param_changes` 封装为单一原子 `Transaction`（`Command::SetPatchNodeParam` 列表），通过 `TransactionBus::commit_preview`（或无参数变更时校验后幂等提交）原子落盘，记录 `applied_revision`、更新 `revision_snapshots` 缓存并跃迁至 `Applied`；
     - 生成单一历史条目，天然兼容 `daw_history_undo` / `daw_history_redo` 与桌面端 Ctrl+Z。
   - **一键回滚（`rollback`）**：
     - **未提交态回滚（`Optimizing` / `ReadyForReview` / `PreviewingCandidate`）**：丢弃会话与内部 `PreviewSession`，主干 `ProjectRevision`、`IdAllocator` 与 Undo/Redo 栈 **100% 零变更**，跃迁至 `RolledBack`；
     - **已应用态回滚（`Applied`）**：校验主干未在 `applied_revision` 之后被其他外部事务覆盖（若 `bus.revision() != applied_revision` 且未显式传入匹配的 `expected_revision`，返回 `-32001` `RevisionConflict` 防止误回滚他人编辑）；校验通过后调用 `TransactionBus::rollback_to_revision(base_revision, actor, label)` 原子还原至优化前快照，记录 `rolled_back_to_revision` 并跃迁至 `RolledBack`；
     - 终态幂等与防呆：对已 `RolledBack` 或 `Failed` 会话调用 `apply` / `preview` / `step` 返回明确状态错误（`-32004`），绝不产生脏状态。

4. **MCP 会话工具族与只读资源扩展（`crates/unbound-daw-mcp/src/tools/` & `resources/`）**：
   - 完整保留既有 `daw_auto_patch_optimize`（一次性兼容入口，内部复用同一寻优内核），新增 6 个强类型会话工具（全部输入结构强制 `#[serde(deny_unknown_fields)]`）与 1 个只读资源：
     - `daw_audio_to_patch_start`：输入 `{ track_id, node_ids?, param_keys?, reference_wav_path?, target_features?, weights?, sample_rate_hz?, render_seed?, optimizer_seed?, start_tick, end_tick, max_iterations?, max_total_render_secs?, target_distance_threshold?, patience?, policy?, rollback_on_non_convergence?, run_immediately? (默认 true), expected_revision?, label? }`；强制校验 `reference_wav_path` 与 `target_features` 二选一互斥（均缺失或同时传入均返回 `-32602`）；输出完整 `AudioToPatchSessionSnapshot`；
     - `daw_audio_to_patch_step`：输入 `{ session_id?, max_steps? (默认 4, 范围 1..=32) }`；在 `Optimizing` 态下推进指定步数，返回更新后的 `AudioToPatchSessionSnapshot`；
     - `daw_audio_to_patch_status`：输入 `{ session_id? }`；无副作用查询当前活动或最近一次会话的 `AudioToPatchSessionSnapshot`；
     - `daw_audio_to_patch_preview`：输入 `{ session_id?, preview_mode, candidate_index? }`；切换 A/B/R 试听模式或候选索引，返回 `{ snapshot, diff_overlay }`；
     - `daw_audio_to_patch_apply`：输入 `{ session_id?, candidate_index?, expected_revision?, label? }`；原子提交选中候选，返回 `{ snapshot, outcome, diff_overlay }`；
     - `daw_audio_to_patch_rollback`：输入 `{ session_id?, expected_revision?, label? }`；取消未提交会话或回滚已应用会话至 `base_revision`，返回 `{ snapshot, rollback_outcome? }`；
     - **新增只读资源 `daw://audio_to_patch/session`**（常量 `RESOURCE_AUDIO_TO_PATCH_SESSION`）：在 `resources/list` 中公开注册，返回 `{ available: bool, session: Option<AudioToPatchSessionSnapshot> }`。
   - **错误码映射一致性**：在 `crates/unbound-daw-mcp/src/error.rs` 中将 `dsp::wav_import::WavImportError`（或 `DspError::Wav` / `InvalidReferenceAudio`）映射为 `-32005`（`ERR_TELEMETRY_RENDER_INVALID`，细化 `machine_code` 如 `reference_wav_invalid` / `reference_wav_silent` / `reference_wav_too_large`），确保外部 Agent 与桌面端均能精准区分输入音频问题与并发版本冲突。

5. **依赖树零耦合与桌面桥接边界**：
   - `cargo tree -p unbound-daw-mcp` 继续严守**绝对零 `unbound-ui` / `unbound-app` / Vulkan / GPU / WebView / `cpal` / `tokio` 依赖**与零 `unsafe`；
   - Wave 2 桌面桥接层（`crates/unbound-daw/src/bridge/`）直接组合调用 `unbound_daw_mcp::McpSessionHost`（或 `AudioToPatchSession`）与 `unbound_daw_dsp::wav_import`，通过只读 `AudioToPatchSessionSnapshot` 驱动 Track C 的 `views/audio_to_patch.rs`，**桌面 UI 视图层（`crates/unbound-daw/src/views/**`）严禁直接依赖 `unbound-daw-mcp` 或暴露任何 `MCP` / `PatchGraph` / `Revision` 等内部术语**（严格遵守 `.pengj-templates/gate.toml [ui_copy]`）。

## Considered Options

- **仅扩展原有 `daw_auto_patch_optimize` 增加一个 `reference_wav_path` 字段，不引入会话状态机与分步工具**：无法支撑桌面端实时进度展示、候选列表浏览、A/B/R 交互式试听切换与显式一键应用/回滚闭环，也无法满足外部 Agent 分阶段审阅候选后再决定提交的协同工作流。
- **允许多个并发 Audio-to-Patch 会话同时开启各自独立的 `PreviewSession`**：会与桌面端单一音频试听输出、单一「智能协同」幽灵态叠加层产生状态歧义，且多会话交叉提交易引发难以理解的版本冲突；单活动会话模型与现有 `PreviewSession` 单会话不变量完全一致，边界清晰可控。
- **在 `apply` 检测到 `base_revision != bus.revision()` 时自动三方合并参数**：音频合成器参数之间存在强非线性耦合（如滤波器截止、共鸣与增益），盲目三方合并极易导致削波或声学门禁失效；严格拒绝并返回结构化 `RevisionConflict` 让用户或 Agent 基于最新快照重跑是最安全的工程语义。

## Consequences

- 外部独立 MCP stdio 客户端与桌面端共享同一套 Audio-to-Patch 会话状态机、A/B/R 试听语义与乐观并发冲突裁决规则，彻底消除「桌面一套逻辑、MCP 另一套逻辑」的口径漂移。
- 一键应用产生单一原子事务、一键回滚保证未提交零污染且已提交可精准还原至 `base_revision`，为音乐人提供安全无忧的白盒音色自动匹配体验。
- 新增 6 个工具与 1 个资源完全向后兼容既有 28 个 MCP 工具与 7 个资源，且保持 `unbound-daw-mcp` 极简纯 Rust 依赖树与单一集成测试入口 `crates/unbound-daw-mcp/tests/integration/main.rs`。
