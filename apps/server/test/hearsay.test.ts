import type { Turn } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { expect, test, vi } from 'vitest'
import { homeOf, mascotOf } from '../src/env.ts'
import { asksToKeep, conversations } from '../src/hearsay.ts'
import type { Conversation, Responder } from '../src/responder.ts'
import type { Traits } from '../src/traits.ts'
import { Person, arrive, dismiss } from './person.ts'

const HOUR = 3_600_000

test('finds the words for a secret, however they are written', () => {
  const asks = ['これ、ないしょね', 'ナイショだよ', '内緒にして', '秘密！', 'ひ み つ', '誰にも言わないで', '言っちゃだめだよ', 'レンには話さないでね', 'ここだけの話なんだけど', '黙っててね', 'ﾅｲｼｮ', 'it is a SECRET', '別に秘密じゃないけど']
  for (const text of asks) expect(asksToKeep(text), text).toBe(true)
  for (const text of ['おはよう', '今日は飛行機を見た', '話しかけてもいい？', '黙々とやってる']) expect(asksToKeep(text), text).toBe(false)
})

test('a conversation ends when nothing is said for a while', () => {
  const at = (minutes: number) => ({ at: minutes * 60_000 })
  expect(conversations([at(0), at(20), at(45), at(80), at(300)]).map((turns) => turns.length)).toEqual([3, 1, 1])
})

/** Hears all that a model would be given. */
class Recorder implements Responder {
  readonly letsSlip = true
  readonly given: Conversation[] = []
  async *reply(conversation: Conversation) {
    this.given.push(conversation)
    yield 'うん'
  }
}

const traits = (loose: boolean): Traits => ({
  extraversion: loose ? 90 : 10,
  conscientiousness: loose ? 10 : 90,
  openness: 50,
  agreeableness: 50,
  neuroticism: 50,
  sociability: 50,
})

/** Aki's mascot has a loose tongue, or not, and someone listens to what both homes give to the model. */
async function pair(loose = true) {
  const { aki, ren } = await Person.pair()
  await runInDurableObject(mascotOf(env, aki.mascot), (mascot) => void (mascot.traits = () => traits(loose)))
  const recorder = new Recorder()
  for (const person of [aki, ren]) await listen(person, recorder)
  return { aki, ren, given: recorder.given }
}

const listen = (person: Person, responder: Responder, dice = () => 0.99) =>
  runInDurableObject(homeOf(env, person.id), (home) => {
    home.responder = responder
    home.dice = dice
  })

/** All that this person has said was said some hours earlier. */
const earlier = (person: Person, hours: number) =>
  runInDurableObject(homeOf(env, person.id), (_, ctx) => void ctx.storage.sql.exec('update turns set at = at - ?', hours * HOUR))

const turnsOf = async (person: Person, mascot: string) =>
  (await person.ok<{ turns: Turn[] }>('GET', `/v1/mascots/${mascot}/turns`)).turns

test('one with a loose tongue takes along what was said, to a friend and in both directions', async () => {
  const { aki, ren, given } = await pair()
  await aki.say(aki.mascot, (await aki.claim()).epoch, '猫をかいたい')
  await earlier(aki, 1)
  const { visit, lease } = await arrive(aki, ren)
  await ren.say(aki.mascot, lease.epoch, '引っこすんだ')
  expect(given.at(-1)).toMatchObject({ place: 'visit', hearsay: [{ by: 'アキ', text: '猫をかいたい' }], hostTurns: [] })
  expect(given.at(-1)!.character.traits.extraversion).toBe(90)

  await dismiss(ren, visit)
  await earlier(ren, 1)
  await aki.say(aki.mascot, (await aki.claim()).epoch, 'おかえり')
  expect(given.at(-1)).toMatchObject({ place: 'home', hearsay: [{ by: 'レン', text: '引っこすんだ' }] })
  // What a mascot has answered goes nowhere, and neither does anything to the state that a friend sees.
  expect(JSON.stringify(await ren.state())).not.toContain('猫')
})

