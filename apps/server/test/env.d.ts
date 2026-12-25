declare namespace Cloudflare {
  type AppEnv = import('../src/env.ts').Env
  interface Env extends AppEnv {}
}
