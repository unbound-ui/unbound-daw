# 0036：Epoch 6 双平台全量 Light/HiDPI/窄视口视觉矩阵、1280×800 客户区裁剪、分层驻留录屏与 Hub #29/Spec 自动闭合校验

**Status**: accepted

我们决定在 Epoch 6 Track C（Milestone `#18`：`E6-desktop-ux-focus-visual-matrix`，关联 Spec `#136`，规划基线 `#1#issuecomment-8125183841`）系统性升级双平台视觉回归矩阵与自动化收口门禁，完整闭环 `A6-4`、`J6-2`、`J6-3`、`J6-6`、`J6-7`：
1. **全量 Light + HiDPI（125%/150%）+ 窄视口（`1024×720` / `< 1100px`）视觉适配与实拍矩阵（`A6-4`、`J6-3`）**：Wave 1C 在 `views/**` 审计并修复全部核心面板的浅色对比度、HiDPI 弹性宽度与窄视口防挤压排版；Wave 2 扩展 `.github/visual-manifest.toml` 与 `.github/visual-scenarios/epoch6-workspace.json`，实现全场景双主题 + HiDPI + 窄视口双平台实拍覆盖；
2. **双平台客户区截图裁剪严格统一至 `1280×800`（`J6-2`）**：消除 Windows（`1296×839`，含 DWM 边框/标题栏装饰）与 Linux（`1280×800`）的截图尺寸差异，在采集脚手架与覆盖校验器中强制实施客户区归一化裁剪与像素尺寸断言；
3. **MP4 端到端录屏分层驻留时长（`J6-6`）**：将全局单一 `200ms` 驻留升级为两级分层驻留模型——普通交互过渡步 `200–300ms`、关键交付状态节点 **`600–800ms`**，显著提升人工与自动视觉审阅可读性，同时严控总时长 `<= 20s` 与体积 `< 4 MiB`；
4. **Windows 录屏开场主题稳定等待（`J6-7`）**：在 MP4 录屏启动 `frame_0001.png` 前执行显式主题设定、稳定等待与双帧 SHA-256 收敛采样（丢弃预热帧），彻底消除 Windows 开场 Frame 07–09 瞬态亮度跳变；
5. **保持 WebP 两两 SHA-256 去重并新增 Hub `#29` / Spec 自动闭合校验（`A6-4`）**：保留 `.github/visual-scenarios/check-visual-coverage.mjs` 既有全部视觉与声学硬门禁，新增 Hub `#29` 看板登记校验与当前 Epoch Spec Issues（`#134`、`#135`、`#136`）闭合状态自动化校验。

全流程维持零 `[skip-visual]` 豁免，强制通过 Linux Lavapipe 与 Windows 2025 VDD 双平台真机实拍与确定性声学门禁。

## Context

Epoch 5 双平台实拍（视觉看板 `#132`）虽实现了 `0` 异常与双平台 WAV 逐字节 SHA-256 一致，但在跨平台视觉工程化与审阅精度上仍遗留五项明确债务（`A6-4`、`J6-2`、`J6-3`、`J6-6`、`J6-7`）：

