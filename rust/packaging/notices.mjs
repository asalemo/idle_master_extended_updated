import { execFileSync } from 'node:child_process'
import { dirname, join, relative, isAbsolute, resolve } from 'node:path'
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'

const read = (path) => readFileSync(path, 'utf8')
const metadata = (root, tool, args) =>
  execFileSync(tool, args, {
    cwd: root,
    windowsHide: true,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })

// List the locked build graph for the host. Include available bundled license texts once.
export function notices(root, destination) {
  const host = metadata(root, 'rustc', ['-vV']).match(/^host: (\S+)/m)?.[1]
  if (!host) throw new Error('Missing host triple')
  const records = new Map(),
    texts = new Map()
  function record(id, declaration, folder, extra) {
    if (records.has(id)) return
    const names = readdirSync(folder, { withFileTypes: true })
      .filter(
        (entry) =>
          entry.isFile() &&
          /^(?:licen[cs]e|copying|copyright|notice|unlicense)(?:[._-]|$)/i.test(entry.name),
      )
      .map((entry) => entry.name)
    if (extra && !names.includes(extra)) names.push(extra)
    for (const name of names.sort()) {
      const path = resolve(folder, name)
      const rel = relative(folder, path)
      if (isAbsolute(rel) || rel.startsWith('..')) continue
      const text = read(path).replaceAll('\r\n', '\n').trim()
      if (!text) continue
      if (!texts.has(text)) texts.set(text, [])
      texts.get(text).push(id)
    }
    records.set(id, declaration || 'See package license')
  }
  for (const manifest of ['Cargo.toml', 'desktop/src-tauri/Cargo.toml']) {
    const graph = JSON.parse(
      metadata(root, 'cargo', [
        'metadata',
        '--locked',
        '--offline',
        '--format-version',
        '1',
        '--filter-platform',
        host,
        '--manifest-path',
        manifest,
      ]),
    )
    for (const pkg of graph.packages)
      if (pkg.source)
        record(
          'Rust ' + pkg.name + ' ' + pkg.version,
          pkg.license,
          dirname(pkg.manifest_path),
          pkg.license_file,
        )
  }
  const packages = JSON.parse(read(join(root, 'desktop/package-lock.json'))).packages
  for (const [path, pkg] of Object.entries(packages)) {
    if (!path || pkg.dev || !path.startsWith('node_modules/')) continue
    const folder = join(root, 'desktop', path)
    const manifest = JSON.parse(read(join(folder, 'package.json')))
    record('npm ' + manifest.name + ' ' + manifest.version, manifest.license, folder)
  }
  const index = [...records].sort().map(([name, value]) => name + ' — ' + value)
  const sections = [...texts].map(([body, names]) => names.sort().join(', ') + '\n\n' + body)
  if (
    !index.some((row) => row.startsWith('Rust steamworks-sys ')) ||
    !index.some((row) => row.startsWith('npm svelte '))
  )
    throw new Error('Missing dependency graph')
  const header = [
    'Idle Master Rust — third-party notices',
    'This independent Rust rewrite was inspired by Idle Master Extended by Jonas Nilson and Idle Master by jshackles.',
    'https://github.com/jonas-med-ett-s/idle_master_extended',
    'https://github.com/jshackles/idle_master',
    'Steam and Steamworks are trademarks of Valve Corporation. The bundled Steamworks runtime is supplied by Valve under its own terms, separate from the Rust bindings.',
    'https://partner.steamgames.com/doc/sdk/api',
    'The following inventory includes build dependencies for ' +
      host +
      ' and production npm packages. Some are used only during compilation. Available license and notice files are grouped by identical text.',
  ].join('\n')
  writeFileSync(
    destination,
    [header, index.join('\n'), ...sections].join('\n\n------------------------\n\n') + '\n',
  )
  console.log('Dependency inventory:', records.size, 'packages and', texts.size, 'unique notices')
}
