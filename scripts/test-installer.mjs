import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import {
  existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
  rmdirSync, unlinkSync, writeFileSync,
} from "node:fs"
import { basename, join } from "node:path"
import { setTimeout as delay } from "node:timers/promises"

// Run the release installer sections with an isolated, unique HKCU key and local shortcuts.
// No desktop, Start Menu entry, or existing WizTree Diff installation is modified.
export async function testInstaller({ root, exe, version, compile, run }) {
  const tmp = join(root, ".tmp")
  mkdirSync(tmp, { recursive: true })
  const dir = mkdtempSync(join(tmp, "installer-"))
  const id = basename(dir)
  const registry = "HKCU\\Software\\WizTreeDiff-test-" + id
  const query = key => spawnSync("reg.exe", ["query", key, "/reg:64"], {
    windowsHide: true, encoding: "utf8",
  })
  assert.equal(query(registry).status, 1, "test registry key must be unused")

  const setup = join(dir, "WizTreeDiff-test.exe")
  const target = join(dir, "安装 目录")
  const installed = join(target, basename(exe))
  const uninstaller = join(target, "uninstall.exe")
  const marker = join(target, "keep.csv")
  const shortcuts = ["menu.lnk", "desktop.lnk"].map(file => join(target, file))
  compile(setup, ["/DTEST_ID=" + id, "/DTEST_DIR=" + target])

  try {
    // Install, then overwrite a previous application without touching a neighbouring file.
    run(setup, ["/S"])
    assert(readFileSync(installed).equals(readFileSync(exe)))
    assert(existsSync(uninstaller))
    writeFileSync(marker, "sentinel")
    writeFileSync(installed, "previous version")
    run(setup, ["/S"])
    assert(readFileSync(installed).equals(readFileSync(exe)))
    assert(shortcuts.every(existsSync))
    const info = query(registry + "\\Uninstall")
    assert.equal(info.status, 0)
    assert(info.stdout.includes(version))
    assert(info.stdout.includes("uninstall.exe"))
  } finally {
    if (existsSync(uninstaller)) {
      run(uninstaller, ["/S"])
      for (let i = 0; i < 100 && existsSync(uninstaller); i++) await delay(100)
    }
  }
  assert.equal(query(registry).status, 1, "uninstall must remove test registration")
  assert.deepEqual(readdirSync(target), ["keep.csv"])
  assert.equal(readFileSync(marker, "utf8"), "sentinel")
  unlinkSync(marker)
  rmdirSync(target)
  unlinkSync(setup)
  rmdirSync(dir)
  console.log("NSIS install, overwrite, registration, shortcuts and safe uninstall passed")
}
