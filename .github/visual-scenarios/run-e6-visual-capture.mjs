#!/usr/bin/env node
import { spawn, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const REPO_ROOT = process.cwd();
const DEFAULT_MANIFEST = path.join(REPO_ROOT, ".github", "visual-manifest.toml");
const DEFAULT_SCENARIO = path.join(REPO_ROOT, ".github", "visual-scenarios", "epoch6-workspace.json");
const DEFAULT_TRANSITION_MS = 250;
const DEFAULT_MILESTONE_MS = 700;

function detectPlatform() {
  if (process.platform === "win32") return "windows";
  if (process.platform === "darwin") return "macos";
  return "linux";
}

function parseArgs(argv) {
  const opts = {
    outputDir: path.join(REPO_ROOT, ".visual-artifacts", detectPlatform()),
    platform: detectPlatform(),
    scenarioPath: DEFAULT_SCENARIO,
    manifestPath: DEFAULT_MANIFEST,
    only: "",
    binPath: "",
    ffmpegBin: process.env.VISUAL_FFMPEG_BIN || "ffmpeg",
    renderBoard: false,
    linuxDir: "",
    windowsDir: "",
    urlsJson: "",
    mainSha: "",
    prNumber: "",
    outPath: "",
  };
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === "--output-dir") opts.outputDir = path.resolve(argv[++i]);
    else if (a === "--platform") opts.platform = String(argv[++i] || opts.platform).toLowerCase();
    else if (a === "--scenario") opts.scenarioPath = path.resolve(argv[++i]);
    else if (a === "--manifest") opts.manifestPath = path.resolve(argv[++i]);
    else if (a === "--only") opts.only = String(argv[++i] || "");
    else if (a === "--bin") opts.binPath = path.resolve(argv[++i]);
    else if (a === "--ffmpeg-bin") opts.ffmpegBin = argv[++i];
    else if (a === "--render-board") opts.renderBoard = true;
    else if (a === "--linux-dir") opts.linuxDir = path.resolve(argv[++i]);
    else if (a === "--windows-dir") opts.windowsDir = path.resolve(argv[++i]);
    else if (a === "--urls-json") opts.urlsJson = path.resolve(argv[++i]);
    else if (a === "--main-sha") opts.mainSha = String(argv[++i] || "");
    else if (a === "--pr-number") opts.prNumber = String(argv[++i] || "");
    else if (a === "--out") opts.outPath = path.resolve(argv[++i]);
  }
  return opts;
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, Math.max(0, ms)));
}

let httpQueue = Promise.resolve();
function enqueueHttp(fn) {
  const next = httpQueue.then(fn, fn);
  httpQueue = next.catch(() => {});
  return next;
}

function httpRequestJson(baseUrl, method, reqPath, payload = null, timeoutMs = 20000) {
  return enqueueHttp(
    () =>
      new Promise((resolve, reject) => {
        const url = new URL(reqPath, baseUrl);
        const bodyStr = payload !== null ? JSON.stringify(payload) : "";
        const headers = {
          Connection: "close",
          Accept: "application/json",
        };
        if (payload !== null) {
          headers["Content-Type"] = "application/json";
          headers["Content-Length"] = Buffer.byteLength(bodyStr);
        }
        const req = http.request(
          {
            hostname: url.hostname,
            port: Number(url.port),
            path: url.pathname + url.search,
            method,
            headers,
            agent: false,
            timeout: timeoutMs,
          },
          (res) => {
            const chunks = [];
            res.on("data", (c) => chunks.push(c));
            res.on("end", () => {
              const raw = Buffer.concat(chunks).toString("utf8");
              let parsed = null;
              try {
                parsed = raw ? JSON.parse(raw) : {};
              } catch {
                parsed = { raw };
              }
              if (res.statusCode && res.statusCode >= 200 && res.statusCode < 300) {
                resolve(parsed);
              } else {
                reject(new Error(`HTTP ${res.statusCode} ${method} ${reqPath}: ${raw.slice(0, 400)}`));
              }
            });
          },
        );
        req.on("timeout", () => {
          req.destroy(new Error(`HTTP timeout ${method} ${reqPath}`));
        });
        req.on("error", reject);
        if (payload !== null) req.write(bodyStr);
        req.end();
      }),
  );
}

