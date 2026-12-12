// Generate native application icons from the same vector as the desktop header.
import { readFileSync, writeFileSync } from 'node:fs'
import { chromium } from 'playwright-core'

const mark = readFileSync(new URL('./src/Mark.svelte', import.meta.url), 'utf8')
const vector = mark.match(/<svg [^>]+>([\s\S]+?)<\/svg>/)[1]
const sizes = [16, 32, 48, 64, 128, 256, 512, 1024]
const images = new Map()
const browser = await chromium.launch({
  headless: true,
  channel: process.env.BROWSER_CHANNEL || 'msedge',
})
try {
  const page = await browser.newPage()
  for (const size of sizes) {
    await page.setContent(`<body style="margin:0"><svg width="${size}" height="${size}" viewBox="0 0 42 42">
      <rect x="1" y="1" width="40" height="40" rx="10" fill="#222337"/>
      <g transform="translate(3 4)">${vector}</g>
    </svg></body>`)
    images.set(size, await page.locator('svg').screenshot({ omitBackground: true }))
  }
} finally {
  await browser.close()
}

function save(ext, data) {
  writeFileSync(new URL('./src-tauri/icons/icon.' + ext, import.meta.url), data)
}
save('png', images.get(256))
const win = sizes.filter((s) => s <= 256)
const header = Buffer.alloc(6 + 16 * win.length)
header.writeUInt16LE(1, 2)
header.writeUInt16LE(win.length, 4)
let offset = header.length
win.forEach((s, i) => {
  const at = 6 + 16 * i
  header[at] = header[at + 1] = s % 256
  header.writeUInt16LE(1, at + 4)
  header.writeUInt16LE(32, at + 6)
  header.writeUInt32LE(images.get(s).length, at + 8)
  header.writeUInt32LE(offset, at + 12)
  offset += images.get(s).length
})
save('ico', Buffer.concat([header, ...win.map((s) => images.get(s))]))

function chunk(tag, bytes) {
  const prefix = Buffer.alloc(8)
  prefix.write(tag)
  prefix.writeUInt32BE(bytes.length + 8, 4)
  return Buffer.concat([prefix, bytes])
}
const mac = { 16: 'icp4', 32: 'icp5', 64: 'icp6', 128: 'ic07', 256: 'ic08', 512: 'ic09', 1024: 'ic10' }
save(
  'icns',
  chunk(
    'icns',
    Buffer.concat(Object.entries(mac).map(([size, id]) => chunk(id, images.get(Number(size))))),
  ),
)
