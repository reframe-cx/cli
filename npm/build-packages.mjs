#!/usr/bin/env node
import fs from "node:fs"
import path from "node:path"
import { fileURLToPath } from "node:url"

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const cliRoot = path.resolve(__dirname, "..")

export const PLATFORMS = [
  {
    pkgName: "@reframe-cx/cli-darwin-arm64",
    dirName: "cli-darwin-arm64",
    target: "aarch64-apple-darwin",
    os: ["darwin"],
    cpu: ["arm64"],
    bin: "reframe",
  },
  {
    pkgName: "@reframe-cx/cli-darwin-x64",
    dirName: "cli-darwin-x64",
    target: "x86_64-apple-darwin",
    os: ["darwin"],
    cpu: ["x64"],
    bin: "reframe",
  },
  {
    pkgName: "@reframe-cx/cli-linux-x64-gnu",
    dirName: "cli-linux-x64-gnu",
    target: "x86_64-unknown-linux-gnu",
    os: ["linux"],
    cpu: ["x64"],
    libc: ["glibc"],
    bin: "reframe",
  },
  {
    pkgName: "@reframe-cx/cli-linux-arm64-gnu",
    dirName: "cli-linux-arm64-gnu",
    target: "aarch64-unknown-linux-gnu",
    os: ["linux"],
    cpu: ["arm64"],
    libc: ["glibc"],
    bin: "reframe",
  },
  {
    pkgName: "@reframe-cx/cli-linux-x64-musl",
    dirName: "cli-linux-x64-musl",
    target: "x86_64-unknown-linux-musl",
    os: ["linux"],
    cpu: ["x64"],
    libc: ["musl"],
    bin: "reframe",
  },
  {
    pkgName: "@reframe-cx/cli-linux-arm64-musl",
    dirName: "cli-linux-arm64-musl",
    target: "aarch64-unknown-linux-musl",
    os: ["linux"],
    cpu: ["arm64"],
    libc: ["musl"],
    bin: "reframe",
  },
  {
    pkgName: "@reframe-cx/cli-win32-x64",
    dirName: "cli-win32-x64",
    target: "x86_64-pc-windows-msvc",
    os: ["win32"],
    cpu: ["x64"],
    bin: "reframe.exe",
  },
  {
    pkgName: "@reframe-cx/cli-win32-arm64",
    dirName: "cli-win32-arm64",
    target: "aarch64-pc-windows-msvc",
    os: ["win32"],
    cpu: ["arm64"],
    bin: "reframe.exe",
  },
]

function parseArgs(argv) {
  const args = {}
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i]
    if (token.startsWith("--")) {
      const key = token.slice(2)
      const next = argv[i + 1]
      if (!next || next.startsWith("--")) {
        args[key] = true
      } else {
        args[key] = next
        i += 1
      }
    }
  }
  return args
}

function main() {
  const args = parseArgs(process.argv.slice(2))
  const version = String(args.version ?? "").replace(/^v/, "")
  const artifactsDir = args["artifacts-dir"]
  const outDir = args["out-dir"]
  const allowMissing = Boolean(args["allow-missing"])

  if (!version || !artifactsDir || !outDir) {
    console.error(
      "Usage: node build-packages.mjs --version <semver> --artifacts-dir <dir> --out-dir <dir> [--allow-missing]"
    )
    process.exit(1)
  }

  fs.mkdirSync(outDir, { recursive: true })
  const licensePath = path.join(cliRoot, "LICENSE")
  const readmePath = path.join(cliRoot, "README.md")

  const optionalDependencies = {}

  for (const platform of PLATFORMS) {
    const srcBin = path.join(artifactsDir, platform.target, platform.bin)
    if (!fs.existsSync(srcBin)) {
      if (allowMissing) {
        console.warn(`Skipping missing artifact: ${srcBin}`)
        continue
      }
      throw new Error(`Missing built binary for ${platform.target}: ${srcBin}`)
    }

    const pkgDir = path.join(outDir, platform.dirName)
    const binDir = path.join(pkgDir, "bin")
    fs.mkdirSync(binDir, { recursive: true })

    const dstBin = path.join(binDir, platform.bin)
    fs.copyFileSync(srcBin, dstBin)
    if (!platform.bin.endsWith(".exe")) {
      fs.chmodSync(dstBin, 0o755)
    }
    fs.copyFileSync(licensePath, path.join(pkgDir, "LICENSE"))

    const pkgJson = {
      name: platform.pkgName,
      version,
      description: `Prebuilt ${platform.target} binary for @reframe-cx/cli`,
      license: "MIT",
      homepage: "https://reframe.cx/developers/cli",
      repository: {
        type: "git",
        url: "https://github.com/reframe-cx/cli.git",
      },
      os: platform.os,
      cpu: platform.cpu,
      ...(platform.libc ? { libc: platform.libc } : {}),
      files: ["bin", "LICENSE"],
      publishConfig: {
        access: "public",
        provenance: true,
      },
    }

    fs.writeFileSync(
      path.join(pkgDir, "package.json"),
      `${JSON.stringify(pkgJson, null, 2)}\n`
    )
    optionalDependencies[platform.pkgName] = version
  }

  // Build meta-package @reframe-cx/cli
  const metaSrc = path.join(__dirname, "cli")
  const metaOut = path.join(outDir, "cli")
  fs.mkdirSync(path.join(metaOut, "bin"), { recursive: true })

  const templatePkg = JSON.parse(
    fs.readFileSync(path.join(metaSrc, "package.json"), "utf8")
  )
  templatePkg.version = version
  templatePkg.optionalDependencies = optionalDependencies

  fs.writeFileSync(
    path.join(metaOut, "package.json"),
    `${JSON.stringify(templatePkg, null, 2)}\n`
  )
  fs.copyFileSync(
    path.join(metaSrc, "bin", "reframe.js"),
    path.join(metaOut, "bin", "reframe.js")
  )
  fs.chmodSync(path.join(metaOut, "bin", "reframe.js"), 0o755)
  fs.copyFileSync(readmePath, path.join(metaOut, "README.md"))
  fs.copyFileSync(licensePath, path.join(metaOut, "LICENSE"))

  console.log(
    `Built npm packages in ${outDir} for v${version} (${Object.keys(optionalDependencies).length} platform packages + @reframe-cx/cli).`
  )
}

if (import.meta.url === `file://${process.argv[1]}`) {
  main()
}