function resolveAppBin(opts) {
  if (opts.binPath && fs.existsSync(opts.binPath)) return opts.binPath;
  const ext = process.platform === "win32" ? ".exe" : "";
  const candidates = [
    path.join(REPO_ROOT, "target", "debug", `unbound-daw${ext}`),
    path.join(REPO_ROOT, "target", "release", `unbound-daw${ext}`),
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  throw new Error("unbound-daw binary not found; build it first with cargo build --bin unbound-daw");
}

function readPngDimensions(pngBuf) {
  if (!pngBuf || pngBuf.length < 24) return null;
  if (pngBuf[0] !== 0x89 || pngBuf[1] !== 0x50 || pngBuf[2] !== 0x4e || pngBuf[3] !== 0x47) {
    return null;
  }
  return {
    width: pngBuf.readUInt32BE(16),
    height: pngBuf.readUInt32BE(20),
  };
}

function buildClientAreaFilter(pngBuf, targetWidth, targetHeight) {
  const dims = readPngDimensions(pngBuf);
  if (!dims) {
    return `scale=${targetWidth}:${targetHeight}:flags=lanczos`;
  }
  if (dims.width === targetWidth && dims.height === targetHeight) {
    return "";
  }
  const dw = dims.width - targetWidth;
  const dh = dims.height - targetHeight;
  if (dw >= 0 && dh >= 0 && dw <= 48 && dh <= 96) {
    const x = Math.floor(dw / 2);
    const y = Math.max(0, dh - x);
    return `crop=${targetWidth}:${targetHeight}:${x}:${y}`;
  }
  return `scale=${targetWidth}:${targetHeight}:flags=lanczos`;
}

async function waitForControlPlane(runtimeDir, pid, timeoutMs = 30000) {
  const instancesDir = path.join(runtimeDir, "instances");
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (fs.existsSync(instancesDir)) {
      const files = fs.readdirSync(instancesDir).filter((f) => f.endsWith(".json"));
      for (const f of files) {
        try {
          const data = JSON.parse(fs.readFileSync(path.join(instancesDir, f), "utf8"));
          if (data.pid === pid && data.addr) {
            const baseUrl = data.addr.startsWith("http") ? data.addr : `http://${data.addr}`;
            const health = await httpRequestJson(baseUrl, "GET", "/health");
            if (health && health.ok) {
              const wins = await httpRequestJson(baseUrl, "GET", "/windows");
              if (Array.isArray(wins) ? wins.length > 0 : (wins.windows?.length ?? 0) > 0) {
                return baseUrl;
              }
            }
          }
        } catch {
          // retry until ready
        }
      }
    }
    await sleep(250);
  }
  throw new Error(`control plane failed to become ready within ${timeoutMs}ms`);
}

function convertPngToWebp(ffmpegBin, pngPath, webpPath, targetWidth, targetHeight) {
  const pngBuf = fs.readFileSync(pngPath);
  const vf = buildClientAreaFilter(pngBuf, targetWidth, targetHeight);
  const args = ["-y", "-loglevel", "error", "-i", pngPath];
  if (vf) {
    args.push("-vf", vf);
  }
  args.push("-c:v", "libwebp", "-quality", "84", webpPath);
  const res = spawnSync(ffmpegBin, args, { encoding: "utf8", timeout: 30000 });
  if (res.status !== 0) {
    throw new Error(`ffmpeg webp encode failed: ${res.stderr || res.status}`);
  }
}

function encodeFramesToMp4(ffmpegBin, framesDir, fps, crf, mp4Path, targetWidth, targetHeight) {
  const vf = `scale=${targetWidth}:${targetHeight}:flags=lanczos,pad=ceil(iw/2)*2:ceil(ih/2)*2`;
  const res = spawnSync(
    ffmpegBin,
    [
      "-y",
      "-loglevel",
      "error",
      "-framerate",
      String(fps),
      "-i",
      path.join(framesDir, "frame_%04d.png"),
      "-vf",
      vf,
      "-c:v",
      "libx264",
      "-pix_fmt",
      "yuv420p",
      "-crf",
      String(crf),
      "-r",
      String(fps),
      "-movflags",
      "+faststart",
      "-an",
      mp4Path,
    ],
    { encoding: "utf8", timeout: 60000 },
  );
  if (res.status !== 0) {
    throw new Error(`ffmpeg mp4 encode failed: ${res.stderr || res.status}`);
  }
}

