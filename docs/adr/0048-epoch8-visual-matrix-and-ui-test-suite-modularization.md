# 0048：Epoch 8 双平台视觉/HiDPI/MP4/WAV 实拍矩阵与 UI 集成测试子模块治理

**Status**: accepted

我们决定在 Epoch 8 Track C（Milestone `#24`：`E8-track-c-desktop-freeze-bridge-visual`，关联 Spec `#160`，基线 `main` @ `d57fdd8c06eb64400a5ae4fe97dfb62a04d107a0`，承接 `ADR-0036` 与 `ADR-0042`）冻结以下两项质量基础设施决策：
1. **Epoch 8 双平台视觉/HiDPI/MP4/WAV 实拍场景矩阵**：在 Wave 1C 独占新增 `.github/visual-scenarios/epoch8-workspace.json` 与采集驱动 `.github/visual-scenarios/run-e8-visual-capture.mjs`，覆盖轨道冻结前/后对比、冻结态波形锁态与中文写保护引导、原地并轨弹窗与结果轨、分轨遥测徽章四大核心场景；在 Linux Lavapipe 与 Windows 2025 VDD 双平台强制执行 `1280×800 @ 1.5×` HiDPI 抽检、ISO BMFF `+faststart` MP4 端到端录屏以及确定性 WAV 逐字节 SHA-256 校验，由 Wave 2 统一挂载至 `.github/visual-manifest.toml` 与 Epoch 8 视觉看板（常驻 Hub `#29` 永不关闭）。
2. **Epoch 7 遗留 Advisory #3（4 个超 600 LOC UI 集成测试子模块目录化拆分）**：将 `crates/unbound-daw/tests/integration/` 下 4 个历史超 600 LOC 文件（`e5_wave1_ui_views.rs` 817 LOC、`e7_wave1c_ui_views.rs` 744 LOC、`views_timeline_pianoroll.rs` 692 LOC、`e4_views_automation_polish.rs` 655 LOC）全部拆分为同名目录子模块，确保所有测试子文件严格 `< 550` LOC、零删减测试断言，并严格维持单一 `crates/unbound-daw/tests/integration/main.rs` 集成测试二进制入口。

## Context

截至 Epoch 7 合龙基线（`main` @ `d57fdd8c06eb64400a5ae4fe97dfb62a04d107a0`），视觉验收链路与 UI 集成测试套存在两类亟待清零的工程债：

1. **Epoch 8 冻结与原地并轨能力缺乏双平台实拍与确定性声学验真矩阵**：现行 `.github/visual-manifest.toml` 与 `.github/visual-scenarios/epoch7-workspace.json` 聚焦于 Epoch 7 的速度轨与原生焦点隔离，尚未覆盖 Epoch 8 新增的冻结/解冻前后对照、冻结波形锁态叠加层与写保护中文引导、原地并轨弹窗与结果轨生成、分轨遥测徽章在 `1280×800 @ 1.5×` 与 `1024×720 @ 1.5×` 下的排版稳定性，也尚未在实拍驱动中固化“冻结前/后或重复确定性导出 WAV 逐字节 SHA-256 一致性”校验。
2. **Epoch 7 遗留 Advisory #3（UI 集成测试 4 个子模块突破 600 LOC）**：
   - `crates/unbound-daw/tests/integration/e5_wave1_ui_views.rs` 达 `817` LOC；
   - `crates/unbound-daw/tests/integration/e7_wave1c_ui_views.rs` 达 `744` LOC；
   - `crates/unbound-daw/tests/integration/views_timeline_pianoroll.rs` 达 `692` LOC；
   - `crates/unbound-daw/tests/integration/e4_views_automation_polish.rs` 达 `655` LOC。
   单文件体量过大导致测试夹具与领域断言高度耦合、增量维护成本攀升；同时 `.pengj-templates/gate.toml` 已启用 `test_layout.forbid_scattered_dirs = [..., "crates/unbound-daw/tests"]` 与 `test_layout.allowed_top_level_files = ["main.rs", "integration.rs", "common.rs"]`，严禁通过新增散落顶层测试二进制来规避行数问题，必须通过 `tests/integration/<module>/` 目录子模块方式完成治理。