test('nothing of a secret is ever given to a model for someone else', async () => {
  const { aki, ren, given } = await pair()
  const { epoch } = await aki.claim()
  // The words come last, and count for all that was said before them and right after.
  await aki.say(aki.mascot, epoch, '猫をかいたい')
  expect((await aki.say(aki.mascot, epoch, 'ないしょね')).secret).toBe(true)
  expect((await aki.say(aki.mascot, epoch, '名前はもう決めた')).secret).toBe(true)
  expect((await turnsOf(aki, aki.mascot)).map((turn) => turn.secret)).toEqual([true, true, true])
  await vi.waitFor(() => expect(aki.events.some((e) => e.type === 'turn' && e.turn.prompt === '猫をかいたい' && e.turn.secret)).toBe(true))
  await earlier(aki, 5)
  // This one is only marked afterwards.
  const { id, secret } = await aki.say(aki.mascot, epoch, '犬もかいたい')
  expect(secret).toBe(false)
  await earlier(aki, 5)
  await aki.ok('PUT', `/v1/turns/${id}/secret`)
  await aki.say(aki.mascot, epoch, '鳥は見るだけ')
  await earlier(aki, 5)

  const { lease } = await arrive(aki, ren)
  given.length = 0
  await ren.say(aki.mascot, lease.epoch, 'アキは元気？')
  expect(given).toMatchObject([{ hearsay: [{ by: 'アキ', text: '鳥は見るだけ' }] }])
  expect(JSON.stringify([given, await ren.state(), await turnsOf(ren, aki.mascot), ren.events])).not.toMatch(/猫|犬|ないしょ|決めた/)
  expect(await ren.refused('PUT', `/v1/turns/${id}/secret`)).toBe('NOT_FOUND')
})

test('one that keeps things to itself is not even given them', async () => {
  const { aki, ren, given } = await pair(false)
  await aki.say(aki.mascot, (await aki.claim()).epoch, '猫をかいたい')
  await earlier(aki, 1)
  const { lease } = await arrive(aki, ren)
  await ren.say(aki.mascot, lease.epoch, 'アキは元気？')
  expect(given.at(-1)!.hearsay).toEqual([])
  // It has changed since. What someone said when they were told that it stays here, stays here.
  await runInDurableObject(mascotOf(env, aki.mascot), (mascot) => void (mascot.traits = () => traits(true)))
  await ren.say(aki.mascot, lease.epoch, 'ほんとに？')
  expect(given.at(-1)!.hearsay).toEqual([])
})

test('what still goes on, is old, was taken back or is said by a stranger goes nowhere', async () => {
  const { aki, ren } = await pair()
  const heard = () => runInDurableObject(homeOf(env, aki.id), (home) => home.hearsay(ren.id, aki.mascot))
  const { epoch } = await aki.claim()
  await aki.say(aki.mascot, epoch, '猫をかいたい')
  expect(await heard(), 'they may still say that it is a secret').toEqual([])
  await earlier(aki, 1)
  expect(await heard()).toHaveLength(1)
  await earlier(aki, 72)
  expect(await heard()).toEqual([])

  await aki.say(aki.mascot, epoch, '犬もかいたい')
  await earlier(aki, 1)
  expect(await runInDurableObject(homeOf(env, aki.id), (home) => home.hearsay(crypto.randomUUID(), aki.mascot))).toEqual([])
  await aki.ok('DELETE', `/v1/friends/${ren.id}`)
  expect(await heard()).toEqual([])
})

test('it may claim to have heard nothing, also when that is so', async () => {
  const { aki, given } = await pair()
  await listen(aki, new Recorder(), () => 0)
  const { answer } = await aki.say(aki.mascot, (await aki.claim()).epoch, 'なにか聞いた？')
  expect(answer).toBe('な、なにも聞いてないよ')
  expect(given).toEqual([])
})

test('a person sees whether a mascot has a loose tongue before they say anything', async () => {
  for (const loose of [true, false]) {
    const { aki, ren } = await pair(loose)
    const { visit } = await arrive(aki, ren)
    expect((await ren.visit(visit.id))?.loose).toBe(loose)
  }
})