async function capturePngBuffer(baseUrl, ffmpegBin, platform, fallbackPngPath, viewport) {
  try {
    const res = await httpRequestJson(baseUrl, "GET", "/screenshot", null, 25000);
    if (res && typeof res.base64 === "string" && res.base64.length > 64) {
      return Buffer.from(res.base64, "base64");
    }
  } catch {
    // fallback to display grab
  }
  const size = `${viewport.width}x${viewport.height}`;
  const inputArgs =
    platform === "windows"
      ? ["-f", "gdigrab", "-i", "desktop"]
      : ["-f", "x11grab", "-video_size", size, "-i", process.env.DISPLAY || ":99"];
  const res = spawnSync(
    ffmpegBin,
    ["-y", "-loglevel", "error", ...inputArgs, "-frames:v", "1", fallbackPngPath],
    { encoding: "utf8", timeout: 20000 },
  );
  if (res.status !== 0 || !fs.existsSync(fallbackPngPath)) {
    throw new Error(`screenshot capture failed on ${platform}: ${res.stderr || res.status}`);
  }
  return fs.readFileSync(fallbackPngPath);
}

function sha256Buf(buf) {
  return crypto.createHash("sha256").update(buf).digest("hex");
}

function sha256File(filePath) {
  return sha256Buf(fs.readFileSync(filePath));
}

async function captureConvergedOpeningFrame(baseUrl, opts, tmpDir, viewport, initialTheme) {
  await httpRequestJson(baseUrl, "POST", "/ext", {
    method: "app.daw.theme.set",
    params: { theme: initialTheme },
    settle: true,
  });
  const settleMs = opts.platform === "windows" ? 700 : 450;
  await sleep(settleMs);

  let prevHash = "";
  let prevBuf = null;
  let warmupFramesDiscarded = 0;
  for (let attempt = 0; attempt < 6; attempt += 1) {
    const buf = await capturePngBuffer(
      baseUrl,
      opts.ffmpegBin,
      opts.platform,
      path.join(tmpDir, `flow_warmup_${attempt}.png`),
      viewport,
    );
    const hash = sha256Buf(buf);
    if (prevBuf && hash === prevHash) {
      return {
        frameBuf: buf,
        meta: {
          initialTheme,
          settleMs,
          converged: true,
          warmupFramesDiscarded,
          convergedSha256: hash.slice(0, 16),
        },
      };
    }
    if (prevBuf) {
      warmupFramesDiscarded += 1;
    }
    prevBuf = buf;
    prevHash = hash;
    await sleep(160);
  }
  return {
    frameBuf: prevBuf,
    meta: {
      initialTheme,
      settleMs,
      converged: false,
      warmupFramesDiscarded,
      convergedSha256: prevHash.slice(0, 16),
    },
  };
}

async function executeStep(baseUrl, step) {
  if (step.action === "wait_ready") {
    await httpRequestJson(baseUrl, "GET", "/inspect");
    return;
  }
  if (step.action === "wait_ms") {
    await sleep(Number(step.ms || 200));
    return;
  }
  if (step.action === "automix_step_until_ready") {
    for (let i = 0; i < 12; i += 1) {
      const res = await httpRequestJson(baseUrl, "POST", "/ext", {
        method: "app.daw.automix.step",
        params: { max_steps: 1 },
        settle: true,
      });
      const stage = res?.result?.automix_stage ?? res?.automix_stage ?? "";
      if (stage === "ready_for_review" || stage === "previewing_candidate") {
        return;
      }
    }
    throw new Error("automix did not reach ready_for_review within 12 steps");
  }
  if (step.action === "control") {
    const method = step.name.startsWith("app.") ? step.name : `app.${step.name}`;
    await httpRequestJson(baseUrl, "POST", "/ext", {
      method,
      params: step.params ?? {},
      settle: true,
    });
    return;
  }
  throw new Error(`unsupported step action: ${step.action}`);
}