## Decision

### 1. Epoch 8 双平台视觉/HiDPI/MP4/WAV 实拍场景矩阵

Wave 1C 独占新增 `.github/visual-scenarios/epoch8-workspace.json` 与 `.github/visual-scenarios/run-e8-visual-capture.mjs`（Wave 2 将其正式注册到 `.github/visual-manifest.toml` 的 `[[visual_boards]] id = "epoch8-workspace"` 与 `[[surfaces]] id = "daw-e8-workspace"`，并归档至常驻 Hub `#29`）。

#### A. 双平台（Linux Lavapipe + Windows 2025 VDD）场景矩阵冻结

| 场景 ID | 媒体 | 主题 | 目标客户区尺寸 / 缩放 | 核心验收覆盖点 |
| :--- | :---: | :---: | :---: | :--- |
| `freeze_before_and_after` | WebP | `dark`, `light` | `1280×800` · `1.0×` | 轨道冻结前/后对照：轨道头与混音台「冻结 / 解冻」按钮状态切换、冻结锁定徽章、预估负载释放标签与时间轴冻结态切换 |
| `frozen_waveform_lock_and_write_guard` | WebP | `dark`, `light` | `1280×800` · `1.5×` (`isolatedInstance`) | HiDPI 1.5× 抽检 #1：冻结态时间轴波形锁态叠加层（「已冻结 · 只读」胶囊与斜纹锁态边框）及触发冻结轨写操作后的中文写保护引导 Toast/横幅与一键解冻入口 |
| `bounce_in_place_dialog_and_result` | WebP | `dark`, `light` | `1280×800` · `1.5×` (`isolatedInstance`) | HiDPI 1.5× 抽检 #2：原生原地并轨配置弹窗（模式二选一、尾音秒数、区间选择）及提交并轨后生成的音频结果轨与原轨静音状态 |
| `stem_telemetry_badges_narrow_hidpi` | WebP | `dark`, `light` | `1024×720` · `1.5×` (`isolatedInstance`) | 窄视口 + HiDPI 1.5× 抽检：分轨遥测徽章（LUFS / dBTP / 活跃效果数）、负载高建议冻结指示与底部状态栏紧凑响度胶囊防挤压排版 |
| `daw_e8_full_workflow` | MP4 | `dark`（开场双帧稳定） | `1280×800` · `15fps` | 端到端闭环录屏：开场双帧 SHA-256 收敛 → 查看分轨遥测 → 执行轨道冻结与锁态波形展示 → 触发冻结轨写保护中文提示 → 解冻恢复 → 原地并轨弹窗提交并生成结果轨 → 切换浅色主题并执行 WAV 确定性导出（分层驻留 `250ms`/`700ms`，满足 ISO BMFF `+faststart` 与时长门禁） |

#### B. 媒体规格、ISO BMFF 校验与确定性 WAV 逐字节 SHA-256 门禁

1. **静态截图（WebP）**：
   - 双平台客户区严格归一化至场景声明逻辑像素尺寸（`1280×800` 或 `1024×720`），编码为 WebP（`q=82–85`，单张目标 `< 300 KB`、硬上限 `1 MiB`）；
   - 保留同一场景内两两 SHA-256 判重校验，拦截冻结帧或未生效状态切换；
   - 满足 `verifyManifestAndScenario` 既有硬断言：至少 `>= 2` 个 `1280×800 @ 1.5×`（`isolatedInstance: true`）高密度抽检场景与 `>= 1` 个 `1024×720` 窄视口场景。
2. **动态录屏（MP4 ISO BMFF `+faststart`）**：
   - 统一使用 `libx264` + `yuv420p` + `CRF 28` + `15fps` + `-movflags +faststart` + `-an`，时长满足 `2.0s <= duration <= 20.0s`，目标 `< 1.5 MiB`、硬上限 `4 MiB`；
   - 经既有 `check-visual-coverage.mjs` 纯 JS ISO BMFF 盒解析器硬校验：首顶层盒为 `ftyp`、`moovOffset < mdatOffset` 且 `moov/mvhd` 时长合法；
   - 开场双帧执行 SHA-256 稳定收敛，消除窗口初始化抖动。
