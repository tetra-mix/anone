// Writes apps/desktop/public/licenses/software.txt: the license of each thing that the app is built with, as its author wrote it.
// Run it after a dependency has come or gone. It needs vendor/ambit, see ambit.mjs, because that has dependencies of its own.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const TARGETS = ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-pc-windows-msvc']
const IS_LICENSE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i

/** Where the texts come from that a package leaves out, by the page it names. Each is a file in scripts/licenses, as it is at that page. */
const AT_PAGE = {
  // Its page only names the license. This is the usual text, with the author from the package.
  'Eolu/enum-assoc': 'enum-assoc',
  'MOZGIII/rustls-cert-utils': 'rustls-cert-utils',
  'akhilles/crc-catalog': 'crc-catalog',
  'aclysma/profiling': 'profiling',
  'dropbox/rust-alloc-no-stdlib': 'rust-alloc-no-stdlib',
  'gfx-rs/rspirv': 'rspirv',
  'madsmtm/objc2': 'objc2',
  'n0-computer/iroh': 'iroh',
  'n0-computer/iroh-metrics': 'iroh-metrics',
  'n0-computer/n0-error': 'n0-error',
  'n0-computer/net-tools': 'net-tools',
  'rusticata/asn1-rs': 'asn1-rs',
  'servo/stylo': 'stylo',
  'utilityai/llama-cpp-rs': 'llama-cpp-rs',
  'wravery/webview2-rs': 'webview2-rs',
}
/** Their packages only have the license of the parts that they have from others. */
const PARTLY = new Set(['iroh'])
/** What ends up in the app and is no package of its own. */
const INSIDE = {
  'The Rust standard library  (MIT OR Apache-2.0)  https://github.com/rust-lang/rust': 'rust',
  'WebView2Loader, in webview2-com-sys  (BSD-3-Clause)  https://www.nuget.org/packages/Microsoft.Web.WebView2': 'webview2-loader',
  'Parts of llama.cpp, in llama-cpp-sys-2  (MIT)  https://github.com/ggml-org/llama.cpp': 'llama-cpp-parts',
}

/** What ends up in `name`, and not what only helps to build it. */
function crates(manifest, name, features = []) {
  const found = new Map()
  for (const target of TARGETS) {
    const args = ['metadata', '--format-version=1', '--locked', '--manifest-path', manifest, '--filter-platform', target, ...features]
    const { packages, resolve } = JSON.parse(execFileSync('cargo', args, { encoding: 'utf8', maxBuffer: 1 << 28 }))
    const nodes = new Map(resolve.nodes.map((node) => [node.id, node]))
    const byId = new Map(packages.map((one) => [one.id, one]))
    const todo = [packages.find((one) => one.name === name && !one.source).id]
    const seen = new Set(todo)
    for (let id = todo.pop(); id; id = todo.pop()) {
      const one = byId.get(id)
      if (one.source) found.set(`${one.name} ${one.version}`, { license: one.license, page: one.repository, folder: dirname(one.manifest_path) })
      for (const { pkg, dep_kinds } of nodes.get(id).deps) {
        if (seen.has(pkg) || !dep_kinds.some(({ kind }) => kind === null)) continue
        seen.add(pkg)
        todo.push(pkg)
      }
    }
  }
  return found
}

/** What ends up in the windows. The font has a file of its own. */
function packages(folder) {
  const found = new Map()
  const add = (from, name) => {
    const at = [join(from, 'node_modules', name), join(from, '..', name), join(from, '..', '..', name)].find((path) => existsSync(join(path, 'package.json')))
    if (!at) throw new Error(`${name} is not installed`)
    const path = execFileSync('realpath', [at], { encoding: 'utf8' }).trim()
    const { version, license, repository, dependencies = {} } = JSON.parse(readFileSync(join(path, 'package.json'), 'utf8'))
    if (found.has(`${name} ${version}`)) return
    found.set(`${name} ${version}`, { license, page: (repository?.url ?? repository)?.replace(/^git\+/, ''), folder: path })
    for (const next of Object.keys(dependencies)) add(path, next)
  }
  const { dependencies } = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'))
  for (const name of Object.keys(dependencies)) if (!/^@(anone|fontsource)\//.test(name)) add(folder, name)
  return found
}

const textOf = (file) => readFileSync(file, 'utf8').replaceAll('\r\n', '\n').replace(/[ \t]+$/gm, '').trim()
const stored = (name) => textOf(join(root, 'scripts/licenses', `${name}.txt`))

/** Also those further in: of what the package has copied from others. */
function textsIn(folder) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name)
    if (entry.isDirectory()) return /^(tests?|node_modules)$/.test(entry.name) ? [] : textsIn(path)
    return entry.isFile() && IS_LICENSE.test(entry.name) && !/\.(cmake|rs|[jt]s)$/.test(entry.name) ? [textOf(path)] : []
  })
}

const all = new Map([
  ...crates(join(root, 'Cargo.toml'), 'anone-desktop', ['--features', 'anone-desktop/llama,anone-desktop/custom-protocol']),
  ...crates(join(root, 'vendor/ambit/runtime/Cargo.toml'), 'ambit-native'),
  ...packages(join(root, 'apps/desktop')),
])
const users = new Map()
const add = (text, line) => users.set(text, [...(users.get(text) ?? []), line])
const without = []
for (const [name, { license, page, folder }] of [...all].sort(([a], [b]) => (a < b ? -1 : 1))) {
  const line = `${name}  (${license ?? 'see below'})${page ? `  ${page}` : ''}`
  const texts = new Set(textsIn(folder))
  const atPage = AT_PAGE[page?.match(/github\.com\/([^/]+\/[^/]+?)(\.git)?(\/|$)/)?.[1]]
  if (atPage && (!texts.size || PARTLY.has(atPage))) texts.add(stored(atPage))
  if (!texts.size) without.push(line)
  for (const text of texts) add(text, line)
}
if (without.length) throw new Error(`Put the license of each of these in scripts/licenses, and name it in AT_PAGE:\n${without.join('\n')}`)
for (const [line, name] of Object.entries(INSIDE)) add(stored(name), line)
add(textOf(join(root, 'vendor/ambit/LICENSE')), 'Ambit  (MIT)  https://github.com/tetra-mix/ambit-character-engine')

const LINE = '-'.repeat(80)
const parts = [...users].map(([text, names]) => `${names.join('\n')}\n\n${text}`)
const out = join(root, 'apps/desktop/public/licenses/software.txt')
const INTRO = `The software that anone is built with, and its licenses.

All of it is used as its authors published it. The source of each Rust crate, also of those under the Mozilla Public License 2.0, is at
https://crates.io/crates/NAME/VERSION`
writeFileSync(out, `${[INTRO, ...parts].join(`\n\n${LINE}\n\n`)}\n`)
console.log(`${all.size} in ${basename(out)}`)
