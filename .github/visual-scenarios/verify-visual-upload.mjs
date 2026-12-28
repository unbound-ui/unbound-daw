import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { pathToFileURL } from "node:url";

const DEFAULT_REPO = "unbound-ui/unbound-daw";
const DEFAULT_CONCURRENCY = 4;
const DEFAULT_TIMEOUT_MS = 15000;
const DEFAULT_MAX_REDIRECTS = 5;
const GITHUB_API_HOSTS = new Set(["github.com", "api.github.com"]);

const ALLOWED_MEDIA_CONTENT_TYPES = new Set([
  "image/webp",
  "image/png",
  "video/mp4",
  "audio/wav",
  "audio/x-wav",
  "audio/wave",
]);

const ALLOWED_OCTET_EXTENSIONS = [".webp", ".png", ".mp4", ".wav"];

const ATTACHMENT_URL_RE =
  /https:\/\/github\.com\/user-attachments\/(?:assets\/[A-Za-z0-9-]+|files\/[0-9]+\/[^\s)"'<>]+)/g;

export function extractAttachmentUrls(markdownText) {
  if (typeof markdownText !== "string" || markdownText.length === 0) {
    return [];
  }
  const seen = new Set();
  const urls = [];
  for (const match of markdownText.matchAll(ATTACHMENT_URL_RE)) {
    const cleaned = match[0].replace(/[.,;:]+$/, "");
    if (!seen.has(cleaned)) {
      seen.add(cleaned);
      urls.push(cleaned);
    }
  }
  return urls;
}

function normalizeContentType(rawHeader) {
  if (typeof rawHeader !== "string") {
    return "";
  }
  return rawHeader.split(";")[0].trim().toLowerCase();
}

function hasAllowedMediaExtension(urlString, contentDisposition) {
  const candidates = [];
  try {
    const parsed = new URL(urlString);
    candidates.push(parsed.pathname.toLowerCase());
  } catch {
    candidates.push(String(urlString || "").toLowerCase());
  }
  if (typeof contentDisposition === "string" && contentDisposition.length > 0) {
    const filenameMatch =
      contentDisposition.match(/filename\*=UTF-8''([^;\s]+)/i) ||
      contentDisposition.match(/filename="?([^";\s]+)"?/i);
    if (filenameMatch?.[1]) {
      candidates.push(filenameMatch[1].toLowerCase());
    }
  }
  return candidates.some((candidate) =>
    ALLOWED_OCTET_EXTENSIONS.some((ext) => candidate.endsWith(ext)),
  );
}

function isAllowedContentType(contentType, originalUrl, finalUrl, contentDisposition) {
  if (!contentType) {
    return false;
  }
  if (ALLOWED_MEDIA_CONTENT_TYPES.has(contentType)) {
    return true;
  }
  if (contentType === "application/octet-stream") {
    return (
      hasAllowedMediaExtension(originalUrl, contentDisposition) ||
      hasAllowedMediaExtension(finalUrl, contentDisposition)
    );
  }
  return false;
}

function parsePositiveInt(raw) {
  if (typeof raw !== "string" || !/^\d+$/.test(raw.trim())) {
    return null;
  }
  const value = Number(raw.trim());
  return Number.isSafeInteger(value) && value > 0 ? value : null;
}

function parseContentRangeTotal(raw) {
  if (typeof raw !== "string") {
    return null;
  }
  const match = raw.trim().match(/^bytes\s+\d+-\d+\/(\d+)$/i);
  if (!match) {
    return null;
  }
  return parsePositiveInt(match[1]);
}

function buildRequestHeaders(targetUrl, token, extraHeaders = {}) {
  const headers = {
    "User-Agent": "unbound-daw-visual-upload-verifier",
    ...extraHeaders,
  };
  if (token) {
    try {
      const host = new URL(targetUrl).hostname.toLowerCase();
      if (GITHUB_API_HOSTS.has(host)) {
        headers.Authorization = `Bearer ${token}`;
      }
    } catch {
      return headers;
    }
  }
  return headers;
}