3. **确定性 WAV 逐字节 SHA-256 校验（Epoch 8 新增硬门禁）**：
   - `run-e8-visual-capture.mjs` 在驱动中以固定 `DEFAULT_RENDER_SEED` 执行两次确定性 WAV 导出（分别命名为 `e8-deterministic-pass1.wav` 与 `e8-deterministic-pass2.wav`，以及冻结后渲染对照 `e8-frozen-render.wav`）；
   - 脚本使用 Node.js 内置 `crypto.createHash("sha256")` 对导出 WAV 执行逐字节哈希校验：
     - 断言 `sha256(pass1) === sha256(pass2)`（零字节漂移），且文件字节数 `> 44`（有效 WAV 头 + PCM 载荷）；
     - 校验伴随 `exports/acoustic-report.json` 满足 `clip_sample_count == 0` 与 `nan_inf_count == 0`；
     - 将逐字节 SHA-256 摘要、文件字节数与响度指标写入采集产物清单 `e8-capture-summary.json`，供 CI 与视觉看板审计复核。
4. **双平台实拍底线延续**：
   - 控制面启动参数固定 `--ctl --ctl-http --ctl-no-auth`，Windows 2025 VDD 严格串行排队（`enqueueHttp` + `Connection: close`）；
   - Linux Lavapipe 环境确保预装 `fonts-noto-cjk`，杜绝中文冻结/并轨文案方块乱码；
   - 永久保留 `main.rs` 的 `.with_desktop_startup_warmup(false)` 与非只读控制指令后显式 `runtime.invalidate()`；
   - 全量媒体资产通过 `gh --attach` 直传目标仓原生 `user-attachments` 并经 HTTP 200 抽检后挂载至 Epoch 8 视觉看板，常驻 Hub `#29` 及全部历史视觉看板（`#132`/`#144`/`#145` 等）永不关闭。

### 2. Advisory #3：4 个超 600 LOC UI 集成测试子模块目录化拆分方案

严格遵守以下四项原则：
- **单一入口不变**：保留 `crates/unbound-daw/tests/integration/main.rs` 作为唯一集成测试二进制入口；将原 `<name>.rs` 原地替换为 `<name>/mod.rs` 及子文件后，`tests/integration/main.rs` 中的 `mod <name>;` 声明无需任何改动，完全符合 `.pengj-templates/gate.toml` 的 `test_layout` 门禁且不触碰 Wave 2 独占文件 `main.rs`。
- **单文件严格 `< 550` LOC**：拆分后每个测试子文件目标控制在 `< 400` LOC、硬上限 `< 550` LOC。
- **零测试流失**：100% 保留既有全部 `#[test]` 用例名与断言逻辑，不合并、不弱化、不忽略任何测试。
- **公共夹具下沉至各自 `mod.rs`**：各目录 `mod.rs` 仅承载该模块共享的测试夹具与 `mod` 声明，领域断言按功能内聚拆分。

#### A. `e5_wave1_ui_views.rs`（当前 `817` LOC）→ `crates/unbound-daw/tests/integration/e5_wave1_ui_views/`

| 目标文件 | 归属内容（夹具 / `#[test]` 函数） | 目标行数预算 |
| :--- | :--- | :---: |
| `e5_wave1_ui_views/mod.rs` | 子模块声明、`new_demo_bus`、`sample_detailed_report`、`sample_peaks`、`sample_audio_to_patch_snapshot`、`sample_recovery_candidate`、`E5ShellHarnessApp` 与 `E5ShellHarnessState` | `< 250` LOC |
| `e5_wave1_ui_views/waveform_and_recording.rs` | `waveform_pyramid_fade_envelope_and_audio_clip_hit_test`、`midi_recording_and_automix_ghost_overlays_render_and_compile` | `< 260` LOC |
| `e5_wave1_ui_views/shortcuts_and_polish.rs` | `shortcuts_and_file_dialog_stub_work_deterministically`、`j5_automation_capsule_tension_handles_light_and_hidpi_metrics`、`j5_sound_match_spectrum_and_narrow_recovery_banner_render_cleanly` | `< 380` LOC |

