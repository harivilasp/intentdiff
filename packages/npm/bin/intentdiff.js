#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const { existsSync } = require("node:fs");
const { join } = require("node:path");
const { homedir } = require("node:os");

function candidateBinary() {
  if (process.env.INTENTDIFF_BINARY) {
    return process.env.INTENTDIFF_BINARY;
  }
  const cargoHome = process.env.CARGO_HOME || join(homedir(), ".cargo");
  const executable = process.platform === "win32" ? "intentdiff.exe" : "intentdiff";
  return join(cargoHome, "bin", executable);
}

function run(command, args) {
  return spawnSync(command, args, { stdio: "inherit" });
}

const binary = candidateBinary();
if (!existsSync(binary)) {
  const install = run("cargo", ["install", "intentdiff", "--locked"]);
  if (install.error) {
    console.error("intentdiff npm shim requires Rust/Cargo or INTENTDIFF_BINARY pointing at a native binary.");
    console.error(String(install.error.message || install.error));
    process.exit(127);
  }
  if (install.status !== 0) {
    process.exit(install.status || 1);
  }
}

const result = run(binary, process.argv.slice(2));
if (result.error) {
  console.error(String(result.error.message || result.error));
  process.exit(127);
}
process.exit(result.status || 0);
