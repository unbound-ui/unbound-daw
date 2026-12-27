# 0018：桌面主壳大文件模块化拆分与双平台视觉实拍矩阵

**Status**: accepted

我们决定在 Epoch 3（Milestone `#9`：`E3-daw-ux-diff-ghost-debt`）对 `crates/unbound-daw/src` 中超过千行的三个核心文件——`views/viewmodel.rs`（`1,439` LOC）、`bridge.rs`（`1,444` LOC）与 `control.rs`（`1,038` LOC）——按 Wave 1C 与 Wave 2 严格互斥的文件围栏分阶段拆分为职责单一的子模块目录，同时固化桌面启动护栏、Windows 控制面 HTTP 串行化、Linux 中文字体依赖与零 `[skip-visual]` 豁免的双平台真机视觉实拍矩阵。

## Context

截至 Epoch 2 结束，`crates/unbound-daw/src/` 共包含 16 个 `.rs` 文件、总计 `7,532` LOC，其中三个核心文件已超过 1,000 行且承载了多重混合职责：

1. `crates/unbound-daw/src/views/viewmodel.rs`（`1,439` LOC）：同时包含轨色常量、量化网格、时间轴视图状态与重叠检测、钢琴卷帘编辑与框选状态、`WorkspaceAction` 全量枚举及 `compile_workspace_action` 事务编译器、`FrameInvalidationTracker`。
2. `crates/unbound-daw/src/bridge.rs`（`1,444` LOC）：同时包含传输/电平/导出/合成器快照类型与 `UiEngineCommand`、`UiEngineBridge` trait、`ActiveAudioBackend` 音频后端生命周期、协同预览与 Diff 状态管理、以及离线 WAV 导出与声学分析管线。
3. `crates/unbound-daw/src/control.rs`（`1,038` LOC）：同时包含 `ControlInspectSummary` 状态巡检序列化、控制面命令表定义（`daw_control_commands`）以及控制面动作分发执行器（`execute_control_action` / `execute_workspace_control_action`）。

Epoch 3 将继续向桌面主壳接入混音台推子/Send/FX、Loop Brace、视觉 Diff 幽灵态、物理建模参数与自动化视图，若不先按清晰边界模块化拆分，上述三文件将迅速膨胀至 2,000+ LOC，显著增加 Wave 1C 与 Wave 2 并发施工时的合并冲突与回归风险。

## Decision

### 1. 精确模块化拆分边界（Wave 1C 与 Wave 2 零冲突分工）

所有拆分严格保持**对外 `pub` API 向后兼容**（通过各子目录 `mod.rs` 重新导出关键类型与函数），严禁产生循环依赖，且全仓严守零解释性源码注释与零 `unsafe`。

#### A. Wave 1C 独占拆分：`crates/unbound-daw/src/views/viewmodel/`（原 `views/viewmodel.rs`，1,439 LOC）

Wave 1C 在其独占围栏 `crates/unbound-daw/src/views/**` 内完成以下 4 个子模块拆分：

| 目标文件 | 职责边界 | 承载符号与逻辑 |
| :--- | :--- | :--- |
| `views/viewmodel/mod.rs` | 模块聚合、公开重导出与帧失效追踪 | 轨色表与常量（`TRACK_COLOR_COUNT`、`track_color_token`、`track_color_label`）、`QuantizeGrid`、`FrameInvalidationTracker`、`ViewModelError`、公开 `pub use` |
| `views/viewmodel/timeline.rs` | 编曲时间轴与循环区间视图状态 | `ClipDragMode`、`TransientClipDrag`、`TransientLoopDrag`、`TimelineViewState`、`check_clip_overlap`、小节标尺刻度与 Loop Brace 拖拽/吸附计算 |
| `views/viewmodel/piano_roll.rs` | 钢琴卷帘编辑、框选与音高重心聚焦 | `NoteDragMode`、`TransientNoteDrag`、`MarqueeSelection`、`PianoRollViewState`、`NoteUpdateSpec`、`center_on_clip_notes` |
| `views/viewmodel/actions.rs` | 工作区动作枚举与核心事务编译器 | `WorkspaceAction`（含混音台推子/声像/Send/FX 旁路、Loop Brace、抽屉高度、Diff 幽灵态切换）、`make_transaction`、`build_minimal_output_patch`、`compile_workspace_action` |

