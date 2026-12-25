/** Codes carry the ID of the home that issued them, so there is no table of all codes. */
export const makeCode = (homeId: string) => {
  const bytes = crypto.getRandomValues(new Uint8Array(24))
  const secret = btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_')
  return `${homeId}.${secret}`
}

const CODE = /^([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})\.[\w-]{32}$/

export const homeIdOf = (code: string) => CODE.exec(code)?.[1] ?? null

export const digest = async (text: string) => {
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))
  return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, '0')).join('')
}

export const sameSecret = async (a: string, b: string) => (await digest(a)) === (await digest(b))
