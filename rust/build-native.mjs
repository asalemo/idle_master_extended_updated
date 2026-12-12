import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, writeFileSync, readFileSync, mkdtempSync, statSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { installer, checksum, packageVersions, signWindows } from './packaging/installer.mjs'
import { notices } from './packaging/notices.mjs'
import { join, dirname } from 'node:path'

const root = dirname(fileURLToPath(import.meta.url))
const desktop = join(root, 'desktop')
const library = { win32: 'steam_api64.dll', linux: 'libsteam_api.so', darwin: 'libsteam_api.dylib' }[
  process.platform
]
if (!library) throw new Error('Unsupported operating system')
const suffix = process.platform === 'win32' ? '.exe' : ''
const { version, identifier } = JSON.parse(
  readFileSync(join(desktop, 'src-tauri/tauri.conf.json'), 'utf8'),
)
const release = process.argv.includes('--release')
const makeInstaller = process.argv.includes('--installer')
const sign = process.argv.includes('--sign')
const notarize = process.argv.includes('--notarize')
if ((makeInstaller || sign || notarize) && !release)
  throw new Error('Use --release to package the application')
if (
  sign &&
  (process.platform === 'win32'
    ? !process.env.IDLE_WINDOWS_THUMBPRINT
    : process.platform !== 'darwin' ||
      !process.env.IDLE_MAC_IDENTITY?.startsWith('Developer ID Application: '))
)
  throw new Error('An existing signing identity is required for this platform')
if (
  notarize &&
  (!sign || !makeInstaller || process.platform !== 'darwin' || !process.env.IDLE_NOTARY_PROFILE)
)
  throw new Error('Notarization requires an explicit signed DMG build and a keychain profile')
const output = join(root, 'target', release ? 'packaged' : 'native')
mkdirSync(output, { recursive: true })
function run(command, args, cwd = root) {
  execFileSync(command, args, { cwd, stdio: 'inherit', windowsHide: true })
}
function compile(cwd, name) {
  const messages = execFileSync(
    'cargo',
    [
      'build',
      '--locked',
      ...(release ? ['--release'] : []),
      '--message-format=json-render-diagnostics',
    ],
    {
      cwd,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'inherit'],
      maxBuffer: 32 * 1024 * 1024,
      windowsHide: true,
    },
  )
    .trim()
    .split(/\r?\n/)
    .map((line) => JSON.parse(line))
  const exe = messages.find((m) => m.executable && m.target.name === name)?.executable
  if (!exe) throw new Error('Missing binary ' + name)
  copyFileSync(exe, join(output, name + suffix))
  return messages
}
const cli = compile(root, 'idle-master-cli')
const native = cli.find(
  (m) => m.reason === 'build-script-executed' && m.package_id.includes('steamworks-sys'),
)
copyFileSync(join(native.out_dir, library), join(output, library))
run(join(output, 'idle-master-cli' + suffix), ['--help'], output)
for (const script of ['test-engine.mjs', 'test-recovery.mjs'])
  run(process.execPath, [script, join(output, 'idle-master-cli' + suffix)])