#### B. `e7_wave1c_ui_views.rs`（当前 `744` LOC）→ `crates/unbound-daw/tests/integration/e7_wave1c_ui_views/`

| 目标文件 | 归属内容（夹具 / `#[test]` 函数） | 目标行数预算 |
| :--- | :--- | :---: |
| `e7_wave1c_ui_views/mod.rs` | 子模块声明、`E7ShellHarnessApp`、`E7ShellHarnessState`、`make_test_snapshot`、`RecordingTempoBridge`、`sample_export_summary` | `< 240` LOC |
| `e7_wave1c_ui_views/focus_and_shortcuts.rs` | `native_focus_reducer_covers_all_three_field_kinds_and_stale_blur_idempotency`、`shortcuts_baseline_bindings_and_contextual_rules_remain_intact` | `< 230` LOC |
| `e7_wave1c_ui_views/tempo_and_status.rs` | `tempo_track_geometry_ops_hit_test_and_bridge_dispatch_work_deterministically`、`status_bar_export_notice_reuses_compact_loudness_source_of_truth`、`workspace_shell_renders_expanded_tempo_track_and_export_loudness_in_dark_and_light` | `< 340` LOC |

#### C. `views_timeline_pianoroll.rs`（当前 `692` LOC）→ `crates/unbound-daw/tests/integration/views_timeline_pianoroll/`

| 目标文件 | 归属内容（夹具 / `#[test]` 函数） | 目标行数预算 |
| :--- | :--- | :---: |
| `views_timeline_pianoroll/mod.rs` | 子模块声明、`new_test_bus`、`commit_action` | `< 90` LOC |
| `views_timeline_pianoroll/timeline_and_pianoroll.rs` | `quantize_grid_exact_ppq_ticks_and_zero_drift`、`timeline_clip_drag_overlap_split_duplicate_rename_and_undo_redo`、`piano_roll_marquee_drag_quantize_velocity_ramp_and_undo_redo` | `< 330` LOC |
| `views_timeline_pianoroll/meters_whitebox_and_shell.rs` | `logarithmic_dbfs_meter_scale_colors_and_peak_hold`、`whitebox_fine_step_reset_inline_parse_and_layout_drawer`、`high_density_viewport_culling_and_60fps_invalidation_budget`、`WorkspaceHarnessApp` 与 `workspace_shell_drawer_tabs_collapse_a11y_and_dual_theme_smoke` | `< 340` LOC |

#### D. `e4_views_automation_polish.rs`（当前 `655` LOC）→ `crates/unbound-daw/tests/integration/e4_views_automation_polish/`

| 目标文件 | 归属内容（夹具 / `#[test]` 函数） | 目标行数预算 |
| :--- | :--- | :---: |
| `e4_views_automation_polish/mod.rs` | 子模块声明、`new_demo_bus`、`sample_detailed_report`、`sample_sound_match_snapshot`、`sample_recovery_candidate`、`E4ViewsHarnessApp` 与 `E4ViewsHarnessState` | `< 240` LOC |
| `e4_views_automation_polish/layout_and_automation.rs` | `judge_j1_j2_j3_j4_layout_and_color_invariants`、`automation_curve_coordinates_rendering_hit_test_and_transactions` | `< 260` LOC |
| `e4_views_automation_polish/sound_match_and_copy_guard.rs` | `sound_match_panel_and_autosave_recovery_banner_render_cleanly`、`collect_rs_files`、`extract_quoted_literals` 与 `ui_copy_zero_internal_jargon_guard` | `< 230` LOC |

#### E. 新增 Epoch 8 UI 集成测试子模块（Wave 1C 新增，Wave 2 在 `main.rs` 注册）