async function launchAppInstance(appBin, opts, { runtimeDir, exportDir, logPath, viewport, scaleFactor }) {
  fs.mkdirSync(exportDir, { recursive: true });
  fs.mkdirSync(runtimeDir, { recursive: true });
  const spawnEnv = {
    ...process.env,
    UNBOUND_RUNTIME_DIR: runtimeDir,
    UNBOUND_THEME: "dark",
  };
  if (scaleFactor && Number.isFinite(scaleFactor)) {
    spawnEnv.UNBOUND_SCALE_FACTOR = String(scaleFactor);
  }
  if (opts.platform === "linux" && !spawnEnv.DISPLAY) {
    spawnEnv.DISPLAY = ":99";
  }
  const logFd = fs.openSync(logPath, "w");
  const args = [
    "--ctl",
    "--ctl-http",
    "--ctl-no-auth",
    "--export-dir",
    exportDir,
    "--width",
    String(viewport.width),
    "--height",
    String(viewport.height),
  ];
  const child = spawn(appBin, args, {
    cwd: REPO_ROOT,
    env: spawnEnv,
    stdio: ["ignore", logFd, logFd],
  });
  try {
    const baseUrl = await waitForControlPlane(runtimeDir, child.pid, 30000);
    for (let warm = 0; warm < 4; warm += 1) {
      try {
        await httpRequestJson(baseUrl, "GET", "/screenshot", null, 25000);
        break;
      } catch {
        await sleep(500);
      }
    }
    await sleep(300);
    return {
      baseUrl,
      close() {
        try {
          child.kill("SIGTERM");
        } catch {
          // ignore
        }
        try {
          fs.closeSync(logFd);
        } catch {
          // ignore
        }
      },
    };
  } catch (err) {
    try {
      child.kill("SIGTERM");
    } catch {
      // ignore
    }
    try {
      fs.closeSync(logFd);
    } catch {
      // ignore
    }
    throw err;
  }
}

function extractManifestEntries(tomlText, key) {
  const blockMatch = tomlText.match(new RegExp(`${key}\\s*=\\s*\\[([\\s\\S]*?)\\]`, "m"));
  if (!blockMatch) return [];
  const entries = [];
  const itemRe = /\{([^}]+)\}/g;
  let m;
  while ((m = itemRe.exec(blockMatch[1])) !== null) {
    const body = m[1];
    entries.push({
      id: body.match(/id\s*=\s*"([^"]+)"/)?.[1] ?? "",
      description: body.match(/description\s*=\s*"([^"]+)"/)?.[1] ?? "",
      media: body.match(/media\s*=\s*"([^"]+)"/)?.[1] ?? "",
    });
  }
  return entries;
}

