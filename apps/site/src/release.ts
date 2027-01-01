/** Whether there is a release on GitHub to download. Until then the page says that it is being prepared. */
export const isOut: boolean = false

const REPOSITORY = 'https://github.com/tetra-mix/anone'

export const links = {
  repository: REPOSITORY,
  issues: `${REPOSITORY}/issues`,
  /** Below the address of this page. See vite.config.ts. */
  privacy: '/anone/privacy/',
  releases: `${REPOSITORY}/releases`,
  models: `${REPOSITORY}/blob/main/apps/desktop/public/licenses/models.txt`,
}

export type System = 'mac' | 'windows'

/** The newest release always has its files under these names, so the page does not change with each one. */
export const downloads: Record<System, { name: string; needs: string; href: string }> = {
  mac: { name: 'Mac', needs: 'macOS 12.3以降（Appleシリコン）', href: `${REPOSITORY}/releases/latest/download/anone-mac.dmg` },
  windows: { name: 'Windows', needs: 'Windows 10、11', href: `${REPOSITORY}/releases/latest/download/anone-windows-setup.exe` },
}

/** null: neither of the two, such as a phone. */
export function systemOf(userAgent: string): System | null {
  if (/iPhone|iPad|Android/.test(userAgent)) return null
  if (/Macintosh/.test(userAgent)) return 'mac'
  return /Windows NT/.test(userAgent) ? 'windows' : null
}