#### B. Wave 2 Consolidator 统筹拆分：`bridge/` 与 `control/`

为确保 Wave 1A/1B/1C 三路并行零冲突，`crates/unbound-daw/src/{app.rs,bridge.rs,control.rs,main.rs}` 由 Wave 2 Consolidator 统一接管并拆分：

1. **`crates/unbound-daw/src/bridge/`**（原 `bridge.rs`，1,444 LOC）：

| 目标文件 | 职责边界 | 承载符号与逻辑 |
| :--- | :--- | :--- |
| `bridge/mod.rs` | 桥接主结构体与命令调度骨架 | `ShellEngineBridge` 构造、事务提交、`sync_compiled_plan`、`UiEngineBridge` 核心调度与子模块重导出 |
| `bridge/types.rs` | 纯数据快照、命令枚举与错误类型 | `TransportState`、`EngineStatus`、`MeterLevels`、`ExportState`、`SynthParamKey`、`SynthParamsSnapshot`、`NotePreview`、`TrackSummary`、`EngineSnapshot`、`CollabStatusSummary`、`UiEngineCommand`、`BridgeError`、`UiEngineBridge` trait |
| `bridge/audio_backend.rs` | 音频后端生命周期与无锁快照轮询 | `ActiveAudioBackend`、`Drop` 安全清理、`poll_snapshot`、实时/手动步进与 `dbfs_to_linear` 转换 |
| `bridge/collab.rs` | 智能协同预览、A/B 切换、回滚与 Diff 幽灵态构建 | `collab_status`、`collab_begin_preview`、`collab_toggle_ab`、`collab_rollback`、`DiffOverlaySnapshot` 视图投影与 `actor_label` |
| `bridge/export.rs` | 离线 WAV 渲染导出与权威声学报告生成 | `export_wav_file`、统一消费 Wave 0 权威 `AcousticReport` 与 WAV 落盘校验 |

2. **`crates/unbound-daw/src/control/`**（原 `control.rs`，1,038 LOC）：

| 目标文件 | 职责边界 | 承载符号与逻辑 |
| :--- | :--- | :--- |
| `control/mod.rs` | 模块聚合与共享辅助解析 | `drawer_tab_slug`、`parse_drawer_tab`、`theme_label`、`sanitize_dbfs` 与子模块重导出 |
| `control/inspect.rs` | 状态巡检摘要与 JSON 序列化 | `ControlInspectSummary`（含权威 `AcousticReport` 导出响度/峰值、混音台/Loop Brace/Diff 幽灵态巡检字段） |
| `control/actions.rs` | 控制面指令表与动作分发执行 | `daw_control_commands`、`ControlActionResult`、`execute_control_action`、`execute_workspace_control_action`（补齐混音台推子/Send/FX、Loop Brace 与 Diff 幽灵态控制面指令） |

### 2. 跨平台运行时与测试架构不可违背护栏（Living Fog of War 固化）

1. **桌面启动护栏**：`crates/unbound-daw/src/main.rs` 必须永久保持 `HostProfile::DesktopApp.capabilities().with_desktop_startup_warmup(false)`，严禁移除或改为 `true`。
2. **控制面启动与 Windows HTTP 串行化**：
   - 桌面控制面实拍统一以 `--ctl --ctl-http --ctl-no-auth` 启动；
   - Windows 侧视觉采集脚本及控制面客户端的 HTTP 请求必须严格串行排队（`enqueueHttp` + `Connection: close`），杜绝并发连接导致 Windows 句柄阻塞或连接重置。
3. **Linux 无头字体基线**：Linux Lavapipe 无头视觉实拍环境必须安装 `fonts-noto-cjk`，保证新增自然中文 UI 文案（含混音台 FX 简称与智能协同 Diff 幽灵态标签）零缺字/零豆腐块。
4. **单一集成测试入口与零注释红线**：
   - 严守 `.pengj-templates/gate.toml` 中 `test_layout.forbid_scattered_dirs`，`crates/unbound-daw/tests/` 保持单一入口 `crates/unbound-daw/tests/integration/main.rs`，新增测试以子模块挂入（如 `views_mixer_ruler_ghost.rs`）；
   - 全仓 `.rs` 文件严禁包含解释性源码注释；
   - 依赖治理：`cargo tree -p unbound-daw` 保持纯 Rust + 原生 `unbound-ui`（Vulkan 1.3），严禁引入 `unbound-webview`、WebView、C++ FFI 或 `unsafe`。