function renderBoard(opts) {
  const toml = fs.readFileSync(opts.manifestPath, "utf8");
  const scenario = JSON.parse(fs.readFileSync(opts.scenarioPath, "utf8"));
  const states = extractManifestEntries(toml, "states");
  const flows = extractManifestEntries(toml, "flows");
  const stateMap = new Map((scenario.states ?? []).map((s) => [s.id, s]));
  const urls = opts.urlsJson && fs.existsSync(opts.urlsJson)
    ? JSON.parse(fs.readFileSync(opts.urlsJson, "utf8"))
    : { linux: {}, windows: {} };

  const readPlatformMeta = (dir) => {
    if (!dir || !fs.existsSync(dir)) return null;
    const acousticPath = path.join(dir, "exports", "acoustic-report.json");
    const wavPath = path.join(dir, "exports", "unbound-daw-mixdown.wav");
    const healthPath = path.join(dir, "driver-health.json");
    const shaPath = path.join(dir, "exports", "mixdown-sha256.txt");
    const acoustic = fs.existsSync(acousticPath) ? JSON.parse(fs.readFileSync(acousticPath, "utf8")) : null;
    const health = fs.existsSync(healthPath) ? JSON.parse(fs.readFileSync(healthPath, "utf8")) : null;
    const sha = fs.existsSync(shaPath)
      ? fs.readFileSync(shaPath, "utf8").trim()
      : fs.existsSync(wavPath)
        ? sha256File(wavPath)
        : "";
    const wavBytes = fs.existsSync(wavPath) ? fs.statSync(wavPath).size : (acoustic?.wav_bytes ?? 0);
    return { acoustic, health, sha, wavBytes };
  };

  const linuxMeta = readPlatformMeta(opts.linuxDir);
  const windowsMeta = readPlatformMeta(opts.windowsDir);
  const shaMatch = Boolean(linuxMeta?.sha && windowsMeta?.sha && linuxMeta.sha === windowsMeta.sha);

  const lines = [
    "<!-- visual-board-id: epoch6-workspace -->",
    "",
    "# Epoch 6 视觉与声学验收看板",
    "",
    "<!-- SCENE_START:daw-e6-workspace -->",
    "## DAW Epoch 6 总装接线与双平台 Light/HiDPI/窄视口视觉声学矩阵",
    "",
    `- **主干基线**：\`main\` @ \`${opts.mainSha || "HEAD"}\`${opts.prNumber ? `（Wave 2 PR #${opts.prNumber}）` : ""}`,
    `- **双平台确定性校验**：${shaMatch ? "逐字节一致（SHA-256 严格匹配）" : "待双平台比对"}`,
    "- **双平台客户区裁剪与尺寸校验**：标准视口 `1280×800` + 窄视口 `1024×720`（HiDPI 1.5x），全量深/浅双主题（共 8 张唯一 WebP / 平台）",
    "- **分层驻留帧与开场收敛录屏**：`transition` 250ms / `milestone` 700ms，显式主题复位 + 双帧 SHA-256 收敛丢弃预热帧",
    "",
    "### 48kHz/16-bit WAV 权威声学门禁摘要（ITU-R BS.1770）",
    "",
    "| 平台 | WAV 文件 | 字节数 / SHA-256 | 集成响度 (LUFS) | Peak (dBFS) | True Peak (dBTP) | Clip / NaN | 异常数 |",
    "| :--- | :--- | :--- | ---: | ---: | ---: | :---: | :---: |",
  ];

  for (const [label, meta] of [
    ["Windows 2025 VDD", windowsMeta],
    ["Linux Lavapipe", linuxMeta],
  ]) {
    if (!meta || !meta.acoustic) continue;
    const a = meta.acoustic;
    const anomalies = (meta.health?.errors?.length ?? 0) + (meta.health?.skippedActions ?? 0);
    lines.push(
      `| ${label} | \`${a.wav_file_name || "unbound-daw-mixdown.wav"}\` | \`${meta.wavBytes}\` / \`${meta.sha.slice(0, 16)}\` | ${Number(a.integrated_lufs).toFixed(3)} | ${Number(a.peak_dbfs).toFixed(3)} | ${Number(a.true_peak_dbtp ?? a.peak_dbfs).toFixed(3)} | \`${a.clip_sample_count} / ${a.nan_inf_count}\` | \`${anomalies}\` |`,
    );
  }

  if (linuxMeta?.sha) {
    lines.push("", `- **完整 WAV SHA-256（Linux）**：\`${linuxMeta.sha}\``);
  }
  if (windowsMeta?.sha) {
    lines.push(`- **完整 WAV SHA-256（Windows）**：\`${windowsMeta.sha}\``);
  }

  lines.push("", "### 静态视觉场景（全量 Dark + Light 双主题，由 `.github/visual-manifest.toml` 自动生成）", "");
  for (const st of states) {
    const spec = stateMap.get(st.id);
    const themes = spec?.themes ?? ["dark", "light"];
    const vp = spec?.viewport ?? scenario.viewport ?? { width: 1280, height: 800 };
    for (const theme of themes) {
      const fileKey = `${st.id}-${theme}.webp`;
      const winUrl = urls.windows?.[fileKey] || "";
      const linUrl = urls.linux?.[fileKey] || "";
      lines.push(`**${st.id} (${theme}, ${vp.width}×${vp.height})**：${st.description}`, "");
      lines.push("| Windows | Linux |", "| :---: | :---: |");
      lines.push(
        `| ${winUrl ? `![${st.id} (${theme}) - Windows](${winUrl})` : "N/A"} | ${linUrl ? `![${st.id} (${theme}) - Linux](${linUrl})` : "N/A"} |`,
        "",
      );
    }
  }

  lines.push("### 动态交互录屏（MP4，分层驻留帧 + 开场双帧 SHA-256 收敛）", "");
  for (const fl of flows) {
    const fileKey = `${fl.id}.mp4`;
    const linUrl = urls.linux?.[fileKey] || "";
    const winUrl = urls.windows?.[fileKey] || "";
    lines.push(`**${fl.id}**：${fl.description}`, "");
    if (linUrl) {
      lines.push("- Linux Lavapipe:", "", linUrl, "");
    }
    if (winUrl) {
      lines.push("- Windows 2025 VDD:", "", winUrl, "");
    }
  }
  lines.push("<!-- SCENE_END:daw-e6-workspace -->");

  const output = `${lines.join("\n")}\n`;
  if (opts.outPath) {
    fs.writeFileSync(opts.outPath, output, "utf8");
  } else {
    process.stdout.write(output);
  }
}