1. **主题、DPI 与视口覆盖存在明显盲区（`A6-4`、`J6-3`）**：`.github/visual-scenarios/epoch5-workspace.json` 中仅 `timeline_audio_clip_waveform` 拍摄了 `["dark", "light"]`，其余 `midi_record_hud_active`、`automix_panel_ready`、`mixer_and_export_clean` 均仅覆盖 `dark` 100% DPI `1280×800`，缺少全量 Light 主题、125%/150% HiDPI 与 `1024×720`（`< 1100px`）窄视口真机实拍证据。
2. **双平台截图尺寸不对齐（`J6-2`）**：Epoch 5 实拍中 Windows 端窗口捕获输出为 `1296×839`（混入 `16px` 水平边框与 `39px` 标题栏/底边 DWM 装饰），而 Linux 端为纯净 `1280×800` 客户区，导致并排对比视觉缩放不一致，且无法在自动化门禁中对双平台分辨率做统一硬断言。
3. **MP4 录屏关键交付状态驻留过短（`J6-6`）**：`.github/visual-scenarios/run-e5-visual-capture.mjs` 使用单一全局常量 `DWELL_MS = 200`（`15fps` 下仅 `3` 帧），对于导出完成胶囊响度读数、`.udaw` 保存反馈、录音提交结果或自动混音 A/B 差异对比等关键交付节点，审阅者难以在正常倍速下清晰辨认文字与指标。
4. **Windows 开场 Frame 07–09 出现瞬态亮度跳变（`J6-7`）**：`run-e5-visual-capture.mjs` 在执行完包含 `light` 主题的静态 `states` 后立即进入 `flows` 录屏，先拍 `initBuf` 再在 `steps[0]` 发送 `daw.theme.set(dark)`，导致 Windows 端开场前几帧仍处于旧主题或主题过渡期，第 7–9 帧突然跳变至暗色主题，形成明显的闪烁瑕疵。
5. **Hub `#29` 与 Spec 闭合缺少自动化校验（`A6-4`）**：`check-visual-coverage.mjs` 目前仅校验 `visual-manifest.toml`、场景 JSON、WebP 两两 SHA-256 去重与 `acoustic-report.json`，未自动核对视觉总览 Hub `#29` 是否已登记最新 Epoch 看板以及该 Epoch 的全部 Spec Issues 是否已正确闭环，容易在收口阶段遗漏手工同步。

## Decision

### 1. `A6-4` & `J6-3`：全量 Light + HiDPI（125%/150%）+ 窄视口（`< 1100px`）适配与矩阵

#### A. Wave 1C UI 适配审计清单（独占 `crates/unbound-daw/src/views/**`）
- **Light 主题对比度审计（`>= 4.5:1`）**：逐一审计 `views/{transport,tracks,meters,whitebox}.rs`、`views/layout/{chrome,toast,recovery}.rs`、`views/timeline/{canvas,waveform,automation,ghost}.rs`、`views/piano_roll/**`、`views/mixer/**`、`views/audio_to_patch/**`、`views/automix/**`，确保浅色主题下：
  - 所有文字、数值胶囊、禁用态与边框均使用 `Token` 或主题分支 `is_dark` 高对比色值；
  - 音频录音臂高亮、MIDI 热插拔提示、波形零线与淡入/淡出斜坡、自动混音掩蔽条在浅色底上清晰可辨；
- **125% / 150% HiDPI 弹性布局扩展（`views/layout/state.rs`）**：
  - 扩展 `HiDpiLayoutMetrics::for_scale(scale_factor: f32)`，新增顶栏设备名最大字符配额 `transport_port_max_chars` 与协同条/Toast 最小宽度保护参数，在 `1.25x` 与 `1.50x` 缩放下防止顶栏按钮、协同徽标、底部抽屉页签与混音台推子槽发生截断或重叠；
- **窄视口（`1024×720` / `< 1100px`）收敛**：
  - 结合 `ADR-0035` 的 `TRANSPORT_NARROW_WIDTH_PX = 1080.0`（顶栏分组紧凑化与设备名省略）、`compute_collab_and_toast_budgets`（协同条与 Toast 独立宽度预算）及既有的 `RECOVERY_BANNER_NARROW_WIDTH_PX = 1100.0`（恢复横幅双行折行），在 `crates/unbound-daw/tests/integration/` 补齐 `1280×800`、`1024×720`、`125%`、`150%` 四档视口与 `Dark`/`Light` 双主题无头几何与图元预算断言。

#### B. Wave 2 双平台视觉实拍矩阵（独占 `.github/visual-manifest.toml` & `.github/visual-scenarios/**`）
Wave 2 新增 `.github/visual-scenarios/epoch6-workspace.json` 与采集驱动 `.github/visual-scenarios/run-e6-visual-capture.mjs`，并更新 `.github/visual-manifest.toml`（`[[visual_boards]] id = "epoch6-workspace"`，`[[surfaces]] id = "daw-e6-workspace"`），强制双平台（`windows` + `linux`）全量实拍：

