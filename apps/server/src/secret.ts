/** What a token looks like. So did the codes of the first release, and those still out there go on working. */
const LONG = /^([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})\.[\w-]{32}$/

export const homeIdOf = (code: string) => LONG.exec(code)?.[1] ?? null

/** Without I, L, O and U, which are easily taken for something else. */
const LETTERS = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'
const LENGTH = 8

/** 40 bits. That is enough for a day, as long as nobody may try many: see `limitTries`. */
export const makeCode = () => {
  const code = [...crypto.getRandomValues(new Uint8Array(LENGTH))].map((byte) => LETTERS[byte % 32]).join('')
  return `${code.slice(0, 4)}-${code.slice(4)}`
}

/** The code as it was made, however someone typed it. Null: it is none of `makeCode`. */
export const readCode = (typed: string) => {
  const code = typed
    .normalize('NFKC')
    .toUpperCase()
    .replace(/[^0-9A-Z]/g, '')
    .replaceAll('O', '0')
    .replace(/[IL]/g, '1')
  return code.length === LENGTH && [...code].every((letter) => LETTERS.includes(letter)) ? `${code.slice(0, 4)}-${code.slice(4)}` : null
}

export const digest = async (text: string) => {
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))
  return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, '0')).join('')
}

export const sameSecret = async (a: string, b: string) => (await digest(a)) === (await digest(b))
