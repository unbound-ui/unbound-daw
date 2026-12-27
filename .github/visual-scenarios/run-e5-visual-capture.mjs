#!/usr/bin/env node
import { spawn, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const REPO_ROOT = process.cwd();
const DEFAULT_MANIFEST = path.join(REPO_ROOT, ".github", "visual-manifest.toml");
const DEFAULT_SCENARIO = path.join(REPO_ROOT, ".github", "visual-scenarios", "epoch5-workspace.json");
const DWELL_MS = 200;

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
  throw new Error(`unbound-daw binary not found; build it first with cargo build --bin unbound-daw`);
}

async function waitForControlPlane(runtimeDir, pid, timeoutMs = 25000) {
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

function convertPngToWebp(ffmpegBin, pngPath, webpPath) {
  const res = spawnSync(
    ffmpegBin,
    ["-y", "-loglevel", "error", "-i", pngPath, "-c:v", "libwebp", "-quality", "84", webpPath],
    { encoding: "utf8", timeout: 30000 },
  );
  if (res.status !== 0) {
    throw new Error(`ffmpeg webp encode failed: ${res.stderr || res.status}`);
  }
}

function encodeFramesToMp4(ffmpegBin, framesDir, fps, crf, mp4Path) {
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
      "pad=ceil(iw/2)*2:ceil(ih/2)*2",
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

async function capturePngBuffer(baseUrl, ffmpegBin, platform, fallbackPngPath) {
  try {
    const res = await httpRequestJson(baseUrl, "GET", "/screenshot", null, 25000);
    if (res && typeof res.base64 === "string" && res.base64.length > 64) {
      return Buffer.from(res.base64, "base64");
    }
  } catch {
    // fallback to display grab
  }
  const inputArgs =
    platform === "windows"
      ? ["-f", "gdigrab", "-i", "desktop"]
      : ["-f", "x11grab", "-video_size", "1280x800", "-i", process.env.DISPLAY || ":99"];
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

function sha256File(filePath) {
  const hash = crypto.createHash("sha256");
  hash.update(fs.readFileSync(filePath));
  return hash.digest("hex");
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
  const states = extractManifestEntries(toml, "states");
  const flows = extractManifestEntries(toml, "flows");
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
    "<!-- visual-board-id: epoch5-workspace -->",
    "",
    "# Epoch 5 视觉与声学验收看板",
    "",
    "<!-- SCENE_START:daw-e5-workspace -->",
    "## DAW 三轨合龙全功能工作区与声学闭环（Epoch 5）",
    "",
    `- **主干基线**：\`main\` @ \`${opts.mainSha || "HEAD"}\`${opts.prNumber ? `（Wave 2 PR #${opts.prNumber}）` : ""}`,
    `- **双平台确定性校验**：${shaMatch ? "逐字节一致（SHA-256 严格匹配）" : "待双平台比对"}`,
    `- **200ms 驻留帧录制**：已启用（MP4 关键状态切换均保留 200ms 驻留帧）`,
    "",
    "### 48kHz/16-bit WAV 权威声学门禁摘要",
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

  lines.push("", "### 静态视觉场景（由 `.github/visual-manifest.toml` 自动生成）", "");
  for (const st of states) {
    const keys =
      st.id === "timeline_audio_clip_waveform"
        ? [`${st.id}-dark.webp`, `${st.id}-light.webp`]
        : [`${st.id}-dark.webp`];
    for (const fileKey of keys) {
      const themeTag = fileKey.includes("-light") ? "light" : "dark";
      const winUrl = urls.windows?.[fileKey] || "";
      const linUrl = urls.linux?.[fileKey] || "";
      lines.push(`**${st.id} (${themeTag})**：${st.description}`, "");
      lines.push("| Windows | Linux |", "| :---: | :---: |");
      lines.push(
        `| ${winUrl ? `![${st.id} (${themeTag}) - Windows](${winUrl})` : "N/A"} | ${linUrl ? `![${st.id} (${themeTag}) - Linux](${linUrl})` : "N/A"} |`,
        "",
      );
    }
  }

  lines.push("### 动态交互录屏（MP4，含 200ms 驻留帧）", "");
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
  lines.push("<!-- SCENE_END:daw-e5-workspace -->");

  const output = `${lines.join("\n")}\n`;
  if (opts.outPath) {
    fs.writeFileSync(opts.outPath, output, "utf8");
  } else {
    process.stdout.write(output);
  }
}

async function runCapture(opts) {
  const scenario = JSON.parse(fs.readFileSync(opts.scenarioPath, "utf8"));
  const exportDir = path.join(opts.outputDir, "exports");
  const runtimeDir = path.join(opts.outputDir, ".ctl-runtime");
  const tmpDir = path.join(opts.outputDir, ".tmp");
  fs.mkdirSync(exportDir, { recursive: true });
  fs.mkdirSync(runtimeDir, { recursive: true });
  fs.mkdirSync(tmpDir, { recursive: true });

  const appBin = resolveAppBin(opts);
  const spawnEnv = {
    ...process.env,
    UNBOUND_RUNTIME_DIR: runtimeDir,
    UNBOUND_THEME: "dark",
  };
  if (opts.platform === "linux" && !spawnEnv.DISPLAY) {
    spawnEnv.DISPLAY = ":99";
  }

  const logPath = path.join(opts.outputDir, "app.log");
  const logFd = fs.openSync(logPath, "w");
  const child = spawn(
    appBin,
    ["--ctl", "--ctl-http", "--ctl-no-auth", "--export-dir", exportDir],
    {
      cwd: REPO_ROOT,
      env: spawnEnv,
      stdio: ["ignore", logFd, logFd],
    },
  );

  const health = {
    ok: true,
    platform: opts.platform,
    dwellMs: Number(scenario.dwellMs || DWELL_MS),
    errors: [],
    skippedActions: 0,
    capturedStates: [],
    capturedFlows: [],
  };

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

    const states = (scenario.states ?? []).filter((s) => !opts.only || s.id === opts.only);
    for (const state of states) {
      const themes = state.themes ?? ["dark"];
      for (const step of state.steps ?? []) {
        await executeStep(baseUrl, step);
      }
      for (const theme of themes) {
        await httpRequestJson(baseUrl, "POST", "/ext", {
          method: "app.daw.theme.set",
          params: { theme },
          settle: true,
        });
        await sleep(Number(state.settleMs || 400));
        const pngPath = path.join(tmpDir, `${state.id}-${theme}.png`);
        const webpPath = path.join(opts.outputDir, `${state.id}-${theme}.webp`);
        const buf = await capturePngBuffer(baseUrl, opts.ffmpegBin, opts.platform, pngPath);
        fs.writeFileSync(pngPath, buf);
        convertPngToWebp(opts.ffmpegBin, pngPath, webpPath);
        health.capturedStates.push(`${state.id}-${theme}.webp`);
      }
    }

    const flows = (scenario.flows ?? []).filter((f) => !opts.only || f.id === opts.only);
    for (const flow of flows) {
      const fps = Number(flow.fps || 15);
      const crf = Number(flow.crf || 28);
      const dwellMs = Number(flow.dwellMs || DWELL_MS);
      const dwellFrames = Math.max(3, Math.round((dwellMs / 1000) * fps));
      const framesDir = path.join(tmpDir, `frames_${flow.id}`);
      fs.rmSync(framesDir, { recursive: true, force: true });
      fs.mkdirSync(framesDir, { recursive: true });
      let frameIdx = 1;

      const writeDwellFrame = (pngBuf, count) => {
        for (let k = 0; k < count; k += 1) {
          const fname = `frame_${String(frameIdx).padStart(4, "0")}.png`;
          fs.writeFileSync(path.join(framesDir, fname), pngBuf);
          frameIdx += 1;
        }
      };

      const initBuf = await capturePngBuffer(
        baseUrl,
        opts.ffmpegBin,
        opts.platform,
        path.join(tmpDir, "flow_init.png"),
      );
      writeDwellFrame(initBuf, dwellFrames);

      for (const step of flow.steps ?? []) {
        await executeStep(baseUrl, step);
        const stepBuf = await capturePngBuffer(
          baseUrl,
          opts.ffmpegBin,
          opts.platform,
          path.join(tmpDir, "flow_step.png"),
        );
        writeDwellFrame(stepBuf, dwellFrames);
      }

      const mp4Path = path.join(opts.outputDir, `${flow.id}.mp4`);
      encodeFramesToMp4(opts.ffmpegBin, framesDir, fps, crf, mp4Path);
      health.capturedFlows.push(`${flow.id}.mp4`);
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
    fs.rmSync(tmpDir, { recursive: true, force: true });
    fs.rmSync(runtimeDir, { recursive: true, force: true });
    fs.writeFileSync(
      path.join(opts.outputDir, "driver-health.json"),
      JSON.stringify(health, null, 2),
      "utf8",
    );
  }

  if (!health.ok) {
    console.error(`[e5-visual-capture] failed: ${health.errors.join("; ")}`);
    process.exit(1);
  }
  console.log(
    `[e5-visual-capture] captured ${health.capturedStates.length} states and ${health.capturedFlows.length} flows on ${opts.platform}`,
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