| 场景 ID | 媒体 | 主题 | 目标客户区尺寸 / DPI | 验收覆盖点 |
| :--- | :---: | :---: | :---: | :--- |
| `udaw_workspace_and_focus` | WebP | `dark`, `light` | `1280×800` · 100% | `A6-1` + `J6-3`：`.udaw` 打开/保存顶栏入口、资产打包状态提示、文本框聚焦态与全局快捷键保护 |
| `audio_midi_record_hotplug` | WebP | `dark`, `light` | `1280×800` · 100% | `A6-3` + `J6-4`：顶栏独立 MIDI/音频输入分组、音轨音频录音臂、输入设备选择与 MIDI 热插拔反馈 |
| `narrow_hidpi_chrome_polish` | WebP | `dark`, `light` | `1024×720` · 125%/150% | `J6-3` + `J6-4` + `J6-5`：窄视口与 HiDPI 下顶栏 MIDI 分组省略、协同条紧凑徽标与右侧 Toast 胶囊独立防挤压排版 |
| `mixer_export_lufs_unified` | WebP | `dark`, `light` | `1280×800` · 100% | `J6-5` + `J6-8`：混音台全量深/浅双主题与导出完成胶囊权威 `ExportAcousticSummary`（`LUFS` / `dBTP`）展示 |
| `daw_e6_full_workflow` | MP4 | `dark`（开场主题稳定） | `1280×800` · 15fps | `J6-2` + `J6-6` + `J6-7` + `A6-1..A6-4`：开场零亮度跳变 → `.udaw` 保存/打开 → 焦点保护验证 → 音频/MIDI 录制与热插拔 → 窄屏切换 → 混音导出权威 `LUFS`/`dBTP` 闭环（关键节点 `600–800ms` 驻留） |

### 2. `J6-2`：统一 Windows 与 Linux 客户区截图裁剪至 `1280×800`

- **客户区尺寸归一化协议（Wave 2 采集脚手架）**：
  - 每个场景显式声明目标客户区尺寸 `viewport: { width, height }`（默认 `1280×800`，窄视口场景为 `1024×720`）；
  - 截屏管线优先调用控制面 `/screenshot` 直接获取无边框客户区 PNG；
  - 在写入最终 WebP 与 MP4 帧前，采集脚本读取 PNG IHDR 头中的 `(actual_w, actual_h)`：
    - 若 `(actual_w, actual_h) == (target_w, target_h)`：直通编码，零缩放插值失真；
    - 若在 Windows 平台上捕获到含 DWM 窗口边框尺寸（`actual_w > target_w` 或 `actual_h > target_h`，典型为 `1296×839` 对应目标 `1280×800`）：按标准 Windows 客户区偏移计算裁剪参数 `crop_x = Math.floor((actual_w - target_w) / 2)`、`crop_y = Math.max(0, actual_h - target_h - crop_x)`，通过 `ffmpeg -vf "crop=${target_w}:${target_h}:${crop_x}:${crop_y}"` 精确剥离窗口标题栏与左右/底部边框，产出严格 `1280×800`（或窄视口 `1024×720`）纯净客户区图像；
    - 禁止通过非等比拉伸掩盖边框偏差；若实际尺寸小于目标客户区尺寸，直接报错拦截并写入 `driver-health.json`。
- **静态门禁尺寸校验（`check-visual-coverage.mjs`）**：
  - 在 `check-visual-coverage.mjs` 内置纯 Node.js WebP 宽高解析器（支持 `VP8 `、`VP8L`、`VP8X` 三种标准头格式，零第三方依赖），对每张产物 WebP 强制校验像素宽高严格等于场景声明的 `viewport`（标准场景 `1280×800`，窄视口场景 `1024×720`），尺寸偏差超过 `0px` 即判定失败。

### 3. `J6-6`：MP4 录屏分层驻留时长（关键交付节点 `600–800ms`）

