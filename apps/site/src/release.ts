/** Whether there is a release on GitHub to download. Until then the page says that it is being prepared. */
export const isOut: boolean = true

const REPOSITORY = 'https://github.com/tetra-mix/anone'

export const links = {
  repository: REPOSITORY,
  issues: `${REPOSITORY}/issues`,
  /** Below the address of this page. See vite.config.ts. */
  privacy: '/anone/privacy/',
  releases: `${REPOSITORY}/releases`,
  models: `${REPOSITORY}/blob/main/apps/desktop/public/licenses/models.txt`,
}

export type System = 'mac' | 'windows' | 'linux'

/** The newest release always has its files under these names, so the page does not change with each one. */
const newest = (name: string) => `${REPOSITORY}/releases/latest/download/${name}`

export const downloads: Record<System, { name: string; needs: string; href: string }> = {
  mac: { name: 'Mac', needs: 'macOS 12.3以降（Appleシリコン）', href: newest('anone-mac.dmg') },
  windows: { name: 'Windows', needs: 'Windows 10、11', href: newest('anone-windows-setup.exe') },
  // There are two files for it, so it leads to where they are explained.
  linux: { name: 'Linux', needs: 'Linux（ベータ、x86_64）', href: '#linux' },
}

export const linuxFiles = { deb: newest('anone-linux.deb'), appImage: newest('anone-linux.AppImage') }

/** null: none of them, such as a phone. */
export function systemOf(userAgent: string): System | null {
  if (/iPhone|iPad|Android/.test(userAgent)) return null
  if (/Macintosh/.test(userAgent)) return 'mac'
  if (/Windows NT/.test(userAgent)) return 'windows'
  return /Linux x86_64/.test(userAgent) ? 'linux' : null
}