- 新增 `crates/unbound-daw/tests/integration/e8_wave1c_ui_views.rs`（严格 `< 550` LOC），覆盖：
  - 轨道冻结/解冻视图状态迁移、锁态波形 `Draw2dCommand` 生成与双主题渲染；
  - 冻结轨道写保护拦截与中文引导文案校验；
  - 原地并轨弹窗参数边界夹紧（`tail_seconds`、`replace_in_place`、`range_ticks`）与 Bridge 端口调用桩验证；
  - 分轨遥测徽章格式化（含削波过载警示、窄视口紧凑态）与 `[ui_copy]` 零内部术语守卫。

### 3. Wave 边界与可机检验收清单

- **Wave 1C 独占**：
  - 4 个测试目录拆分替换（`e5_wave1_ui_views/`、`e7_wave1c_ui_views/`、`views_timeline_pianoroll/`、`e4_views_automation_polish/`）及新增 `e8_wave1c_ui_views.rs`；
  - `.github/visual-scenarios/epoch8-workspace.json` 与 `.github/visual-scenarios/run-e8-visual-capture.mjs`。
- **Wave 2 总装专属**：
  - `crates/unbound-daw/tests/integration/main.rs`（挂载 `mod e8_wave1c_ui_views;` 与 `mod e8_wave2_consolidation;`）；
  - `.github/visual-manifest.toml`（切换至 `epoch8-workspace` 看板并执行双平台真机实拍上墙）。
- **可机检验收标准**：
  - `crates/unbound-daw/tests/integration/**` 下全部 `.rs` 文件 `< 550` LOC，零新增顶层散落测试文件；
  - `cargo test -p unbound-daw --test integration` 全量通过且既有测试数量只增不减；
  - 双平台实拍产出全部 4 组 WebP（双主题）+ 1 组 MP4（通过 ISO BMFF `+faststart` 校验）+ 确定性 WAV 逐字节 SHA-256 零漂移校验报告。

## Considered Options

- **将 4 个超 600 LOC 集成测试拆分为独立的 `crates/unbound-daw/tests/<name>.rs` 顶层文件**：直接违反 `.pengj-templates/gate.toml` 的 `test_layout.forbid_scattered_dirs` 门禁，且会为每个文件生成独立链接的测试二进制，显著拖慢 CI 编译链接速度。采用 `tests/integration/<module>/mod.rs` 目录子模块方式既清零 Advisory #3 又保持单一测试二进制入口。
- **直接复用 `run-e7-visual-capture.mjs` 而不新建 `run-e8-visual-capture.mjs`**：在 Epoch 8 并行开发中直接修改 `run-e7-visual-capture.mjs` 会影响基线回归且难以隔离新增的确定性 WAV 逐字节 SHA-256 门禁逻辑。独立新建 `run-e8-visual-capture.mjs` 与 `epoch8-workspace.json` 可保持 Wave 1C 围栏纯净并支持 Wave 2 平滑切换。
- **仅抽查 WAV 响度报告而不校验逐字节 SHA-256**：响度指标存在浮点容差，无法捕捉非确定性随机种子漂移或并行线程竞态引入的尾部单采样差异。增加确定性 WAV 逐字节 SHA-256 校验可提供位级确定性保障。

## Consequences

- Epoch 8 轨道冻结、锁态波形写保护、原地并轨弹窗与分轨遥测在 Linux Lavapipe 与 Windows 2025 VDD 双平台获得完整的 HiDPI 1.5×、ISO BMFF `+faststart` MP4 与确定性 WAV SHA-256 实拍保障；
- Advisory #3 彻底清零，4 个历史超 600 LOC UI 集成测试子模块全部降至 `< 400` LOC（远低于 `550` LOC 红线），同时保持单一 `tests/integration/main.rs` 入口与零测试流失；
- Wave 1C 与 Wave 2 文件围栏清晰无交集，为后续 Wave 0 契约冻结与三路并行实施奠定坚实基础。