async function fetchWithControlledRedirects(url, { method, extraHeaders, token, fetchImpl, timeoutMs, maxRedirects }) {
  let currentUrl = url;
  for (let hop = 0; hop <= maxRedirects; hop += 1) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    let response;
    try {
      response = await fetchImpl(currentUrl, {
        method,
        headers: buildRequestHeaders(currentUrl, token, extraHeaders),
        redirect: "manual",
        signal: controller.signal,
      });
    } finally {
      clearTimeout(timer);
    }

    if (response.status >= 300 && response.status < 400) {
      const location = response.headers.get("location");
      await response.body?.cancel?.().catch(() => {});
      if (!location) {
        return { response, finalUrl: currentUrl, redirectError: `HTTP ${response.status} without Location header` };
      }
      if (hop === maxRedirects) {
        return { response, finalUrl: currentUrl, redirectError: `exceeded max redirects (${maxRedirects})` };
      }
      currentUrl = new URL(location, currentUrl).toString();
      continue;
    }

    return { response, finalUrl: currentUrl, redirectError: null };
  }
  return { response: null, finalUrl: currentUrl, redirectError: `exceeded max redirects (${maxRedirects})` };
}

export async function probeAttachmentUrl(url, options = {}) {
  const fetchImpl = options.fetchImpl || globalThis.fetch;
  const token = options.token ?? process.env.GITHUB_TOKEN ?? process.env.GH_TOKEN ?? "";
  const timeoutMs = Number(options.timeoutMs) > 0 ? Number(options.timeoutMs) : DEFAULT_TIMEOUT_MS;
  const maxRedirects = Number.isInteger(options.maxRedirects) ? options.maxRedirects : DEFAULT_MAX_REDIRECTS;

  let headAttempt;
  try {
    headAttempt = await fetchWithControlledRedirects(url, {
      method: "HEAD",
      extraHeaders: {},
      token,
      fetchImpl,
      timeoutMs,
      maxRedirects,
    });
  } catch (err) {
    return {
      url,
      finalUrl: url,
      ok: false,
      status: 0,
      method: "HEAD",
      contentType: "",
      contentLength: null,
      error: `HEAD request failed: ${err instanceof Error ? err.message : String(err)}`,
    };
  }

  if (headAttempt.redirectError) {
    return {
      url,
      finalUrl: headAttempt.finalUrl,
      ok: false,
      status: headAttempt.response?.status ?? 0,
      method: "HEAD",
      contentType: "",
      contentLength: null,
      error: headAttempt.redirectError,
    };
  }

  const headRes = headAttempt.response;
  const headStatus = headRes.status;
  const headContentType = normalizeContentType(headRes.headers.get("content-type"));
  const headContentLength = parsePositiveInt(headRes.headers.get("content-length"));
  const headContentDisposition = headRes.headers.get("content-disposition") || "";
  await headRes.body?.cancel?.().catch(() => {});

  const shouldFallbackToGet =
    headStatus === 403 ||
    headStatus === 405 ||
    headStatus === 501 ||
    (headStatus === 200 && headContentLength === null && headRes.headers.get("content-length") === null);

  if (!shouldFallbackToGet) {
    const errors = [];
    if (headStatus !== 200) {
      errors.push(`expected HTTP 200, got ${headStatus}`);
    }
    if (!isAllowedContentType(headContentType, url, headAttempt.finalUrl, headContentDisposition)) {
      errors.push(`disallowed Content-Type '${headContentType || "(missing)"}'`);
    }
    if (headContentLength === null) {
      errors.push(`invalid or zero Content-Length '${headRes.headers.get("content-length") ?? "(missing)"}'`);
    }
    return {
      url,
      finalUrl: headAttempt.finalUrl,
      ok: errors.length === 0,
      status: headStatus,
      method: "HEAD",
      contentType: headContentType,
      contentLength: headContentLength,
      error: errors.length > 0 ? errors.join("; ") : null,
    };
  }

  let getAttempt;
  try {
    getAttempt = await fetchWithControlledRedirects(url, {
      method: "GET",
      extraHeaders: { Range: "bytes=0-0" },
      token,
      fetchImpl,
      timeoutMs,
      maxRedirects,
    });
  } catch (err) {
    return {
      url,
      finalUrl: url,
      ok: false,
      status: 0,
      method: "GET",
      contentType: "",
      contentLength: null,
      error: `GET Range fallback failed: ${err instanceof Error ? err.message : String(err)}`,
    };
  }

  if (getAttempt.redirectError) {
    return {
      url,
      finalUrl: getAttempt.finalUrl,
      ok: false,
      status: getAttempt.response?.status ?? 0,
      method: "GET",
      contentType: "",
      contentLength: null,
      error: getAttempt.redirectError,
    };
  }

  const getRes = getAttempt.response;
  const getStatus = getRes.status;
  const getContentType = normalizeContentType(getRes.headers.get("content-type"));
  const getContentDisposition = getRes.headers.get("content-disposition") || "";
  let resolvedLength =
    parseContentRangeTotal(getRes.headers.get("content-range")) ??
    parsePositiveInt(getRes.headers.get("content-length"));

  if (resolvedLength === null && (getStatus === 200 || getStatus === 206)) {
    const rawHeader = getRes.headers.get("content-length");
    if (rawHeader !== "0") {
      try {
        const buf = await getRes.arrayBuffer();
        if (buf.byteLength > 0) {
          resolvedLength = buf.byteLength;
        }
      } catch {
        resolvedLength = null;
      }
    } else {
      await getRes.body?.cancel?.().catch(() => {});
    }
  } else {
    await getRes.body?.cancel?.().catch(() => {});
  }

  const errors = [];
  if (getStatus !== 200 && getStatus !== 206) {
    errors.push(`expected HTTP 200/206 on GET fallback, got ${getStatus}`);
  }
  if (!isAllowedContentType(getContentType, url, getAttempt.finalUrl, getContentDisposition)) {
    errors.push(`disallowed Content-Type '${getContentType || "(missing)"}'`);
  }
  if (resolvedLength === null) {
    errors.push("invalid or zero Content-Length / Content-Range");
  }
  return {
    url,
    finalUrl: getAttempt.finalUrl,
    ok: errors.length === 0,
    status: getStatus,
    method: "GET",
    contentType: getContentType,
    contentLength: resolvedLength,
    error: errors.length > 0 ? errors.join("; ") : null,
  };
}

