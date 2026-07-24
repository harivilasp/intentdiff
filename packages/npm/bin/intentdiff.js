#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const { existsSync, mkdirSync, readFileSync, rmSync } = require("node:fs");
const { get } = require("node:https");
const { dirname, join } = require("node:path");
const { homedir, tmpdir } = require("node:os");

const PACKAGE_ROOT = dirname(__dirname);
const PACKAGE_JSON = JSON.parse(readFileSync(join(PACKAGE_ROOT, "package.json"), "utf8"));
const NATIVE_VERSION = process.env.INTENTDIFF_VERSION || PACKAGE_JSON.intentdiff.nativeVersion;
const EXECUTABLE = process.platform === "win32" ? "intentdiff.exe" : "intentdiff";

function targetTriple() {
  const platform = process.platform;
  const arch = process.arch;
  if (platform === "darwin" && arch === "arm64") return "aarch64-apple-darwin";
  if (platform === "darwin" && arch === "x64") return "x86_64-apple-darwin";
  if (platform === "linux" && arch === "x64") return "x86_64-unknown-linux-gnu";
  if (platform === "win32" && arch === "x64") return "x86_64-pc-windows-msvc";
  return null;
}

function cacheDir() {
  if (process.env.XDG_CACHE_HOME) return join(process.env.XDG_CACHE_HOME, "intentdiff");
  if (process.platform === "win32" && process.env.LOCALAPPDATA) return join(process.env.LOCALAPPDATA, "intentdiff", "Cache");
  return join(homedir(), ".cache", "intentdiff");
}

function cachedBinary(target) {
  return join(cacheDir(), "bin", NATIVE_VERSION, target, EXECUTABLE);
}

function cargoBinary() {
  const cargoHome = process.env.CARGO_HOME || join(homedir(), ".cargo");
  return join(cargoHome, "bin", EXECUTABLE);
}

function releaseBase() {
  return `https://github.com/harivilasp/intentdiff/releases/download/v${NATIVE_VERSION}`;
}

function archiveName(target) {
  const extension = process.platform === "win32" ? "zip" : "tar.gz";
  return `intentdiff-v${NATIVE_VERSION}-${target}.${extension}`;
}

function request(url, redirects = 0) {
  return new Promise((resolve, reject) => {
    get(url, { headers: { "user-agent": "intentdiff-npm-installer" } }, (response) => {
      if (response.statusCode >= 300 && response.statusCode < 400 && response.headers.location) {
        if (redirects > 5) {
          reject(new Error(`too many redirects for ${url}`));
          response.resume();
          return;
        }
        resolve(request(new URL(response.headers.location, url).toString(), redirects + 1));
        response.resume();
        return;
      }
      if (response.statusCode !== 200) {
        reject(new Error(`${url} returned HTTP ${response.statusCode}`));
        response.resume();
        return;
      }
      const chunks = [];
      response.on("data", (chunk) => chunks.push(chunk));
      response.on("end", () => resolve(Buffer.concat(chunks)));
    }).on("error", reject);
  });
}

async function checksumFor(archive) {
  try {
    const checksums = (await request(`${releaseBase()}/checksums.txt`)).toString("utf8");
    for (const line of checksums.split(/\r?\n/)) {
      const [hash, name] = line.trim().split(/\s+/);
      if (name === archive && /^[a-f0-9]{64}$/i.test(hash)) return hash.toLowerCase();
    }
  } catch (_) {
    return null;
  }
  return null;
}

function verifyChecksum(buffer, expected, archive) {
  if (!expected) return;
  const actual = createHash("sha256").update(buffer).digest("hex");
  if (actual !== expected) {
    throw new Error(`checksum mismatch for ${archive}: expected ${expected}, got ${actual}`);
  }
}

function run(command, args, options = {}) {
  return spawnSync(command, args, { stdio: "inherit", ...options });
}

async function installReleaseBinary(target, destination) {
  const archive = archiveName(target);
  const url = `${releaseBase()}/${archive}`;
  const data = await request(url);
  verifyChecksum(data, await checksumFor(archive), archive);

  const tempRoot = join(tmpdir(), `intentdiff-${process.pid}-${Date.now()}`);
  const archivePath = join(tempRoot, archive);
  mkdirSync(tempRoot, { recursive: true });
  require("node:fs").writeFileSync(archivePath, data);
  try {
    if (archive.endsWith(".zip")) {
      const expanded = run("powershell", ["-NoProfile", "-Command", `Expand-Archive -LiteralPath '${archivePath.replace(/'/g, "''")}' -DestinationPath '${tempRoot.replace(/'/g, "''")}' -Force`]);
      if (expanded.status !== 0 || expanded.error) throw expanded.error || new Error("failed to extract zip archive");
    } else {
      const extracted = run("tar", ["-xzf", archivePath, "-C", tempRoot]);
      if (extracted.status !== 0 || extracted.error) throw extracted.error || new Error("failed to extract tar archive");
    }
    mkdirSync(dirname(destination), { recursive: true });
    const installed = join(tempRoot, EXECUTABLE);
    require("node:fs").copyFileSync(installed, destination);
    require("node:fs").chmodSync(destination, 0o755);
  } finally {
    rmSync(tempRoot, { recursive: true, force: true });
  }
}

async function ensureBinary() {
  if (process.env.INTENTDIFF_BINARY) return process.env.INTENTDIFF_BINARY;

  const target = targetTriple();
  if (target) {
    const binary = cachedBinary(target);
    if (existsSync(binary)) return binary;
    try {
      await installReleaseBinary(target, binary);
      return binary;
    } catch (error) {
      console.error(`intentdiff: native release install failed (${error.message}); falling back to Cargo.`);
    }
  }

  const cargo = cargoBinary();
  if (!existsSync(cargo)) {
    const install = run("cargo", ["install", "intentdiff", "--locked"]);
    if (install.error) {
      console.error("intentdiff npm package requires a GitHub release binary, Rust/Cargo, or INTENTDIFF_BINARY.");
      console.error(String(install.error.message || install.error));
      process.exit(127);
    }
    if (install.status !== 0) process.exit(install.status || 1);
  }
  return cargo;
}

ensureBinary()
  .then((binary) => {
    const result = run(binary, process.argv.slice(2));
    if (result.error) {
      console.error(String(result.error.message || result.error));
      process.exit(127);
    }
    process.exit(result.status || 0);
  })
  .catch((error) => {
    console.error(String(error.message || error));
    process.exit(127);
  });
