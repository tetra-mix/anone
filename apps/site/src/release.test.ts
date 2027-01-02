import assert from 'node:assert/strict'
import { test } from 'node:test'
import { systemOf } from './release.ts'

test('the system of who looks at the page', () => {
  assert.equal(systemOf('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15'), 'mac')
  assert.equal(systemOf('Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0.0.0'), 'windows')
  assert.equal(systemOf('Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0'), 'linux')
  assert.equal(systemOf('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Safari/604.1'), null)
  assert.equal(systemOf('Mozilla/5.0 (Linux; Android 16) Chrome/140.0.0.0 Mobile'), null)
})
