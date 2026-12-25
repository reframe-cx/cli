#!/usr/bin/env node
"use strict"

const { spawnSync } = require("node:child_process")
const fs = require("node:fs")

function isMuslLinux() {
  if (process.platform !== "linux") return false
  try {
    const report =
      typeof process.report?.getReport === "function"
        ? process.report.getReport()
        : null
    const header = report && report.header
    if (header && header.glibcVersionRuntime) {
      return false
    }
    const sharedObjects = Array.isArray(report && report.sharedObjects)
      ? report.sharedObjects
      : []
    if (sharedObjects.some((so) => /libc\.musl|ld-musl/i.test(so))) {
      return true
    }
  } catch {
    // Fall through to filesystem check.
  }
  try {
    return fs.existsSync("/etc/alpine-release")
  } catch {
    return false
  }
}

function resolvePlatformPackage() {
  const { platform, arch } = process
  if (platform === "darwin" && arch === "arm64") {
    return { pkg: "@reframe-cx/cli-darwin-arm64", bin: "reframe" }
  }
  if (platform === "darwin" && arch === "x64") {
    return { pkg: "@reframe-cx/cli-darwin-x64", bin: "reframe" }
  }
  if (platform === "linux" && arch === "x64") {
    return {
      pkg: isMuslLinux()
        ? "@reframe-cx/cli-linux-x64-musl"
        : "@reframe-cx/cli-linux-x64-gnu",
      bin: "reframe",
    }
  }
  if (platform === "linux" && arch === "arm64") {
    return {
      pkg: isMuslLinux()
        ? "@reframe-cx/cli-linux-arm64-musl"
        : "@reframe-cx/cli-linux-arm64-gnu",
      bin: "reframe",
    }
  }
  if (platform === "win32" && arch === "x64") {
    return { pkg: "@reframe-cx/cli-win32-x64", bin: "reframe.exe" }
  }
  if (platform === "win32" && arch === "arm64") {
    return { pkg: "@reframe-cx/cli-win32-arm64", bin: "reframe.exe" }
  }
  return null
}

function findBinaryPath(target) {
  if (process.env.REFRAME_CLI_BINARY) {
    return process.env.REFRAME_CLI_BINARY
  }
  try {
    return require.resolve(`${target.pkg}/bin/${target.bin}`)
  } catch {
    return null
  }
}

const target = resolvePlatformPackage()
if (!target) {
  console.error(
    `Unsupported platform for @reframe-cx/cli: ${process.platform}/${process.arch}.\n` +
      `Install from source with: cargo install --git https://github.com/reframe-cx/cli`
  )
  process.exit(1)
}

const binPath = findBinaryPath(target)
if (!binPath) {
  console.error(
    `Missing native binary package ${target.pkg} for @reframe-cx/cli.\n` +
      `Try reinstalling without --omit=optional (e.g. \`npm install -g @reframe-cx/cli\`),\n` +
      `or install via Homebrew: \`brew install reframe-cx/tap/reframe\`.`
  )
  process.exit(1)
}

const result = spawnSync(binPath, process.argv.slice(2), {
  stdio: "inherit",
})

if (result.error) {
  console.error(`Failed to execute ${binPath}: ${result.error.message}`)
  process.exit(1)
}

if (result.signal) {
  process.kill(process.pid, result.signal)
}

process.exit(result.status ?? 1)