for (const args of [
  ...(process.argv.includes('--installed') ? [] : [['ci', '--no-fund', '--no-audit']]),
  ['run', 'check'],
  ['run', 'build'],
]) {
  if (process.platform === 'win32') run('cmd.exe', ['/d', '/c', 'npm', ...args], desktop)
  else run('npm', args, desktop)
}
compile(join(desktop, 'src-tauri'), 'idle-master-desktop')
if (release) {
  const files = [
    'idle-master-cli' + suffix,
    'idle-master-desktop' + suffix,
    library,
    'README.md',
    'LICENSE',
    'GUIDE.md',
    'BENCHMARK.md',
    'README.fr.md',
    'RELEASE.md',
  ]
  for (const name of files.slice(3)) copyFileSync(join(root, name), join(output, name))
  notices(root, join(output, 'THIRD-PARTY-NOTICES.txt'))
  files.push('THIRD-PARTY-NOTICES.txt')
  if (process.platform === 'win32' && sign) {
    for (const name of files.slice(0, 2)) signWindows(root, join(output, name))
  }
  const archive = '../IdleMaster-' + version + '-' + process.platform + '-' + process.arch
  if (process.platform === 'darwin') {
    // Keep the sidecar and Steamworks next to the executable for @loader_path.
    const app = 'Idle Master.app'
    const contents = join(output, app, 'Contents')
    const resources = join(contents, 'Resources')
    mkdirSync(resources, { recursive: true })
    copyFileSync(join(desktop, 'src-tauri/icons/icon.icns'), join(resources, 'icon.icns'))
    const bin = join(contents, 'MacOS')
    mkdirSync(bin, { recursive: true })
    for (const name of files.slice(0, 3)) copyFileSync(join(output, name), join(bin, name))
    writeFileSync(
      join(contents, 'Info.plist'),
      `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>idle-master-desktop</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundleName</key><string>Idle Master</string>
  <key>CFBundleIdentifier</key><string>${identifier}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version.split('-')[0]}</string>
  <key>CFBundleVersion</key><string>${packageVersions(version).msi}</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>\n`,
    )
    run('plutil', ['-lint', join(contents, 'Info.plist')])
    // CI uses an ad hoc signature. Distribution builds require an explicit identity.
    for (const file of [join(bin, library), join(bin, 'idle-master-cli'), join(output, app)])
      run(
        'codesign',
        sign
          ? [
              '--force',
              '--sign',
              process.env.IDLE_MAC_IDENTITY,
              '--timestamp',
              '--options',
              'runtime',
              file,
            ]
          : ['--force', '--sign', '-', '--timestamp=none', file],
      )
    run('codesign', ['--verify', '--deep', join(output, app)])
    run(join(bin, 'idle-master-cli'), ['--help'], bin)
    files.splice(0, 3, app)
  }
  if (process.platform === 'win32') {
    run(
      'powershell.exe',
      [
        '-NoProfile',
        '-NonInteractive',
        '-Command',
        `Compress-Archive -LiteralPath ${files.join(',')} -DestinationPath ${archive}.zip -Force`,
      ],
      output,
    )
  } else run('tar', ['-czf', archive + '.tar.gz', ...files], output)
  const extension = process.platform === 'win32' ? '.zip' : '.tar.gz'
  const asset = join(output, archive + extension)
  checksum(asset)
  if (process.argv.includes('--verify')) {
    // Test the extracted archive instead of relying on the build tree.
    const verify = mkdtempSync(join(root, 'target', 'verify-'))
    run('tar', ['-xf', asset, '-C', verify])
    const dir = process.platform === 'darwin' ? join(verify, 'Idle Master.app/Contents/MacOS') : verify
    for (const name of ['idle-master-desktop' + suffix, 'idle-master-cli' + suffix, library])
      if (
        !statSync(join(dir, name)).size ||
        !readFileSync(join(dir, name)).equals(
          readFileSync(
            join(
              output,
              ...(process.platform === 'darwin' ? ['Idle Master.app', 'Contents', 'MacOS'] : []),
              name,
            ),
          ),
        )
      )
        throw new Error('Binary mismatch: ' + name)
    for (const name of files.slice(process.platform === 'darwin' ? 1 : 3))
      if (!readFileSync(join(verify, name)).equals(readFileSync(join(output, name))))
        throw new Error('Mismatched ' + name)
    const binary = join(dir, 'idle-master-cli' + suffix)
    run(binary, ['--help'], dir)
    run(process.execPath, ['test-ui.mjs', binary], desktop)
  }
  if (makeInstaller) installer({ root, output, version, files, archive, sign, notarize })
  // The updater needs a single application bundle. Guides stay in the manual download.
  if (process.platform === 'darwin' && notarize && process.env.IDLE_UPDATE_PUBKEY?.trim()) {
    const payload = join(output, archive + '.app.tar.gz')
    run('tar', ['-czf', payload, 'Idle Master.app'], output)
    const extracted = mkdtempSync(join(root, 'target', 'update-'))
    run('tar', ['-xzf', payload, '-C', extracted])
    run('codesign', ['--verify', '--deep', join(extracted, 'Idle Master.app')])
    checksum(payload)
  }
}
console.log('Native build:', output)
