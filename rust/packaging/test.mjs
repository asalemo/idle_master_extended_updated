import assert from 'node:assert/strict'
import { readFileSync, mkdtempSync, writeFileSync, readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { assemble, downloads } from './assemble.mjs'
import { checksum } from './installer.mjs'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { packageVersions } from './installer.mjs'

const read = (file) => readFileSync(new URL('../' + file, import.meta.url), 'utf8')
const { version } = JSON.parse(read('desktop/src-tauri/tauri.conf.json'))
for (const path of ['Cargo.toml', 'desktop/src-tauri/Cargo.toml']) {
  assert.equal(read(path).match(/^version = "([^"]+)"$/m)?.[1], version, path)
}
for (const path of ['desktop/src/App.svelte', 'GUIDE.md', 'README.md', 'README.fr.md', 'RELEASE.md']) {
  assert.ok(read(path).includes(version), path)
}
assert.deepEqual(packageVersions('2.0.0-rc.1'), { msi: '2.0.61', deb: '2.0.0~rc.1' })
assert.deepEqual(packageVersions('2.0.0-beta.2'), { msi: '2.0.32', deb: '2.0.0~beta.2' })
const stages = [
  '2.0.0-alpha.1',
  '2.0.0-alpha.29',
  '2.0.0-beta.1',
  '2.0.0-beta.2',
  '2.0.0-rc.1',
  '2.0.0',
  '2.0.1-alpha.1',
  '2.0.1',
]
const ranks = stages.map((v) => Number(packageVersions(v).msi.split('.')[2]))
assert.ok(ranks.every((v, i) => !i || v > ranks[i - 1]))
for (const v of [
  '2.0',
  '2.0.0-preview.1',
  '2.0.0-beta.0',
  '2.0.0-beta.30',
  '2.0.0+build',
  '256.0.0',
  '2.256.0',
  '2.0.655',
  '2.0.0/../',
]) {
  assert.throws(() => packageVersions(v))
}

// Prove that missing identities fail before compiling, opening a certificate store or submitting a file.
const build = fileURLToPath(new URL('../build-native.mjs', import.meta.url))
const env = {
  ...process.env,
  IDLE_WINDOWS_THUMBPRINT: '',
  IDLE_MAC_IDENTITY: '',
  IDLE_NOTARY_PROFILE: '',
}
for (const [args, reason] of [
  [['--installer'], /Use --release/],
  [['--release', '--sign'], /existing signing identity/],
  [['--release', '--notarize'], /Notarization requires/],
]) {
  const child = spawnSync(process.execPath, [build, ...args], {
    env,
    encoding: 'utf8',
    timeout: 8000,
    windowsHide: true,
  })
  assert.equal(child.status, 1)
  assert.match(child.stderr, reason)
}
console.log('Installer versions and missing signing identities checked')

const temp = mkdtempSync(join(tmpdir(), 'idle-master-fixture-'))
const output = join(temp, 'bundle')
try {
  assert.throws(() => assemble(temp, output), /six packages/)
  for (const name of downloads) {
    assert.ok(read('RELEASE.md').includes(name))
    const path = join(temp, name)
    writeFileSync(path, 'synthetic ' + name)
    checksum(path)
  }
  const changed = join(temp, downloads[0])
  writeFileSync(changed, 'bad payload')
  assert.throws(() => assemble(temp, output), /Mismatched checksum/)
  writeFileSync(changed, 'synthetic ' + downloads[0])
  assemble(temp, output)
  assert.equal(readdirSync(output).length, 9)
  assert.equal(readFileSync(join(output, 'SHA256SUMS.txt'), 'utf8').trim().split('\n').length, 8)
} finally {
  rmSync(temp, { recursive: true, force: true })
}
