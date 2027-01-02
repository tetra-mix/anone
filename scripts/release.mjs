// Puts together what goes on GitHub Releases. Run it on a Mac, with the apps for all systems at hand:
//   node scripts/release.mjs <folder with anone.app> <dmg> <setup.exe> <AppImage> <deb> [what is new]
// It needs the key for updates: TAURI_SIGNING_PRIVATE_KEY, or its file as TAURI_SIGNING_PRIVATE_KEY_PATH, and
// TAURI_SIGNING_PRIVATE_KEY_PASSWORD if it has one.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const [bundle, dmg, setup, image, deb, notes = ''] = process.argv.slice(2)
// Whoever has the app on a system that is left out would hear of no newer version.
if (!bundle || !dmg || !setup || !image?.endsWith('.AppImage') || !deb?.endsWith('.deb')) throw new Error('which files? See the top of this script')
const root = fileURLToPath(new URL('..', import.meta.url))
const { version, plugins } = JSON.parse(readFileSync(join(root, 'apps/desktop/src-tauri/tauri.conf.json'), 'utf8'))
if (!plugins.updater.pubkey) throw new Error('tauri.conf.json has no key for updates, so these apps could never change to a newer version')

const run = (program, args, env = {}) => execFileSync(program, args, { encoding: 'utf8', env: { ...process.env, ...env } })
const app = join(resolve(bundle), 'anone.app')
// With a broken seal macOS says that the app is damaged, and there is no way to open it all the same.
run('codesign', ['--verify', '--deep', '--strict', app])
const built = run('plutil', ['-extract', 'CFBundleShortVersionString', 'raw', join(app, 'Contents/Info.plist')]).trim()
if (built !== version) throw new Error(`the app is ${built}, and tauri.conf.json says ${version}`)
const chips = run('lipo', ['-archs', join(app, 'Contents/MacOS/anone-desktop')]).trim().split(' ')

const out = join(root, 'target/release-files')
rmSync(out, { recursive: true, force: true })
mkdirSync(out, { recursive: true })
copyFileSync(dmg, join(out, 'anone-mac.dmg'))
copyFileSync(setup, join(out, 'anone-windows-setup.exe'))
copyFileSync(image, join(out, 'anone-linux.AppImage'))
copyFileSync(deb, join(out, 'anone-linux.deb'))
// Without that, tar on a Mac adds files that break the seal.
run('tar', ['-czf', join(out, 'anone-mac.app.tar.gz'), '-C', resolve(bundle), 'anone.app'], { COPYFILE_DISABLE: '1' })

/** Which key it is, as the second line of a public key and of a signature says it. */
const keyOf = (text) => Buffer.from(Buffer.from(text, 'base64').toString().split('\n')[1], 'base64').toString('hex', 2, 10)

/** One of the files as the updater wants to know it. */
function signed(name) {
  run('pnpm', ['--dir', root, '--filter', '@anone/desktop', 'exec', 'tauri', 'signer', 'sign', join(out, name)])
  const signature = readFileSync(join(out, `${name}.sig`), 'utf8')
  rmSync(join(out, `${name}.sig`))
  if (keyOf(signature) !== keyOf(plugins.updater.pubkey)) throw new Error('this is not the key that the apps know, so none of them would take it')
  return { signature, url: `https://github.com/tetra-mix/anone/releases/download/v${version}/${name}` }
}
const mac = signed('anone-mac.app.tar.gz')
const platforms = Object.fromEntries(chips.map((chip) => [`darwin-${chip === 'arm64' ? 'aarch64' : chip}`, mac]))
platforms['windows-x86_64'] = signed('anone-windows-setup.exe')
// Each of the two changes only to one of its own kind.
platforms['linux-x86_64-appimage'] = signed('anone-linux.AppImage')
platforms['linux-x86_64-deb'] = signed('anone-linux.deb')
writeFileSync(join(out, 'latest.json'), `${JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms }, null, 2)}\n`)
console.log(`Version ${version} for ${Object.keys(platforms).join(', ')} is in ${out}. Put all of it into the release v${version}.`)