- **两级分层驻留模型**：
  - 废除单一全局 `DWELL_MS = 200` 驻留机制，在 `epoch6-workspace.json` 的 `flows[].steps[]` 中为每个步骤声明驻留层级与时长：
    - `tier: "transition"`（默认普通交互过渡步骤，如切页签、滚动、微调参数）：`dwellMs ∈ [200, 300]`（`15fps` 下写入 `3–5` 帧）；
    - `tier: "milestone"`（关键交付状态节点，如 `.udaw` 保存/打开完成反馈、焦点聚焦抑制状态、音频/MIDI 录制提交态、热插拔告警、自动混音 A/B 对比、导出完成胶囊权威 `LUFS`/`dBTP` 读数）：`dwellMs ∈ [600, 800]`（`15fps` 下写入 `9–12` 帧）。
  - 编码规格维持省流量红线：`libx264` + `yuv420p` + `CRF 28` + `15fps` + `-movflags +faststart` + `-an`，总时长严格 `<= 20s`，文件体积目标 `< 1.5 MiB`、硬上限 `4 MiB`；
  - `check-visual-coverage.mjs` 在 `verifyManifestAndScenario` 阶段新增静态校验：
    1. 每个 `flow` 至少包含 `>= 3` 个 `tier === "milestone"` 关键交付节点；
    2. 每个 `milestone` 步骤的 `dwellMs` 必须满足 `600 <= dwellMs && dwellMs <= 800`；
    3. 估算总时长 `sum(dwellMs) / 1000` 不超过 `maxDurationSec`（`<= 20s`）。

### 4. `J6-7`：Windows 录屏开场主题稳定等待（消除 Frame 07–09 亮度跳变）

- **三步开场稳定协议（Wave 2 录屏驱动 `run-e6-visual-capture.mjs`）**：
  - 在进入每个 `flow` 录制循环、写入 `frame_0001.png` 之前，强制执行：
    1. **前置主题复位**：读取 `flow.initialTheme`（默认 `"dark"`），显式调用控制面 `app.daw.theme.set`（`params: { theme: initialTheme }, settle: true`），不再依赖上一个静态 `state` 残留的主题，也不将初始主题切换放在 `flow.steps[0]` 内；
    2. **平台稳定等待**：发送主题切换后强制静默等待 `themeSettleMs`（Linux `>= 400ms`，Windows `>= 600ms`），确保 `PlatformWindow` 帧回调与 Vulkan 交换链完成全部在途缓冲刷新；
    3. **双帧收敛预热采样（丢弃预热帧）**：连续捕获 2 帧预热截图并计算归一化客户区像素的 SHA-256 摘要；若两帧摘要不一致，则间隔 `200ms` 重试（最多 4 次）直至相邻两帧完全一致；全部预热帧仅用于收敛校验且**不写入** `framesDir`，确认收敛后再采集并写入 `frame_0001.png`。
  - 同步在 `driver-health.json` 记录 `flowThemeStabilized: true` 与收敛耗时/重试次数，供事后审计追踪。

### 5. `A6-4`：`check-visual-coverage.mjs` WebP 去重保持与 Hub `#29` / Spec 自动闭合校验

- **既有硬门禁 100% 保留**：
  - `verifyManifestAndScenario`：`schema_version = 2`、双平台 `["windows", "linux"]`、双主题 `["dark", "light"]`、非空脚本、`states`（`webp`）与 `flows`（`mp4`）与场景 JSON 1-to-1 对齐；
  - `verifyArtifactBundle`：`driver-health.json`（`ok: true`、`errors: []`、`skippedActions: 0`）、静态场景 WebP **两两 SHA-256 去重**（拦截渲染假死/重复帧）、WebP `<= 1 MiB` 与 MP4 `<= 4 MiB`、`exports/*.wav` 合法 `RIFF/WAVE` 头、`exports/acoustic-report.json` 权威声学零削波与零 NaN 校验。
