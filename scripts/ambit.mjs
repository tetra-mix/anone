// Gets the version of Ambit that ambit.json names into vendor/ambit, with the git sign-in of the person who runs it.
import { spawnSync } from 'node:child_process'
import { mkdirSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const { repository, commit } = JSON.parse(readFileSync(new URL('../ambit.json', import.meta.url), 'utf8'))
const folder = fileURLToPath(new URL('../vendor/ambit', import.meta.url))

const run = (...args) => spawnSync('git', ['-C', folder, ...args], { encoding: 'utf8', stdio: ['inherit', 'pipe', 'inherit'] })
const git = (...args) => {
  const { status, stdout } = run(...args)
  if (status !== 0) process.exit(status ?? 1)
  return stdout.trim()
}

mkdirSync(folder, { recursive: true })
// Without a repository of its own, git would work on the one of anone.
git('init', '--quiet')
if (run('rev-parse', '--quiet', '--verify', 'HEAD').stdout.trim() !== commit) {
  git('fetch', '--depth', '1', repository, commit)
  // Refuses when someone has changed files there.
  git('checkout', '--quiet', '--detach', commit)
}
console.log(`Ambit ${commit.slice(0, 7)} is in vendor/ambit`)