export async function verifyUploadedUrls(urls, options = {}) {
  const uniqueUrls = [...new Set((Array.isArray(urls) ? urls : []).filter((u) => typeof u === "string" && u.trim()))];
  const concurrency = Math.max(1, Number(options.concurrency) || DEFAULT_CONCURRENCY);
  const results = new Array(uniqueUrls.length);
  let cursor = 0;

  async function worker() {
    while (cursor < uniqueUrls.length) {
      const idx = cursor;
      cursor += 1;
      results[idx] = await probeAttachmentUrl(uniqueUrls[idx], options);
    }
  }

  const workers = [];
  const workerCount = Math.min(concurrency, uniqueUrls.length);
  for (let i = 0; i < workerCount; i += 1) {
    workers.push(worker());
  }
  await Promise.all(workers);

  const errors = results.filter((r) => !r.ok).map((r) => `${r.url}: ${r.error}`);
  return {
    ok: errors.length === 0,
    results,
    errors,
  };
}

export async function fetchIssueAttachmentUrls({
  repo = DEFAULT_REPO,
  issueNumber,
  token = process.env.GITHUB_TOKEN || process.env.GH_TOKEN || "",
  fetchImpl = globalThis.fetch,
  timeoutMs = DEFAULT_TIMEOUT_MS,
}) {
  const headers = {
    Accept: "application/vnd.github+json",
    "User-Agent": "unbound-daw-visual-upload-verifier",
  };
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }

  async function getJson(apiPath) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
      const res = await fetchImpl(`https://api.github.com${apiPath}`, {
        method: "GET",
        headers,
        signal: controller.signal,
      });
      if (!res.ok) {
        throw new Error(`GitHub API ${apiPath} returned HTTP ${res.status}`);
      }
      return await res.json();
    } finally {
      clearTimeout(timer);
    }
  }

  const issue = await getJson(`/repos/${repo}/issues/${issueNumber}`);
  const texts = [String(issue?.body || "")];
  for (let page = 1; page <= 10; page += 1) {
    const comments = await getJson(`/repos/${repo}/issues/${issueNumber}/comments?per_page=100&page=${page}`);
    if (!Array.isArray(comments) || comments.length === 0) {
      break;
    }
    for (const item of comments) {
      texts.push(String(item?.body || ""));
    }
    if (comments.length < 100) {
      break;
    }
  }
  return extractAttachmentUrls(texts.join("\n"));
}

