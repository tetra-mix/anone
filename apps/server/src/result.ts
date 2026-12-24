import type { ErrorCode } from '@anone/contracts'

/** What Durable Objects return. Thrown errors lose their type between them, so refusals are values. */
export type Result<T> = { ok: true; value: T } | { ok: false; code: ErrorCode }

export const ok = <T>(value: T): Result<T> => ({ ok: true, value })
export const fail = (code: ErrorCode): { ok: false; code: ErrorCode } => ({ ok: false, code })
