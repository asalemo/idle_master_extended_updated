// Assemble only the six named downloads after native tests have succeeded on all hosts.
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = dirname(dirname(fileURLToPath(import.meta.url)))
const { version } = JSON.parse(readFileSync(join(root, 'desktop/src-tauri/tauri.conf.json'), 'utf8'))
export const downloads = [
  'win32-x64.msi',
  'win32-x64.zip',
  'darwin-arm64.dmg',
  'darwin-arm64.tar.gz',
  'linux-x64.deb',
  'linux-x64.tar.gz',
].map((suffix) => 'IdleMaster-' + version + '-' + suffix)

const digest = (file) => createHash('sha256').update(readFileSync(file)).digest('hex')

export function assemble(source, destination) {
  const names = readdirSync(source, { withFileTypes: true })
  const allowed = new Set(downloads.flatMap((name) => [name, name + '.sha256']))
  if (names.length !== allowed.size || !names.every((f) => f.isFile() && allowed.has(f.name)))
    throw new Error('Expected exactly six packages and their checksums')
  const hashes = new Map()
  for (const name of downloads) {
    const file = join(source, name)
    const hash = digest(file)
    if (readFileSync(file + '.sha256', 'utf8').trim() !== hash + '  ' + name)
      throw new Error('Mismatched checksum for ' + name)
    hashes.set(name, hash)
  }
  mkdirSync(destination)
  for (const name of downloads) copyFileSync(join(source, name), join(destination, name))
  for (const name of ['GUIDE.md', 'RELEASE.md']) {
    const doc = join(root, name)
    copyFileSync(doc, join(destination, name))
    hashes.set(name, digest(doc))
  }
  const lines = []
  for (const [name, hash] of hashes) {
    if (digest(join(destination, name)) !== hash) throw new Error('Copy failed for ' + name)
    lines.push(hash + '  ' + name)
  }
  writeFileSync(join(destination, 'SHA256SUMS.txt'), lines.join('\n') + '\n')
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [source, destination] = process.argv.slice(2)
  if (!source || !destination)
    throw new Error('Usage: node packaging/assemble.mjs <artifacts> <new directory>')
  assemble(source, destination)
  console.log('Verified six packages for ' + version + ' and included two guides and SHA256SUMS.txt')
}
