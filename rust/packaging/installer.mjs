// Build an installer only from the files already validated by build-native.mjs.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
  copyFileSync,
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
  chmodSync,
} from 'node:fs'
import { basename, join } from 'node:path'

export function packageVersions(version) {
  const match = /^(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta|rc)\.([1-9]\d?))?$/.exec(version)
  if (!match) throw new Error('Unsupported installer version')
  const [, major, minor, patch, channel, number] = match
  const sequence = channel ? { alpha: 0, beta: 30, rc: 60 }[channel] + Number(number) : 99
  // MSI only compares three numeric fields. Keep prereleases below the stable version.
  if (+major > 255 || +minor > 255 || +patch > 654 || +number > 29)
    throw new Error('Version exceeds MSI limits')
  return {
    msi: [major, minor, 100 * Number(patch) + sequence].join('.'),
    deb: version.replace('-', '~'),
  }
}

function run(cmd, args, cwd) {
  execFileSync(cmd, args, { cwd, stdio: 'inherit', windowsHide: true })
}
function same(a, b) {
  if (!readFileSync(a).equals(readFileSync(b)))
    throw new Error('Package payload mismatch: ' + basename(a))
}
export function checksum(file) {
  const hash = createHash('sha256').update(readFileSync(file)).digest('hex')
  writeFileSync(file + '.sha256', hash + '  ' + basename(file) + '\n')
  console.log(basename(file), hash)
}