async function runSelfTest() {
  const extracted = extractAttachmentUrls(
    [
      "![shot](https://github.com/user-attachments/assets/03d4bfd0-b6a0-49bd-974d-3340a29ffc17)",
      "duplicate: https://github.com/user-attachments/assets/03d4bfd0-b6a0-49bd-974d-3340a29ffc17",
      "file: https://github.com/user-attachments/files/123456/unbound-daw-mixdown.wav)",
      "ignore: https://example.com/not-attachment.png",
    ].join("\n"),
  );
  if (extracted.length !== 2) {
    throw new Error(`expected 2 extracted attachment URLs, got ${extracted.length}`);
  }

  let leakedAuthOnLocalhost = false;
  const server = http.createServer((req, res) => {
    if (req.headers.authorization) {
      leakedAuthOnLocalhost = true;
    }
    const urlPath = req.url || "/";
    if (urlPath === "/ok.webp") {
      res.writeHead(200, { "Content-Type": "image/webp", "Content-Length": "2048" });
      res.end(req.method === "HEAD" ? undefined : Buffer.alloc(2048, 0x52));
      return;
    }
    if (urlPath === "/ok.mp4") {
      res.writeHead(200, { "Content-Type": "video/mp4", "Content-Length": "65536" });
      res.end(req.method === "HEAD" ? undefined : Buffer.alloc(16, 0x66));
      return;
    }
    if (urlPath === "/ok.wav") {
      res.writeHead(200, { "Content-Type": "audio/wav", "Content-Length": "4096" });
      res.end(req.method === "HEAD" ? undefined : Buffer.alloc(16, 0x57));
      return;
    }
    if (urlPath === "/octet-ok.webp") {
      res.writeHead(200, { "Content-Type": "application/octet-stream", "Content-Length": "512" });
      res.end(req.method === "HEAD" ? undefined : Buffer.alloc(16, 0x52));
      return;
    }
    if (urlPath === "/octet-bad") {
      res.writeHead(200, { "Content-Type": "application/octet-stream", "Content-Length": "512" });
      res.end(req.method === "HEAD" ? undefined : Buffer.alloc(16, 0x52));
      return;
    }
    if (urlPath === "/redirect") {
      res.writeHead(302, { Location: "/ok.webp" });
      res.end();
      return;
    }
    if (urlPath === "/head-405") {
      if (req.method === "HEAD") {
        res.writeHead(405, { Allow: "GET" });
        res.end();
        return;
      }
      if (req.headers.range === "bytes=0-0") {
        res.writeHead(206, {
          "Content-Type": "image/png",
          "Content-Range": "bytes 0-0/1024",
          "Content-Length": "1",
        });
        res.end(Buffer.from([0x89]));
        return;
      }
      res.writeHead(200, { "Content-Type": "image/png", "Content-Length": "1024" });
      res.end(Buffer.alloc(1024, 0x89));
      return;
    }
    if (urlPath === "/s3-head-403") {
      if (req.method === "HEAD") {
        res.writeHead(403, { "Content-Type": "application/xml" });
        res.end();
        return;
      }
      if (req.headers.range === "bytes=0-0") {
        res.writeHead(206, {
          "Content-Type": "image/webp",
          "Content-Range": "bytes 0-0/38200",
          "Content-Length": "1",
        });
        res.end(Buffer.from([0x52]));
        return;
      }
      res.writeHead(200, { "Content-Type": "image/webp", "Content-Length": "38200" });
      res.end(Buffer.alloc(32, 0x52));
      return;
    }
    if (urlPath === "/forbidden") {
      res.writeHead(403, { "Content-Type": "application/xml", "Content-Length": "16" });
      res.end("<Error/>");
      return;
    }
    if (urlPath === "/not-found") {
      res.writeHead(404, { "Content-Type": "text/plain", "Content-Length": "9" });
      res.end("not found");
      return;
    }
    if (urlPath === "/server-error") {
      res.writeHead(500, { "Content-Type": "text/plain", "Content-Length": "5" });
      res.end("error");
      return;
    }
    if (urlPath === "/html-login") {
      res.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Content-Length": "128" });
      res.end("<html><body>Sign in</body></html>");
      return;
    }
    if (urlPath === "/empty.webp") {
      res.writeHead(200, { "Content-Type": "image/webp", "Content-Length": "0" });
      res.end();
      return;
    }
    res.writeHead(404);
    res.end();
  });

  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  const baseUrl = `http://127.0.0.1:${address.port}`;

  try {
    const passCheck = await verifyUploadedUrls(
      [
        `${baseUrl}/ok.webp`,
        `${baseUrl}/ok.mp4`,
        `${baseUrl}/ok.wav`,
        `${baseUrl}/octet-ok.webp`,
        `${baseUrl}/redirect`,
        `${baseUrl}/head-405`,
        `${baseUrl}/s3-head-403`,
      ],
      { token: "secret-test-token", concurrency: 3 },
    );
    if (!passCheck.ok) {
      throw new Error(`expected valid URLs to pass, got: ${passCheck.errors.join("; ")}`);
    }
    if (leakedAuthOnLocalhost) {
      throw new Error("Authorization header must not be sent to non-GitHub hosts");
    }

    const failCases = [
      { path: "/forbidden", expectSubstring: "403" },
      { path: "/not-found", expectSubstring: "404" },
      { path: "/server-error", expectSubstring: "500" },
      { path: "/html-login", expectSubstring: "text/html" },
      { path: "/empty.webp", expectSubstring: "Content-Length" },
      { path: "/octet-bad", expectSubstring: "application/octet-stream" },
    ];
    for (const tc of failCases) {
      const res = await probeAttachmentUrl(`${baseUrl}${tc.path}`);
      if (res.ok) {
        throw new Error(`expected ${tc.path} to fail probe`);
      }
      if (!String(res.error || "").includes(tc.expectSubstring)) {
        throw new Error(`expected ${tc.path} error to mention '${tc.expectSubstring}', got '${res.error}'`);
      }
    }
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }

  console.log("visual upload verifier self-test passed (200/302/403-S3-Range/405-Range/403/404/500/HTML/0-byte)");
}

