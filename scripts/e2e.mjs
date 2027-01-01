// Starts servers with empty stores, runs the tests with two PCs against them and stops them again.
import { spawn } from 'node:child_process'
import { mkdtemp, readFile, readdir, rm } from 'node:fs/promises'
import { createServer as createWeb } from 'node:http'
import { createServer } from 'node:net'
import { networkInterfaces, tmpdir } from 'node:os'
import { join } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const code = 'e2e-code'

/** What is said in `tests/visit.rs`. It goes from one PC to the other, and the server must never have it. */
const SECRETS = ['青い紙飛行機', '緑の封筒', 'a=candidate', 'a=fingerprint']

const runs = [
  // An hour of the mascots takes 36 seconds.
  { test: 'round_trip', vars: ['PACE:100'] },
  // Here it is about seconds as they are. All are on this PC, so nobody has to ask around for addresses.
  { test: 'visit', vars: ['STUN:'], secrets: SECRETS, which: ['--skip', 'relay', '--skip', 'by_iroh'] },
  // The two PCs only meet at a relay, which is within the test. Who hands out the credentials for it is down here.
  { test: 'visit', vars: ['STUN:'], secrets: [...SECRETS, 'the word'], which: ['by_way_of_a_relay'], hasRelay: true },
  // All of it once more by iroh, with its own relay within the test.
  { test: 'visit', vars: ['STUN:'], secrets: [...SECRETS, 'the word'], which: ['--skip', 'relay'], hasIroh: true },
  // The mascots do all of it by themselves.
  { crate: 'anone-head', test: 'life', vars: ['STUN:'], secrets: ['青い絵', '緑の手紙', 'a=candidate'] },
].filter((run) => !process.argv[2] || run.test === process.argv[2])

/** All are taken before the first is given back, so that no two are the same. */
async function freePorts(count) {
  const listen = () => new Promise((resolve) => { const probe = createServer().listen(0, '127.0.0.1', () => resolve(probe)) })
  const probes = await Promise.all(Array.from({ length: count }, listen))
  return Promise.all(probes.map((probe) => {
    const { port } = probe.address()
    return new Promise((resolve) => probe.close(() => resolve(port)))
  }))
}

const finished = (child) => new Promise((resolve) => child.on('close', resolve))

async function healthy(url, server) {
  for (let i = 0; i < 120 && server.exitCode === null; i++) {
    if (await fetch(`${url}/health`).then((r) => r.ok, () => false)) return true
    await sleep(500)
  }
  return false
}

/** The names of the files in which one of `secrets` is, in any way that the server could have written it. */
async function leaks(store, secrets) {
  const files = (await readdir(store, { recursive: true, withFileTypes: true })).filter((entry) => entry.isFile())
  const found = []
  for (const { parentPath, name } of files) {
    const data = await readFile(join(parentPath, name))
    if (secrets.some((text) => data.includes(text) || data.includes(Buffer.from(text, 'utf16le')))) found.push(name)
  }
  return found
}

/** Stands in for Cloudflare. */
async function handOut(port) {
  const address = Object.values(networkInterfaces()).flat().find(({ family, internal }) => family === 'IPv4' && !internal).address
  const iceServers = [{ urls: [`turn:${address}:${port}?transport=udp`], username: 'anone', credential: 'the word' }]
  const web = createWeb((request, response) => {
    const isFine = request.url === '/key/credentials/generate-ice-servers' && request.headers.authorization === 'Bearer e2e-secret'
    response.writeHead(isFine ? 201 : 403, { 'content-type': 'application/json' }).end(JSON.stringify({ iceServers: isFine ? iceServers : [] }))
  })
  await new Promise((resolve) => web.listen(0, '127.0.0.1', resolve))
  return web
}

async function run({ crate = 'anone-core', test, vars, secrets = [], which = [], hasRelay, hasIroh }, port, inspectorPort, relayPort) {
  const web = hasRelay && (await handOut(relayPort))
  if (web) vars = [...vars, 'TURN_KEY_ID:key', 'TURN_KEY_SECRET:e2e-secret', `TURN_API:http://127.0.0.1:${web.address().port}`]
  if (hasIroh) vars = [...vars, `IROH_RELAYS:http://127.0.0.1:${relayPort}`, 'IROH_RELAY_TOKEN:the word']
  const store = await mkdtemp(join(tmpdir(), 'anone-e2e-'))
  const url = `http://127.0.0.1:${port}`
  const given = [`SIGNUP_CODE:${code}`, ...vars].flatMap((value) => ['--var', value])
  // Left to itself, wrangler looks for a free port for the inspector, and two that start together can find the same one.
  const at = ['--ip', '127.0.0.1', '--port', String(port), '--inspector-port', String(inspectorPort)]
  const args = ['dev', ...at, '--persist-to', store, ...given]
  const server = spawn(process.execPath, ['node_modules/wrangler/bin/wrangler.js', ...args], {
    cwd: join(root, 'apps/server'),
    stdio: ['ignore', 'pipe', 'pipe'],
    env: { ...process.env, CI: '1', WRANGLER_SEND_METRICS: 'false' },
  })
  let log = ''
  for (const stream of [server.stdout, server.stderr]) stream.on('data', (data) => (log += data))
  const stopped = finished(server)
  let isFine = false
  try {
    if (await healthy(url, server)) {
      const options = { cwd: root, stdio: 'inherit', env: { ...process.env, ANONE_E2E_SERVER: url, ANONE_E2E_CODE: code, ANONE_E2E_RELAY: String(relayPort), ...(hasIroh && { ANONE_E2E_IROH: String(relayPort) }) } }
      const args = ['test', '-p', crate, '--test', test, '--', '--ignored', '--nocapture', ...which]
      isFine = (await finished(spawn('cargo', args, options))) === 0
    }
    if (!isFine) {
      console.error(log)
      return false
    }
    server.kill()
    await stopped
    // Everyone's names are there. If not even those are found, this looks in the wrong place.
    if (secrets.length && !(await leaks(store, ['レン'])).length) throw new Error('nothing that the server has written can be read')
    const found = [...(await leaks(store, secrets)), ...(secrets.some((text) => log.includes(text)) ? ['the log'] : [])]
    if (found.length) console.error(`${test}: the server has kept what was said, in ${found.join(', ')}`)
    return !found.length
  } finally {
    server.kill()
    if (web) web.close()
    await rm(store, { recursive: true, force: true })
  }
}

const ports = await freePorts(3 * runs.length)
const results = await Promise.all(runs.map((one, i) => run(one, ...ports.slice(3 * i, 3 * i + 3))))
process.exit(results.every(Boolean) ? 0 : 1)