export function installer({ root, output, version, files, archive, sign, notarize }) {
  const work = mkdtempSync(join(root, 'target', 'pack-'))
  const pkg = join(output, archive)
  const versions = packageVersions(version)
  if (process.platform === 'win32') {
    if (process.arch !== 'x64') throw new Error('MSI requires Windows x64')
    const wx = join(root, 'target', 'wix', 'wix.exe')
    const asset = pkg + '.msi'
    run(
      wx,
      [
        'build',
        'packaging/windows.wxs',
        '-arch',
        'x64',
        '-d',
        'Source=' + output,
        '-d',
        'PackageVersion=' + versions.msi,
        '-d',
        'DisplayVersion=' + version,
        '-o',
        asset,
        '-pdb',
        join(work, 'installer.wixpdb'),
        '-intermediateFolder',
        join(work, 'obj'),
      ],
      root,
    )
    if (sign) signWindows(root, asset)
    const manifest = join(work, 'view.wxs')
    run(wx, ['msi', 'decompile', asset, '-x', join(work, 'extract'), '-o', manifest], root)
    const xml = readFileSync(manifest, 'utf8')
    for (const entry of [
      'Scope="perUser"',
      'Target="[INSTALLDIR]idle-master-desktop.exe"',
      'Directory="ProgramMenuFolder"',
      'Version="' + versions.msi + '"',
    ]) {
      if (!xml.includes(entry)) throw new Error('Missing MSI field: ' + entry)
    }
    const extracted = join(work, 'engine')
    mkdirSync(extracted)
    // Resolve each WiX File ID by its installed name, independently of archive ordering.
    const expected = new Map()
    for (const [element] of xml.matchAll(/<File\s+[^>]*>/g)) {
      const id = /\bId="(File\d+)"/.exec(element)?.[1]
      const name = /\bName="([^"]+)"/.exec(element)?.[1]
      if (!id || !files.includes(name) || expected.has(name)) throw new Error('Unexpected MSI file')
      expected.set(name, id)
    }
    for (const name of files) {
      if (!expected.has(name)) throw new Error('Missing MSI file: ' + name)
      const file = join(work, 'extract', 'File', expected.get(name))
      same(file, join(output, name))
      copyFileSync(file, join(extracted, name))
    }
    run(join(extracted, 'idle-master-cli.exe'), ['--help'], extracted)
    checksum(asset)
    return
  }
  if (process.platform === 'darwin') {
    const asset = pkg + '.dmg'
    const stage = join(work, 'image')
    const mount = join(work, 'mount')
    mkdirSync(stage)
    mkdirSync(mount)
    for (const name of files) cpSync(join(output, name), join(stage, name), { recursive: true })
    symlinkSync('/Applications', join(stage, 'Applications'))
    run('hdiutil', [
      'create',
      '-ov',
      '-format',
      'UDZO',
      '-volname',
      'Idle Master Rust',
      '-srcfolder',
      stage,
      asset,
    ])
    if (sign)
      run('codesign', ['--force', '--sign', process.env.IDLE_MAC_IDENTITY, '--timestamp', asset])
    if (notarize) {
      run('xcrun', [
        'notarytool',
        'submit',
        asset,
        '--keychain-profile',
        process.env.IDLE_NOTARY_PROFILE,
        '--wait',
      ])
      run('xcrun', ['stapler', 'staple', asset])
      run('xcrun', ['stapler', 'validate', asset])
    }
    run('hdiutil', ['verify', asset])
    run('hdiutil', ['attach', '-nobrowse', '-readonly', '-mountpoint', mount, asset])
    try {
      const app = join(mount, 'Idle Master.app')
      run('codesign', ['--verify', '--deep', app])
      for (const doc of files.slice(1)) same(join(mount, doc), join(output, doc))
      const dir = join(app, 'Contents', 'MacOS')
      for (const name of ['idle-master-desktop', 'idle-master-cli', 'libsteam_api.dylib'])
        same(join(dir, name), join(output, 'Idle Master.app', 'Contents', 'MacOS', name))
      run(join(dir, 'idle-master-cli'), ['--help'], dir)
    } finally {
      run('hdiutil', ['detach', mount])
    }
    checksum(asset)
    return
  }
  if (process.platform !== 'linux' || process.arch !== 'x64') throw new Error('DEB requires Linux x64')
  const asset = pkg + '.deb'
  const stage = join(work, 'deb')
  const binary = 'usr/lib/idle-master-rust'
  const docs = 'usr/share/doc/idle-master-rust'
  const launcher = 'usr/share/applications/idle-master-rust.desktop'
  const icon = 'usr/share/icons/hicolor/256x256/apps/idle-master-rust.png'
  for (const name of [
    'DEBIAN',
    binary,
    docs,
    'usr/share/applications',
    'usr/share/icons/hicolor/256x256/apps',
  ]) {
    mkdirSync(join(stage, name), { recursive: true })
  }
  const rel = files.map((file, i) => join(i < 3 ? binary : docs, file))
  for (const [i, name] of files.entries()) {
    copyFileSync(join(output, name), join(stage, rel[i]))
    chmodSync(join(stage, rel[i]), i < 2 ? 0o755 : 0o644)
  }
  copyFileSync(join(root, 'desktop/src-tauri/icons/icon.png'), join(stage, icon))
  copyFileSync(join(root, 'packaging/idle-master-rust.desktop'), join(stage, launcher))
  writeFileSync(
    join(stage, 'DEBIAN/control'),
    [
      'Package: idle-master-rust',
      'Version: ' + versions.deb,
      'Section: games',
      'Priority: optional',
      'Architecture: amd64',
      'Maintainer: Idle Master contributors <noreply@github.com>',
      'Depends: libc6 (>= 2.39), libgtk-3-0t64, libwebkit2gtk-4.1-0, libssl3t64, libdbus-1-3, libayatana-appindicator3-1, librsvg2-2',
      'Description: Steam trading card library and queue manager',
      '',
    ].join('\n'),
  )
  run('desktop-file-validate', [join(stage, launcher)])
  run('dpkg-deb', ['--root-owner-group', '--build', stage, asset])
  run('dpkg-deb', ['--info', asset])
  const extract = join(work, 'extract')
  run('dpkg-deb', ['--extract', asset, extract])
  for (const file of [...rel, launcher, icon]) same(join(stage, file), join(extract, file))
  run(join(extract, binary, 'idle-master-cli'), ['--help'], extract)
  checksum(asset)
}

export function signWindows(root, asset) {
  run('powershell.exe', [
    '-NoProfile',
    '-NonInteractive',
    '-File',
    join(root, 'packaging', 'sign-windows.ps1'),
    '-FilePath',
    asset,
  ])
}
