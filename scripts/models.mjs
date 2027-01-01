// Puts what the app reads of vendor/ambit/3Dmodels into vendor/models, which goes into the app. The rest stays out: how the models are
// made is not public, and nobody in the app is one of the characters that Ambit has for its own tests.
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, relative, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const from = fileURLToPath(new URL('../vendor/ambit/3Dmodels', import.meta.url))
const to = fileURLToPath(new URL('../vendor/models', import.meta.url))
const IS_IN_APP = /^(human|props)\//

const catalog = JSON.parse(readFileSync(join(from, 'catalog.json'), 'utf8'))
catalog.characters = catalog.characters.filter((file) => IS_IN_APP.test(file))

const strings = (value) => (typeof value === 'string' ? [value] : value && typeof value === 'object' ? Object.values(value).flatMap(strings) : [])
/** The files that a manifest names. */
const named = (manifest) => strings(manifest).filter((text) => /\.(json|glb)$/.test(text))

rmSync(to, { recursive: true, force: true })
mkdirSync(to, { recursive: true })
writeFileSync(join(to, 'catalog.json'), JSON.stringify(catalog))

const found = new Set(named(catalog).map((file) => join(from, file)))
// A set also goes through what is added on the way.
for (const file of found) {
  const inside = relative(from, file)
  if (inside.split(sep)[0] === '..') throw new Error(`${file} is not one of the models`)
  if (file.endsWith('.json')) for (const next of named(JSON.parse(readFileSync(file, 'utf8')))) found.add(join(dirname(file), next))
  mkdirSync(dirname(join(to, inside)), { recursive: true })
  copyFileSync(file, join(to, inside))
}
console.log(`${found.size} files of models are in vendor/models`)