async function main() {
  const args = process.argv.slice(2);
  if (args.includes("--self-test")) {
    await runSelfTest();
    return;
  }

  const urls = [];
  let repo = DEFAULT_REPO;
  let issueNumber = null;
  let concurrency = DEFAULT_CONCURRENCY;

  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "--url" && args[i + 1]) {
      urls.push(args[i + 1]);
      i += 1;
    } else if (arg === "--markdown-file" && args[i + 1]) {
      const md = fs.readFileSync(args[i + 1], "utf8");
      urls.push(...extractAttachmentUrls(md));
      i += 1;
    } else if (arg === "--repo" && args[i + 1]) {
      repo = args[i + 1];
      i += 1;
    } else if (arg === "--issue" && args[i + 1]) {
      issueNumber = Number(args[i + 1]);
      i += 1;
    } else if (arg === "--concurrency" && args[i + 1]) {
      concurrency = Number(args[i + 1]) || DEFAULT_CONCURRENCY;
      i += 1;
    }
  }

  if (Number.isInteger(issueNumber) && issueNumber > 0) {
    const issueUrls = await fetchIssueAttachmentUrls({ repo, issueNumber });
    urls.push(...issueUrls);
  }

  if (urls.length === 0) {
    console.error("[visual-upload] no attachment URLs provided or discovered");
    process.exit(1);
  }

  const report = await verifyUploadedUrls(urls, { concurrency });
  if (!report.ok) {
    for (const err of report.errors) {
      console.error(`[visual-upload] ${err}`);
    }
    process.exit(1);
  }
  console.log(`[visual-upload] verified ${report.results.length} attachment URL(s) with HTTP 200`);
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (isMain) {
  main().catch((err) => {
    console.error(`[visual-upload] ${err instanceof Error ? err.message : String(err)}`);
    process.exit(1);
  });
}
