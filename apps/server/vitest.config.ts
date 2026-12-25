import { cloudflareTest } from '@cloudflare/vitest-plugin'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [
    cloudflareTest({
      wrangler: { configPath: './wrangler.jsonc' },
      miniflare: { bindings: { SIGNUP_CODE: 'test-code' } },
    }),
  ],
  test: { setupFiles: './test/setup.ts' },
})