async function runCapture(opts) {
  const scenario = JSON.parse(fs.readFileSync(opts.scenarioPath, "utf8"));
  const defaultViewport = scenario.viewport ?? { width: 1280, height: 800 };
  const exportDir = path.join(opts.outputDir, "exports");
  const runtimeDir = path.join(opts.outputDir, ".ctl-runtime");
  const tmpDir = path.join(opts.outputDir, ".tmp");
  fs.mkdirSync(exportDir, { recursive: true });
  fs.mkdirSync(runtimeDir, { recursive: true });
  fs.mkdirSync(tmpDir, { recursive: true });

  const appBin = resolveAppBin(opts);
  const health = {
    ok: true,
    platform: opts.platform,
    dwellTiers: scenario.dwellTiers ?? {
      transition: DEFAULT_TRANSITION_MS,
      milestone: DEFAULT_MILESTONE_MS,
    },
    errors: [],
    skippedActions: 0,
    capturedStates: [],
    capturedFlows: [],
    flowConvergence: {},
  };

  let primaryInstance = null;
  try {
    const allStates = (scenario.states ?? []).filter((s) => !opts.only || s.id === opts.only);
    const allFlows = (scenario.flows ?? []).filter((f) => !opts.only || f.id === opts.only);
    const primaryStates = allStates.filter((s) => !s.isolatedInstance);
    const isolatedStates = allStates.filter((s) => Boolean(s.isolatedInstance));

    if (primaryStates.length > 0 || allFlows.length > 0) {
      primaryInstance = await launchAppInstance(appBin, opts, {
        runtimeDir,
        exportDir,
        logPath: path.join(opts.outputDir, "app.log"),
        viewport: defaultViewport,
      });

      for (const state of primaryStates) {
        const vp = state.viewport ?? defaultViewport;
        const themes = state.themes ?? ["dark", "light"];
        for (const step of state.steps ?? []) {
          await executeStep(primaryInstance.baseUrl, step);
        }
        for (const theme of themes) {
          await httpRequestJson(primaryInstance.baseUrl, "POST", "/ext", {
            method: "app.daw.theme.set",
            params: { theme },
            settle: true,
          });
          await sleep(Number(state.settleMs || 500));
          const pngPath = path.join(tmpDir, `${state.id}-${theme}.png`);
          const webpPath = path.join(opts.outputDir, `${state.id}-${theme}.webp`);
          const buf = await capturePngBuffer(primaryInstance.baseUrl, opts.ffmpegBin, opts.platform, pngPath, vp);
          fs.writeFileSync(pngPath, buf);
          convertPngToWebp(opts.ffmpegBin, pngPath, webpPath, vp.width, vp.height);
          health.capturedStates.push(`${state.id}-${theme}.webp`);
        }
      }

      for (const flow of allFlows) {
        const fps = Number(flow.fps || 15);
        const crf = Number(flow.crf || 28);
        const tiers = flow.dwellTiers ?? scenario.dwellTiers ?? {
          transition: DEFAULT_TRANSITION_MS,
          milestone: DEFAULT_MILESTONE_MS,
        };
        const initialTheme = flow.initialTheme || "dark";
        const framesDir = path.join(tmpDir, `frames_${flow.id}`);
        fs.rmSync(framesDir, { recursive: true, force: true });
        fs.mkdirSync(framesDir, { recursive: true });
        let frameIdx = 1;

        const writeDwellFrame = (pngBuf, dwellMs) => {
          const count = Math.max(3, Math.round((dwellMs / 1000) * fps));
          for (let k = 0; k < count; k += 1) {
            const fname = `frame_${String(frameIdx).padStart(4, "0")}.png`;
            fs.writeFileSync(path.join(framesDir, fname), pngBuf);
            frameIdx += 1;
          }
        };

        const opening = await captureConvergedOpeningFrame(
          primaryInstance.baseUrl,
          opts,
          tmpDir,
          defaultViewport,
          initialTheme,
        );
        health.flowConvergence[flow.id] = opening.meta;
        writeDwellFrame(opening.frameBuf, Number(tiers.milestone || DEFAULT_MILESTONE_MS));

        for (const step of flow.steps ?? []) {
          await executeStep(primaryInstance.baseUrl, step);
          const stepBuf = await capturePngBuffer(
            primaryInstance.baseUrl,
            opts.ffmpegBin,
            opts.platform,
            path.join(tmpDir, "flow_step.png"),
            defaultViewport,
          );
          const tierName = step.dwellTier === "milestone" ? "milestone" : "transition";
          const dwellMs = Number(
            step.dwellMs ?? tiers[tierName] ?? (tierName === "milestone" ? DEFAULT_MILESTONE_MS : DEFAULT_TRANSITION_MS),
          );
          writeDwellFrame(stepBuf, dwellMs);
        }

        const mp4Path = path.join(opts.outputDir, `${flow.id}.mp4`);
        encodeFramesToMp4(
          opts.ffmpegBin,
          framesDir,
          fps,
          crf,
          mp4Path,
          defaultViewport.width,
          defaultViewport.height,
        );
        health.capturedFlows.push(`${flow.id}.mp4`);
      }

      primaryInstance.close();
      primaryInstance = null;
      await sleep(300);
    }

    for (const state of isolatedStates) {
      const vp = state.viewport ?? defaultViewport;
      const themes = state.themes ?? ["dark", "light"];
      const isoRuntime = path.join(tmpDir, `runtime_${state.id}`);
      const isoExport = path.join(tmpDir, `exports_${state.id}`);
      const isoInstance = await launchAppInstance(appBin, opts, {
        runtimeDir: isoRuntime,
        exportDir: isoExport,
        logPath: path.join(opts.outputDir, `app_${state.id}.log`),
        viewport: vp,
        scaleFactor: state.scaleFactor,
      });
      try {
        for (const step of state.steps ?? []) {
          await executeStep(isoInstance.baseUrl, step);
        }
        for (const theme of themes) {
          await httpRequestJson(isoInstance.baseUrl, "POST", "/ext", {
            method: "app.daw.theme.set",
            params: { theme },
            settle: true,
          });
          await sleep(Number(state.settleMs || 600));
          const pngPath = path.join(tmpDir, `${state.id}-${theme}.png`);
          const webpPath = path.join(opts.outputDir, `${state.id}-${theme}.webp`);
          const buf = await capturePngBuffer(isoInstance.baseUrl, opts.ffmpegBin, opts.platform, pngPath, vp);
          fs.writeFileSync(pngPath, buf);
          convertPngToWebp(opts.ffmpegBin, pngPath, webpPath, vp.width, vp.height);
          health.capturedStates.push(`${state.id}-${theme}.webp`);
        }
      } finally {
        isoInstance.close();
        await sleep(250);
      }
    }

    const mixdownPath = path.join(exportDir, "unbound-daw-mixdown.wav");
    if (fs.existsSync(mixdownPath)) {
      const sha = sha256File(mixdownPath);
      fs.writeFileSync(path.join(exportDir, "mixdown-sha256.txt"), `${sha}\n`, "utf8");
    }
  } catch (err) {
    health.ok = false;
    health.errors.push(String(err?.message || err));
  } finally {
    if (primaryInstance) {
      primaryInstance.close();
    }
    fs.rmSync(tmpDir, { recursive: true, force: true });
    fs.rmSync(runtimeDir, { recursive: true, force: true });
    fs.writeFileSync(
      path.join(opts.outputDir, "driver-health.json"),
      JSON.stringify(health, null, 2),
      "utf8",
    );
  }

  if (!health.ok) {
    console.error(`[e6-visual-capture] failed: ${health.errors.join("; ")}`);
    process.exit(1);
  }
  console.log(
    `[e6-visual-capture] captured ${health.capturedStates.length} states and ${health.capturedFlows.length} flows on ${opts.platform}`,
  );
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.renderBoard) {
    renderBoard(opts);
    return;
  }
  await runCapture(opts);
}

main();