### 3. Epoch 3 双平台无豁免真机视觉实拍验收矩阵（Wave 2 落地）

Wave 2 Consolidator 合并三路主线后，须更新 `.github/visual-manifest.toml` 与 `.github/visual-scenarios/epoch3-workspace.json`，在 **Windows VDD** 与 **Linux Lavapipe** 双平台执行 **零 `[skip-visual]` 豁免** 真机实拍（静态图 WebP `q=82-85` `< 300 KB`；短视频 H.264 MP4 `libx264` `yuv420p` `CRF 28` `18fps` `-an` `<= 20s`），覆盖全部修复点与新交互：

| 场景 ID | 媒体 | 主题 | 验收覆盖点 |
| :--- | :---: | :---: | :--- |
| `timeline_ruler_loop` | WebP | `dark`, `light` | 编曲时间轴 `1 \| 2 \| 3 \| 4` 小节标尺、高亮可拖拽 Loop Brace、深色 `Bass`/`Drums` 高对比区分度、右侧主总线 `0 / -6 / -12 / -24 / -60 dB` 完整无裁切、钢琴卷帘首屏自动居中至音符重心 |
| `mixer_console_live` | WebP | `dark` | 播放中混音台通道条垂直对数推子、声像旋钮、Send 旋钮、FX 插入槽位（含旁路态）、底部抽屉拖拽拉高后完整视野与三色对数电平实时跳动 |
| `whitebox_phys_fx` | WebP | `dark` | 白盒参数抽屉底部安全内边距（最底排滑块不贴底）、物理建模音源参数与 FX 机架槽位切换 |
| `collab_diff_ghost` | WebP | `dark` | 开启「智能协同 · 变更对比」后时间轴与参数滑块上的视觉 Diff 幽灵态叠加层、前后数值徽标（如 `120 → 124 BPM`），零内部术语泄露 |
| `export_unified_lufs` | WebP | `dark` | 导出完成后 Windows/Linux 双平台 `unbound-daw-mixdown.wav` 文件名完整无截断，导出胶囊响度与峰值数值与 `acoustic-report.json`（权威 `AcousticReport`）完全一致 |
| `daw_e3_interactive_flow` | MP4 | `dark` | 动态录屏：调整混音台推子/声像/FX 旁路 → 拖拽底部抽屉高度 → 拖拽 Loop Brace → 开启变更对比幽灵态 → A/B 试听 → 一键回滚 |
| `wav_export_e2e_v3` | MP4 | `dark` | 端到端触发多轨白盒 + 物理建模 + FX 立体声 WAV 导出并确认状态回执与权威声学报告落盘 |

## Considered Options

- **继续在单文件 `bridge.rs` / `viewmodel.rs` / `control.rs` 上叠加 Epoch 3 新功能**：短期改动文件数少，但单文件将突破 2,000 LOC，且会导致 Wave 1C 与 Wave 2 产生严重代码冲突。
- **在 Wave 1C 同步拆分 `bridge.rs` 和 `control.rs`**：直接越界破坏 Wave 1C 文件围栏，会与 Wave 2 整合主线 1/主线 2 新契约产生剧烈冲突。
- **在 CI 中使用 `[skip-visual]` 跳过 Linux 或 Windows 单侧实拍**：无法捕获平台专属字体宽度截断（如 Windows `.wa`）或深色渲染色差，违背项目视觉零豁免红线。

## Consequences

- `crates/unbound-daw/src` 中所有单文件将回落至 `< 600` LOC 的健康体量，职责清晰、易于独立单测与后续演进。
- Wave 1C 与 Wave 2 的文件围栏完全互斥，支撑 Epoch 3 三条主线并行高效推进。
- 双平台真机视觉实拍矩阵将 Epoch 2 Judge 的全部 5 项注记与 Epoch 3 新增 DAW 交互全部纳入自动化回归防线。
