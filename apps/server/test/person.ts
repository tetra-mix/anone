import type { Account, Event, Invite, Lease, State, Turn, Visit, VisitAction } from '@anone/contracts'
import { BRAIN_HEADER, PEER_HEADER, event, state } from '@anone/contracts'
import { SELF, env, runInDurableObject } from 'cloudflare:test'
import { expect, vi } from 'vitest'
import { homeOf, mascotOf } from '../src/env.ts'

export const newId = () => crypto.randomUUID()
export const newToken = () => `${newId()}.${newId().replaceAll('-', '')}`

/** Everyone has an address of their own, because one address may not try many codes. */
export const join = (over: object = {}, address = newId()) =>
  call(
    'POST',
    '/v1/accounts',
    { token: newToken(), mascotId: newId(), name: 'x', mascotName: 'y', look: null, code: 'test-code', ...over },
    { 'cf-connecting-ip': address },
  )

/** One person with the app, as the server sees them. */
export class Person {
  events: Event[] = []
  private socket: WebSocket | null = null
  private local = false
  /** By which another PC can reach this one. */
  key: string | null = newId().replaceAll('-', '').repeat(2)

  private constructor(
    readonly name: string,
    readonly account: Account,
  ) {}

  static async join(name: string, code = 'test-code') {
    const response = await join({ name, mascotName: `${name}の子`, code })
    expect(response.status).toBe(201)
    return new Person(name, await response.json())
  }

  static async pair() {
    const aki = await Person.join('アキ')
    const ren = await Person.join('レン', (await aki.ok<Invite>('POST', '/v1/invites')).code)
    await aki.connect()
    await ren.connect()
    return { aki, ren }
  }

  get id() {
    return this.account.userId
  }
  private get headers(): Record<string, string> {
    return { 'cf-connecting-ip': this.id, authorization: `Bearer ${this.account.token}`, ...(this.local && { [BRAIN_HEADER]: 'local' }), ...(this.key && { [PEER_HEADER]: this.key }) }
  }
  get mascot() {
    return this.account.mascotId
  }

  call(method: string, path: string, body?: unknown) {
    return call(method, path, body, this.headers)
  }

  async ok<T>(method: string, path: string, body?: unknown): Promise<T> {
    const response = await this.call(method, path, body)
    const json = await response.json()
    expect(response.ok, `${method} ${path}: ${JSON.stringify(json)}`).toBe(true)
    return json as T
  }

  async refused(method: string, path: string, body?: unknown): Promise<string> {
    const response = await this.call(method, path, body)
    const json = await response.json<{ code: string }>()
    expect(response.ok, `${method} ${path} was not refused`).toBe(false)
    return json.code
  }

  /** `local`: the app thinks for the mascot itself. */
  async connect(local = this.local) {
    this.local = local
    const response = await SELF.fetch('https://anone.test/v1/events', {
      headers: { ...this.headers, upgrade: 'websocket' },
    })
    expect(response.status).toBe(101)
    const socket = response.webSocket!
    socket.accept()
    socket.addEventListener('message', (m) => this.events.push(event.parse(JSON.parse(m.data as string))))
    this.socket = socket
  }

  async disconnect() {
    this.socket?.close(1000)
    this.socket = null
    await vi.waitFor(() =>
      runInDurableObject(homeOf(env, this.id), (_, ctx) => expect(ctx.getWebSockets()).toHaveLength(0)),
    )
  }

  async state(): Promise<State> {
    return state.parse(await this.ok('GET', '/v1/state'))
  }

  async visit(id: string): Promise<Visit | undefined> {
    return (await this.state()).visits.find((v) => v.id === id)
  }

  act(visit: Visit, action: VisitAction) {
    return this.ok<Visit>('POST', `/v1/mascots/${visit.mascotId}/visits/${visit.id}/actions`, { action })
  }

  claim(mascot = this.mascot) {
    return this.ok<Lease>('POST', `/v1/mascots/${mascot}/lease/claim`)
  }

  async say(mascotId: string, epoch: number, text: string): Promise<Turn> {
    const { id } = await this.ok<Turn>('POST', '/v1/turns', { id: newId(), mascotId, epoch, text })
    return vi.waitFor(
      async () => {
        const { turns } = await this.ok<{ turns: Turn[] }>('GET', `/v1/mascots/${mascotId}/turns`)
        const turn = turns.find((t) => t.id === id)
        expect(turn?.status).not.toBe('pending')
        return turn!
      },
      { timeout: 5_000 },
    )
  }
}

export function call(method: string, path: string, body?: unknown, headers: Record<string, string> = {}) {
  return SELF.fetch(`https://anone.test${path}`, { method, headers, body: body === undefined ? null : JSON.stringify(body) })
}

/** Lets time pass for one mascot and runs what is due. */
export async function pass(mascotId: string, ms: number) {
  await runInDurableObject(mascotOf(env, mascotId), async (mascot) => {
    const now = mascot.now() + ms
    mascot.now = () => now
    await mascot.alarm()
  })
}

type Plans = { wish: number; seen: number; spoken: number }

/** The mascot feels like going out right now. */
export async function setOut(owner: Person, stayMinutes = 30): Promise<Visit | undefined> {
  await runInDurableObject(mascotOf(env, owner.mascot), async (mascot, ctx) => {
    ctx.storage.kv.put<Plans>('plans', { wish: 0, seen: 0, spoken: 0 })
    await mascot.alarm()
    const [row] = ctx.storage.sql.exec<{ id: string; data: string }>("select id, data from trips where state = 'preparing'").toArray()
    const data = row && JSON.stringify({ ...JSON.parse(row.data), stayMs: stayMinutes * 60_000 })
    if (row) ctx.storage.sql.exec('update trips set data = ? where id = ?', data, row.id)
  })
  return (await owner.state()).visits.find((v) => v.mascotId === owner.mascot && v.state === 'preparing')
}

/** Takes the mascot all the way to the host. */
export async function arrive(owner: Person, host: Person, stayMinutes?: number) {
  await owner.claim()
  const leaves = (await setOut(owner, stayMinutes))!
  expect(leaves).toMatchObject({ hostId: host.id, state: 'preparing' })
  await host.act(leaves, 'ready')
  const visit = await owner.act(leaves, 'hidden')
  expect(visit.state).toBe('active')
  return { visit, lease: await host.claim(owner.mascot) }
}

/** The host sends the mascot home. */
export async function dismiss(host: Person, visit: Visit) {
  await host.act(visit, 'dismiss')
  return host.act(visit, 'hidden')
}
