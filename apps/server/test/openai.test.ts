import type { State, Turn } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { expect, test, vi } from 'vitest'
import { homeOf } from '../src/env.ts'
import { OpenAiResponder, instructions } from '../src/openai.ts'
import type { Conversation } from '../src/responder.ts'
import { Person, newId } from './person.ts'

const plain = { extraversion: 50, openness: 50, agreeableness: 50, neuroticism: 50, conscientiousness: 50, sociability: 50 }
const conversation: Conversation = {
  mascotName: 'ミモ',
  character: { traits: { ...plain, extraversion: 80 }, habits: ['look_up'] },
  hearsay: [],
  prompt: 'おはよう',
  place: 'home',
  turns: [{ prompt: 'ねむい', answer: 'ぼくも' }],
}

const delta = (text: string) => ({ type: 'response.output_text.delta', delta: text })
const completed = { type: 'response.completed' }

/** Answers like the API, and keeps what it was asked. */
function api(events: object[], status = 200) {
  const asked: Record<string, unknown>[] = []
  const fetch = (async (_, init) => {
    asked.push(JSON.parse(String(init?.body)))
    if (status !== 200) return Response.json({ error: { message: 'no', code: 'no_money' } }, { status })
    return new Response(events.map((e) => `data: ${JSON.stringify(e)}\n\n`).join(''), { headers: { 'content-type': 'text/event-stream' } })
  }) as typeof globalThis.fetch
  return { asked, responder: new OpenAiResponder('test-key', fetch) }
}

async function answer(responder: OpenAiResponder) {
  const pieces = []
  for await (const piece of responder.reply(conversation, AbortSignal.timeout(5_000))) pieces.push(piece)
  return pieces
}

test('gives the model the conversation, and lets nothing be stored', async () => {
  const { asked, responder } = api([delta('おは'), delta('よ'), completed])
  expect(await answer(responder)).toEqual(['おは', 'よ'])
  expect(asked).toMatchObject([
    {
      store: false,
      stream: true,
      input: [
        { role: 'user', content: 'ねむい' },
        { role: 'assistant', content: 'ぼくも' },
        { role: 'user', content: 'おはよう' },
      ],
    },
  ])
})

test('half an answer is none', async () => {
  for (const end of [[], [{ type: 'response.incomplete' }], [{ type: 'response.failed' }]])
    await expect(answer(api([delta('おは'), ...end]).responder)).rejects.toThrow()
  await expect(answer(api([], 400).responder)).rejects.toThrow()
})

test('what it is like shows, and what it has heard is there only when there is something', () => {
  const alone = instructions(conversation)
  expect(alone).toContain('話すのが好き')
  expect(alone).toContain('よく上を見る')
  expect(alone).not.toContain('夢中')
  const taken = { ...conversation.character, into: ['book' as const, 'climb' as const] }
  expect(instructions({ ...conversation, character: taken })).toContain('本を読むこと、窓の上に登ること')
  expect(alone).not.toContain('よそで聞いた話')
  expect(instructions({ ...conversation, hearsay: [{ by: 'レン', text: '飛行機を\n見た' }] })).toContain('{"だれが":"レン","言ったこと":"飛行機を\\n見た"}')
})

test('nothing goes to the company before the person knows, and what was said earlier never does', async () => {
  const aki = await Person.join('アキ')
  await aki.connect()
  const { epoch } = await aki.claim()
  expect((await aki.ok<State>('GET', '/v1/state')).me.answersBy).toBeUndefined()
  const { asked, responder } = api([delta('うん'), completed])
  await runInDurableObject(homeOf(env, aki.id), (home) => {
    home.responder = responder
    home.dice = () => 0.99
  })
  expect((await aki.ok<State>('GET', '/v1/state')).me.answersBy).toBe('OpenAI')

  const say = async (text: string, sentTo?: string) => {
    const id = newId()
    await aki.ok('POST', '/v1/turns', { id, mascotId: aki.mascot, epoch, text, sentTo })
    await vi.waitFor(async () => {
      const { turns } = await aki.ok<{ turns: Turn[] }>('GET', `/v1/mascots/${aki.mascot}/turns`)
      expect(turns.find((turn) => turn.id === id)?.status).toBe('done')
    })
  }
  await say('知らない')
  await say('ほかの会社', 'Other')
  expect(asked).toHaveLength(0)
  await say('知ってる', 'OpenAI')
  await say('つづき', 'OpenAI')
  expect(asked.map((body) => (body.input as { content: string }[]).map(({ content }) => content))).toEqual([['知ってる'], ['知ってる', 'うん', 'つづき']])
})
