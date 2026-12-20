#!/usr/bin/env node
// QuickToolbox Relay — 本地/自托管调试服务器（与 cloudflare-worker.mjs 同一套 API，内存 R2 模拟）
//
// 用途：无需 Cloudflare 账号即可在局域网/本机验证 QuickToolbox「远程中转」链路；
// 也可作为自托管中转站的参考实现（生产环境请置于 HTTPS 反向代理之后）。
//
// 运行：node relay/dev-server.mjs --port 17999 --key my-secret
// 说明：数据保存在内存中，进程退出即清空；单实例、无持久化，适合个人临时使用与自动化测试。

import http from "node:http";
import { Readable } from "node:stream";
import worker from "./cloudflare-worker.mjs";

class MemoryBucket {
  constructor() {
    this.map = new Map();
  }
  async put(key, value, options = {}) {
    let buf;
    if (value && typeof value.getReader === "function") {
      buf = Buffer.from(await new Response(value).arrayBuffer());
    } else if (Buffer.isBuffer(value)) {
      buf = Buffer.from(value);
    } else if (value instanceof Uint8Array) {
      buf = Buffer.from(value);
    } else if (value instanceof ArrayBuffer) {
      buf = Buffer.from(new Uint8Array(value));
    } else if (typeof value === "string") {
      buf = Buffer.from(value, "utf8");
    } else if (value && typeof value.arrayBuffer === "function") {
      buf = Buffer.from(await value.arrayBuffer());
    } else {
      throw new Error("unsupported body type");
    }
    this.map.set(String(key), { buf, httpMetadata: { ...(options.httpMetadata || {}) }, uploaded: Date.now() });
    return { key: String(key), size: buf.length };
  }
  async get(key) {
    const obj = this.map.get(String(key));
    if (!obj) return null;
    const copy = Buffer.from(obj.buf);
    return {
      key: String(key),
      size: copy.length,
      httpMetadata: { ...obj.httpMetadata },
      uploaded: new Date(obj.uploaded),
      body: new Response(copy).body,
      arrayBuffer: async () => copy.buffer.slice(copy.byteOffset, copy.byteOffset + copy.byteLength),
      text: async () => copy.toString("utf8"),
      json: async () => JSON.parse(copy.toString("utf8")),
    };
  }
  async delete(keys) {
    for (const k of Array.isArray(keys) ? keys : [keys]) this.map.delete(String(k));
  }
  async list(options = {}) {
    const prefix = options.prefix || "";
    const delimiter = options.delimiter || "";
    const limit = Math.min(1000, Math.max(1, Number(options.limit) || 1000));
    const offset = options.cursor ? Number(options.cursor) : 0;
    const keys = [...this.map.keys()].filter((k) => k.startsWith(prefix)).sort();
    const objects = [];
    const prefixes = new Set();
    for (const key of keys) {
      if (delimiter) {
        const rest = key.slice(prefix.length);
        const idx = rest.indexOf(delimiter);
        if (idx >= 0) {
          prefixes.add(prefix + rest.slice(0, idx + delimiter.length));
          continue;
        }
      }
      objects.push({ key, size: this.map.get(key).buf.length, uploaded: new Date(this.map.get(key).uploaded) });
    }
    const page = objects.slice(offset, offset + limit);
    const truncated = offset + limit < objects.length;
    return {
      objects: page,
      delimitedPrefixes: delimiter ? [...prefixes] : [],
      truncated,
      cursor: truncated ? String(offset + limit) : undefined,
    };
  }
}

async function nodeToWebRequest(req) {
  const host = req.headers.host || "127.0.0.1";
  const url = `http://${host}${req.url || "/"}`;
  const headers = new Headers();
  for (const [k, v] of Object.entries(req.headers)) {
    if (v === undefined) continue;
    headers.set(k, Array.isArray(v) ? v.join(", ") : String(v));
  }
  const method = (req.method || "GET").toUpperCase();
  if (method === "GET" || method === "HEAD") {
    return new Request(url, { method, headers });
  }
  const body = Readable.toWeb(req);
  return new Request(url, { method, headers, body, duplex: "half" });
}

async function sendWebResponse(res, webRes) {
  res.statusCode = webRes.status;
  webRes.headers.forEach((value, key) => res.setHeader(key, value));
  if (!webRes.body) {
    res.end();
    return;
  }
  const stream = Readable.fromWeb(webRes.body);
  await new Promise((resolve) => {
    stream.on("error", () => { try { res.destroy(); } catch {} resolve(); });
    res.on("close", resolve);
    stream.pipe(res);
    res.on("finish", resolve);
  });
}

export function createRelayServer(options = {}) {
  const bucket = options.bucket || new MemoryBucket();
  const env = { BUCKET: bucket, RELAY_KEY: options.relayKey || process.env.RELAY_KEY || "" };
  const server = http.createServer(async (req, res) => {
    try {
      const request = await nodeToWebRequest(req);
      const response = await worker.fetch(request, env, { waitUntil() {} });
      await sendWebResponse(res, response);
    } catch (e) {
      if (!res.headersSent) {
        res.statusCode = 500;
        res.setHeader("content-type", "application/json; charset=utf-8");
      }
      try { res.end(JSON.stringify({ error: { code: "DEV_SERVER_ERROR", message: String((e && e.message) || e) } })); } catch {}
    }
  });
  return { server, bucket, env };
}

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--port") out.port = Number(argv[++i]);
    else if (a === "--key") out.relayKey = argv[++i];
    else if (a === "--help" || a === "-h") out.help = true;
  }
  return out;
}

const isMain = process.argv[1] && import.meta.url === new URL(`file://${process.argv[1].replace(/\\/g, "/")}`).href;
if (isMain || process.argv[1]?.endsWith("dev-server.mjs")) {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) {
    console.log("Usage: node relay/dev-server.mjs [--port 17999] [--key RELAY_KEY]");
    process.exit(0);
  }
  const port = args.port || Number(process.env.PORT) || 17999;
  const { server, env } = createRelayServer({ relayKey: args.relayKey });
  server.listen(port, "127.0.0.1", () => {
    console.log(`[qt-relay] listening on http://127.0.0.1:${port}  relayKey=${env.RELAY_KEY ? "set" : "open"}`);
  });
}

export { MemoryBucket };