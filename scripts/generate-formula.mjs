#!/usr/bin/env node
import fs from "node:fs"
import path from "node:path"

function parseArgs(argv) {
  const args = {}
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i]
    if (token.startsWith("--")) {
      args[token.slice(2)] = argv[i + 1]
      i += 1
    }
  }
  return args
}

function parseChecksums(text) {
  const map = new Map()
  for (const line of text.split(/\r?\n/)) {
    const trimmed = line.trim()
    if (!trimmed) continue
    const match = trimmed.match(/^([a-fA-F0-9]{64})\s+\*?(.+)$/)
    if (match) {
      map.set(path.basename(match[2].trim()), match[1].toLowerCase())
    }
  }
  return map
}

function main() {
  const args = parseArgs(process.argv.slice(2))
  const version = String(args.version ?? "").replace(/^v/, "")
  const checksumsPath = args.checksums
  const repo = args.repo || "reframe-cx/cli"
  const outPath = args.out

  if (!version || !checksumsPath || !outPath) {
    console.error(
      "Usage: node generate-formula.mjs --version <semver> --checksums <SHA256SUMS.txt> --out <Formula/reframe.rb> [--repo reframe-cx/cli]"
    )
    process.exit(1)
  }

  const checksums = parseChecksums(fs.readFileSync(checksumsPath, "utf8"))
  const files = {
    darwinArm64: `reframe-v${version}-aarch64-apple-darwin.tar.gz`,
    darwinX64: `reframe-v${version}-x86_64-apple-darwin.tar.gz`,
    linuxArm64: `reframe-v${version}-aarch64-unknown-linux-gnu.tar.gz`,
    linuxX64: `reframe-v${version}-x86_64-unknown-linux-gnu.tar.gz`,
  }

  for (const [label, file] of Object.entries(files)) {
    if (!checksums.has(file)) {
      throw new Error(
        `Missing SHA-256 entry for ${label} (${file}) in ${checksumsPath}`
      )
    }
  }

  const base = `https://github.com/${repo}/releases/download/v${version}`

  const formula = `class Reframe < Formula
  desc "Official CLI for Reframe CX — script AI receptionist pricing, outbound calls, leads, messaging, webhooks, and MCP tools"
  homepage "https://reframe.cx/developers/cli"
  version "${version}"
  license "MIT"

  on_macos do
    on_arm do
      url "${base}/${files.darwinArm64}"
      sha256 "${checksums.get(files.darwinArm64)}"
    end
    on_intel do
      url "${base}/${files.darwinX64}"
      sha256 "${checksums.get(files.darwinX64)}"
    end
  end

  on_linux do
    on_arm do
      url "${base}/${files.linuxArm64}"
      sha256 "${checksums.get(files.linuxArm64)}"
    end
    on_intel do
      url "${base}/${files.linuxX64}"
      sha256 "${checksums.get(files.linuxX64)}"
    end
  end

  def install
    bin.install "reframe"
    bash_completion.install "completions/reframe.bash" => "reframe" if File.exist?("completions/reframe.bash")
    zsh_completion.install "completions/_reframe" if File.exist?("completions/_reframe")
    fish_completion.install "completions/reframe.fish" if File.exist?("completions/reframe.fish")
  end

  test do
    assert_match "reframe \#{version}", shell_output("\#{bin}/reframe --version")
  end
end
`

  fs.mkdirSync(path.dirname(outPath), { recursive: true })
  fs.writeFileSync(outPath, formula)
  console.log(`Generated Homebrew formula at ${outPath} for v${version}`)
}

main()
