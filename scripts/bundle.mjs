import { spawnSync } from "node:child_process"
import { existsSync, mkdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"

const root = fileURLToPath(new URL("..", import.meta.url))
const config = JSON.parse(readFileSync(join(root, "package.json"), "utf8"))
const flags = { cwd: root, windowsHide: true, encoding: "utf8" }

function run(program, args, capture = false) {
  const result = spawnSync(program, args, { ...flags, stdio: capture ? "pipe" : "inherit" })
  if (result.error) throw result.error
  if (result.status !== 0) throw new Error(result.stderr || program + " failed (" + result.status + ")")
  return result.stdout
}

function compiler() {
  if (process.env.MAKENSIS) return process.env.MAKENSIS
  const where = spawnSync("where.exe", ["makensis.exe"], flags)
  if (where.status === 0) return where.stdout.trim().split(/\r?\n/)[0]
  const dirs = [process.env["ProgramFiles(x86)"], process.env.ProgramFiles, process.env.LOCALAPPDATA]
  // A developer migrating from 0.1 may already have a standalone NSIS compiler in the tools cache.
  if (process.env.LOCALAPPDATA) dirs.push(join(process.env.LOCALAPPDATA, "tauri"))
  const found = dirs.filter(Boolean).map(d => join(d, "NSIS", "makensis.exe")).find(existsSync)
  if (!found) throw new Error("请安装 NSIS 3 或设置 MAKENSIS 指向 makensis.exe。")
  return found
}

if (process.platform !== "win32") throw new Error("请在 Windows x64 上构建安装包。")
const metadata = JSON.parse(run("cargo", [
  "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1",
  "--manifest-path", "src-tauri/Cargo.toml",
], true))
const { name, version } = config
if (!metadata.packages.some(p => p.name === name && p.version === version)) {
  throw new Error("请同步 package.json 和 Cargo.toml 的应用名称与版本。")
}

const release = join(metadata.target_directory, "release")
const exe = join(release, name + ".exe")
const pe = readFileSync(exe)
if (pe.readUInt16LE(pe.readUInt32LE(0x3c) + 4) !== 0x8664) {
  throw new Error("安装包要求 x64 可执行文件。")
}
const makensis = compiler()
function compile(output, extra = []) {
  run(makensis, [
    "/V2", "/INPUTCHARSET", "UTF8", "/DVERSION=" + version,
    "/DINPUT=" + exe, "/DOUTPUT=" + output,
    "/DAPP_ICON=" + join(root, "src-tauri", "icons", "icon.ico"),
    "/DSIZE_KIB=" + Math.ceil(pe.length / 1024),
    ...extra, join(root, "scripts", "installer.nsi"),
  ])
  console.log(output)
}

if (process.argv.includes("--test")) {
  const { testInstaller } = await import("./test-installer.mjs")
  await testInstaller({ root, exe, version, compile, run })
} else {
  const out = join(release, "bundle", "nsis")
  mkdirSync(out, { recursive: true })
  compile(join(out, "WizTree Diff_" + version + "_x64-setup.exe"))
}
