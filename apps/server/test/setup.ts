import { SELF } from 'cloudflare:test'
import { beforeAll } from 'vitest'
import { dayOf, startOf } from '../src/growth.ts'

interface Runner {
  import(url: string): Promise<unknown>
}
const { moduleRunner } = (globalThis as unknown as { __vitest_mocker__: { moduleRunner: Runner } }).__vitest_mocker__

// Before every call to a Durable Object, the test plugin imports the Worker again, and that asks Node over a socket where the
// file is. Once in some thousand times no answer comes, and the call hangs. The Worker does not change while a file is tested.
const load = moduleRunner.import.bind(moduleRunner)
const loaded = new Map<string, unknown>()
moduleRunner.import = async (url) => {
  if (!loaded.has(url)) loaded.set(url, await load(url))
  return loaded.get(url)
}

// Many tests let hours go by, and a mascot does other things on a new day. So it is always an hour after a day has begun,
// whenever they run. The clock is ahead and never behind, or the alarms would go off by themselves.
const now = Date.now
const ahead = startOf(dayOf(now()) + 1) + 3_600_000 - now()
Date.now = () => now() + ahead

// The Worker is loaded with the first call, and that can take seconds where much else runs. No test is to wait for it.
beforeAll(() => SELF.fetch('https://anone.test/health').then((answer) => answer.text()), 30_000)
