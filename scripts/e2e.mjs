// Starts a server with an empty store, runs the two-PC test against it and stops it again.
import { spawn } from 'node:child_process'
import { mkdtemp, rm } from 'node:fs/promises'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const code = 'e2e-code'

const port = await new Promise((resolve) => {
  const probe = createServer().listen(0, '127.0.0.1', () => {
    const { port } = probe.address()
    probe.close(() => resolve(port))
  })
})
const store = await mkdtemp(join(tmpdir(), 'anone-e2e-'))
const url = `http://127.0.0.1:${port}`

// An hour of the mascots takes 36 seconds.
const vars = ['--var', `SIGNUP_CODE:${code}`, '--var', 'PACE:100']
const args = ['dev', '--ip', '127.0.0.1', '--port', String(port), '--persist-to', store, ...vars]
const server = spawn(process.execPath, ['node_modules/wrangler/bin/wrangler.js', ...args], {
  cwd: join(root, 'apps/server'),
  stdio: ['ignore', 'pipe', 'pipe'],
  env: { ...process.env, CI: '1', WRANGLER_SEND_METRICS: 'false' },
})
let log = ''
for (const stream of [server.stdout, server.stderr]) stream.on('data', (data) => (log += data))

async function healthy() {
  for (let i = 0; i < 120 && server.exitCode === null; i++) {
    if (await fetch(`${url}/health`).then((r) => r.ok, () => false)) return true
    await sleep(500)
  }
  return false
}

let status = 1
try {
  if (await healthy()) {
    const test = spawn('cargo', ['test', '-p', 'anone-core', '--test', 'round_trip', '--', '--ignored', '--nocapture'], {
      cwd: root,
      stdio: 'inherit',
      env: { ...process.env, ANONE_E2E_SERVER: url, ANONE_E2E_CODE: code },
    })
    status = await new Promise((resolve) => test.on('close', resolve))
  }
  if (status !== 0) console.error(log)
} finally {
  server.kill()
  await rm(store, { recursive: true, force: true })
}
process.exit(status ?? 1)