- **新增 Hub `#29` 与 Spec 自动闭合校验模块（`verifyHubAndSpecClosure`）**：
  - 在 `check-visual-coverage.mjs` 新增独立纯函数 `verifyHubAndSpecClosure(hubBody, specIssues, expectedConfig)` 与命令行开关：
    - `--closure-fixture <json>`：读取本地 JSON 快照（包含 `hubIssueNumber: 29`、`hubBody`、`expectedBoardMarkers`、`specIssues: [{ number, state }]`），便于 `--self-test` 离线覆盖正向与负向回归用例；
    - `--verify-closure --closure-mode <advisory|enforce>`：在 CI 收口阶段由工作流通过 `gh api` 拉取 Hub `#29` 正文与当前 Epoch Spec Issues（`#134`、`#135`、`#136`）状态并喂入校验器：
      1. 校验 Hub `#29` 正文包含 Epoch 5 看板（`#132`）与当前 Epoch 6 验收看板登记行及合法锚点；
      2. 校验 `specIssues` 中所有预期 Spec 编号均存在；在 `enforce` 模式下要求全部 `state === "closed"`，在 `advisory` 模式下仅打印待闭合清单而不阻断开发中 PR。
  - `--self-test` 同步扩展至少 4 个新负向用例：客户区尺寸不匹配（`1296×839` 拦截）、`milestone` 驻留时长低于 `600ms` 拦截、Hub `#29` 缺失当前 Epoch 看板登记拦截、Spec Issue 未闭合（`enforce` 模式）拦截。

### 6. 活体战争迷雾与双平台实拍红线（Wave 2 强校验）

1. `crates/unbound-daw/src/main.rs` 永久保留 `.with_desktop_startup_warmup(false)`；
2. `with_control_extension` 所有非只读 `app.daw.*` 控制指令执行后必须显式调用 `runtime.invalidate()`；
3. 控制面启动参数固定 `--ctl --ctl-http --ctl-no-auth`，Windows 端本地 HTTP 严格串行排队（`enqueueHttp` + `Connection: close`）；
4. Linux 无头实拍环境必须安装 `fonts-noto-cjk`；
5. 零 `[skip-visual]` 豁免，Linux Lavapipe 与 Windows 2025 VDD 双平台真机实拍 + WebP 两两 SHA-256 去重 + 确定性声学门禁全绿。

## Considered Options

- **仅在文档中约定 Windows 手动调整窗口大小，不在采集脚本与 `check-visual-coverage.mjs` 强制裁剪与校验**：Windows DWM 边框宽度随系统主题和 DPI 变化，手工调窗极易回归为 `1296×839`；自动客户区裁剪 + WebP 像素头硬校验可永久根治 `J6-2`。
- **将全部 MP4 步骤统一拉长至 `700ms`**：会导致 20 步工作流总时长达到 `14–18s` 且大量过渡帧拖沓冗余，推高 MP4 体积；采用 `transition`（`200–300ms`）与 `milestone`（`600–800ms`）分层驻留可在总时长与体积红线内最大化关键状态可读性。
- **在 `check-visual-coverage.mjs` 中硬编码在线调用 `gh` 命令而不提供 `--closure-fixture` 纯函数接口**：会导致无网络或无 token 的离线 CI 无法运行 `--self-test`；将校验核心抽为纯函数 `verifyHubAndSpecClosure` 并同时支持 fixture 离线自测与 CI 注入实况数据，兼顾可靠性与可测性。

## Consequences

- `A6-4`、`J6-2`、`J6-3`、`J6-6`、`J6-7` 全部转化为可静态校验、可离线 `--self-test` 回归、可双平台真机验收的硬性工程契约；
- 全量 Light、125%/150% HiDPI 与 `1024×720` 窄视口成为双平台实拍一等公民，消除暗色单视口视觉盲区；
- Windows 与 Linux 实拍画面尺寸严格对齐 `1280×800`（窄视口 `1024×720`），MP4 开场零亮度跳变且关键交付节点驻留清晰；
- Hub `#29` 看板登记与 Spec Issues 闭合纳入自动化校验闭环，彻底消除收口遗漏。
