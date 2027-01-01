// Writes apps/desktop/public/licenses/software.txt: the license of each thing that the app is built with, as its author wrote it.
// Run it after a dependency has come or gone. It needs vendor/ambit, see ambit.mjs, because that has dependencies of its own.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const TARGETS = ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-pc-windows-msvc']
const IS_LICENSE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i

const MIT = `MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`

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

function textsOf(folder) {
  const files = readdirSync(folder, { withFileTypes: true }).filter((entry) => entry.isFile() && IS_LICENSE.test(entry.name)).map((entry) => join(folder, entry.name))
  // It comes with the source of llama.cpp, which has a license of its own.
  const inside = join(folder, 'llama.cpp', 'LICENSE')
  return [...files, ...(existsSync(inside) ? [inside] : [])].map((file) => readFileSync(file, 'utf8').replaceAll('\r\n', '\n').replace(/[ \t]+$/gm, '').trim())
}

const all = new Map([
  ...crates(join(root, 'Cargo.toml'), 'anone-desktop', ['--features', 'anone-desktop/llama,anone-desktop/custom-protocol']),
  ...crates(join(root, 'vendor/ambit/runtime/Cargo.toml'), 'ambit-native'),
  ...packages(join(root, 'apps/desktop')),
])
const users = new Map()
const without = []
for (const [name, { license, page, folder }] of [...all].sort(([a], [b]) => (a < b ? -1 : 1))) {
  const texts = textsOf(folder)
  const line = `${name}  (${license ?? 'see below'})${page ? `  ${page}` : ''}`
  if (!texts.length) without.push(line)
  for (const text of texts) users.set(text, [...(users.get(text) ?? []), line])
}

const LINE = '-'.repeat(80)
const parts = [...users].map(([text, names]) => `${names.join('\n')}\n\n${text}`)
if (without.length) parts.push(`These say which license they have, and come without its text. That of each is at its page.\nThe text of the MIT License is below, and that of the others is further up.\n\n${without.join('\n')}\n\n${MIT}`)
const out = join(root, 'apps/desktop/public/licenses/software.txt')
writeFileSync(out, `The software that anone is built with, and its licenses.\n\n${parts.join(`\n\n${LINE}\n\n`)}\n`)
console.log(`${all.size} in ${basename(out)}, ${without.length} of them without a text: \n${without.join('\n')}`)
