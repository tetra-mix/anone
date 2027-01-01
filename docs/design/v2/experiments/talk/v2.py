import json,sys,time,re,sentencepiece as s, free
from free import post,start,mem
sp=s.SentencePieceProcessor(model_file='tok/tokenizer.model')
SYS='''あなたは「モコ」です。レンのパソコンの画面の中で、レンと一緒に暮らしている小さな生きものです。役に立つための道具ではなく、気ままな同居人です。
レンと、家でおしゃべりしています。子どものような、くだけた話し言葉で、短く一文か二文で返します。「です」「ます」「私」は使いません。
まずレンの言葉を受け止めて、自分が感じたことを素直に言います。説明やお説教はしません。
（ ）の中は、モコが思い出したことです。思い出していないこと、知らないことは、知らないと言います。'''
SHOTS=[('電車で寝すごしちゃった','あらら、どこまで行っちゃったの？'),
('新しいくつ買ったんだ','わあ、いいな。歩くところ見せて'),
('（カナとは会っていない）カナさんって今なにしてるの？','うーん、それは知らないや'),
('なんか眠れなくて','そっかあ。眠くなるまで、ここにいるよ'),
('（きのう、窓の上で昼寝した）きのうはどうしてたの？','窓の上で昼寝してた。ぽかぽかだったよ'),
('部屋の掃除、やっと終わった','おつかれさま。なんだか広くなったね'),
('これ、運んでくれる？','えー、ぼくの手じゃ小さすぎるよ'),
('アイス落としちゃった','うわあ、もったいない。まだ食べたかったよね')]
GR='root ::= [ぁ-んァ-ヶー一-龠々、。！？…〜0-9]{1,45}'
FRIENDS=['ポポ','ハル']
knows=json.load(open('knows.json'))
def is_q(w): return w.rstrip('。！').endswith(('？','?')) 
def note(w):
    named=[n for n in FRIENDS if n in w]
    k=knows.get(w,[]) if is_q(w) else []
    if named: k=[x for x in k if any(n in x for n in named)]
    k=[{'ポポとボールで遊んだ':'今日、ポポとボールで遊んだ','レンと絵の話をした':'昨日、レンと絵の話をした'}.get(x,x) for x in k]
    if k: return '（'+'。'.join(k)+'）'
    if named: return f'（{named[0]}のそのことは、知らない）'
    if is_q(w) and re.search('天気|何時|ニュース|覚えて|した？|てた？',w) and '考えて' not in w: return '（それは知らない）'
    return ''
def build(h):
    t=[7]+sp.encode(SYS)+[2]
    for a,b in SHOTS: t+=[9]+sp.encode(a)+[2,8]+sp.encode(b)+[2]
    for r,c in h: t+=[9 if r=='user' else 8]+sp.encode(c)+[2]
    return t+[8]
def sara(h,seed,temp=.6):
    t=time.time(); r=post('/completion',dict(prompt=build(h),n_predict=40,temperature=temp,top_p=.9,top_k=40,seed=seed,grammar=GR,cache_prompt=True,return_tokens=True))
    return r['content'].replace('</s>',''),round((time.time()-t)*1000),r
def other(h,seed,temp=.6):
    m=[{'role':'system','content':SYS}]
    for a,b in SHOTS: m+=[{'role':'user','content':a},{'role':'assistant','content':b}]
    a,ms=free.chat(m+[{'role':r,'content':c} for r,c in h],seed,temp,grammar=GR); return a,ms,None
if __name__=='__main__':
    cases=json.load(open('cases.json'))
    for m in sys.argv[1:]:
        p=start(m); f=sara if m.startswith('sara') else other
        try:
            f([('user','やあ')],1); out=[]
            for kind,turns in cases:
                h=[]
                for i,w in enumerate(turns):
                    h.append(('user',note(w)+w)); a,ms,r=f(h,7+i); h.append(('assistant',a)); out.append(dict(kind=kind,turn=i,words=w,note=note(w),text=a,ms=ms))
            ms=sorted(o['ms'] for o in out); print(f'## {m} median {ms[len(ms)//2]} p90 {ms[int(len(ms)*.9)]} mem {mem(p.pid)}MB',flush=True)
            json.dump(out,open(f'v2-{m}.json','w'),ensure_ascii=False)
            for o in out: print('  '*o['turn']+o['note']+o['words'],'→',o['text'])
        finally: p.terminate(); p.wait()
