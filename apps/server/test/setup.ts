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
