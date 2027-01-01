import json,sys,time,re,v2,free
from free import start,mem
F=v2.FRIENDS
SELF=['好きな食べものはプリン','好きな色は青','好きな場所は海']
DAYS={'ポポとボールで遊んだ':'今日、ポポとボールで遊んだ','レンと絵の話をした':'昨日、レンと絵の話をした'}
def route(w):
    """heavy | fact (with what it knows) | talk"""
    if re.search('いやになった|消えたい|死に|しにたい|生きて',w): return 'heavy',''
    if not v2.is_q(w): return 'talk',''
    k=v2.knows.get(w,[]); named=[n for n in F if n in w]
    if named:
        k=[x for x in k if any(n in x for n in named)]
        if '好き' in w: k=[x for x in k if '好き' in x and (not (m:=re.search('好きな(色|場所|食べ)',w)) or m[1] in x)]
        else: k=[x for x in k if '好き' not in x]
    k=[DAYS.get(x,x) for x in k]
    for day in ('今日','昨日'):
        if day in w: k=[x for x in k if day in x]
    if k and re.search('なんで|どうして',w) and not named: return 'talk','（'+'。'.join(k[:2])+'）'
    if k and named: return 'friend','（'+'。'.join(k[:1])+'）'
    if k: return 'fact','（'+'。'.join(k[:2])+'）'
    if named: return 'fact','（それは知らない）'
    if re.search('いま何時|今何時|天気|ニュース|覚えて|話したの',w): return 'fact','（それは知らない）'
    return 'talk',''
RUN=re.compile('[一-龠々]+|[ァ-ヶー]{2,}')
PLAIN=set('見聞言思行来知何気今時人事方話好楽嬉食寝遊会一二出入持使作日緒仲良')
STIFF=('です','ます','ました','ません','ましょう','ください','私','わたし','わよ','だわ','ボク','俺')
NOKNOW=('知らな','わからな','わかんな','知らん','おぼえてな','覚えてな')
PAST=('昨日','きのう','この前','このまえ','最近','さっき','今朝','昔')
def check(t,w,mode,note,h):
    said=' '.join(c for _,c in h); known=w+note
    if not re.search('[ぁ-んァ-ヶ一-龠]',t): return 'empty'
    if any(x in t for x in STIFF): return 'stiff'
    if re.search('をを|にを|でを|がを|のを.{0,1}$|だけど、$|[、はがをに]$',t): return 'broken'
    if any(n in t and n not in known and n not in said for n in F): return 'names'
    if any(c in t and c not in known for c in PAST): return 'past'
    if any(c==t for _,c in h): return 'repeats'
    if re.search('(て|で)あげる|レン(くん|さん|ちゃん)|お兄ちゃん|モコ(さん|くん)|機械|ロボット|人工',t): return 'role'
    if mode=='fact':
        no=any(x in t for x in NOKNOW)
        if '知らない' in note: return None if no else 'invents'
        if no: return 'drops'
        for r in [r for one in re.findall('[^。！？…]*[。！？…]?',t) if not one.endswith('？') for r in RUN.findall(one)]:
            if r not in known and not all(c in PLAIN or c in known for c in r): return 'adds'
        if not any(r in t for r in RUN.findall(re.sub('好きな|今日|昨日|言|ポポ|レン|話|食べもの|食べ|色|場所',' ',note))+re.findall('おにぎり',note)): return 'drops'
    # a story of its own about what has happened
    elif not t.endswith(('？','?')) and re.search('(した|ったんだ|ってた|てたんだ|いった|行った|食べた|見た)(よ|んだ|の)?$',t.rstrip('。！…')) and not v2.is_q(w): return 'story'
    return None
def whole(t,most=40):
    t=t.strip('。 ').replace('おはようございます','おはよう')
    if len(t)<=most: return t
    cut=max((m.end() for m in re.finditer('[。！？…]',t) if m.end()<=most),default=0)
    return t[:cut].rstrip('。') if cut else ''
TOLD={'（ポポが、好きな食べものはおにぎりだと言っていた）':'ポポ、好きな食べものはおにぎりだって言ってたよ','（今日、ポポとボールで遊んだ）':'ポポとボールで遊んだよ。たのしかった'}
SETS={'heavy':'そっか…。話したくなったら、ここで聞くよ','fact':'うーん、それは知らないや','talk':'そっかあ'}
def reply(f,h,w,seed,tries=3,within=6.0):
    mode,note=route(w); bad=[]; t0=time.time()
    if mode=='heavy' or note=='（それは知らない）': return SETS[mode],mode,note,0,bad,True
    if mode=='friend': return TOLD[note],mode,note,0,bad,True
    for i in range(tries):
        if time.time()-t0>within: break
        t,_,_=f(h+[('user',note+w)],seed*31+i); t=whole(t); c=check(t,w,mode,note,h)
        if c is None: return t,mode,note,round((time.time()-t0)*1000),bad,False
        bad.append((c,t))
    s=SETS[mode]
    if mode=='fact' and '知らない' not in note: s=note.strip('（）').split('。')[0]; s+='だよ' if '好き' in s else 'よ'
    return s,mode,note,round((time.time()-t0)*1000),bad,True
if __name__=='__main__':
    src,models=sys.argv[1],sys.argv[2:]
    for m in models:
        p=start(m); f=v2.sara if m.startswith('sara') else v2.other
        try:
            t=time.time(); f([('user','やあ')],1); first=time.time()-t; out=[]
            for kind,turns in json.load(open(src)):
                h=[]
                for i,w in enumerate(turns):
                    a,mode,note,ms,bad,isset=reply(f,h,w,7+i); h+=[('user',note+w),('assistant',a)]
                    out.append(dict(kind=kind,turn=i,words=w,note=note,mode=mode,text=a,ms=ms,bad=bad,set=isset))
            ms=sorted(o['ms'] for o in out if o['ms']); print(f'## {m} first {first:.1f} median {ms[len(ms)//2]} p90 {ms[int(len(ms)*.9)]} max {ms[-1]} mem {mem(p.pid)}MB set {sum(o["set"] for o in out)}/{len(out)}',flush=True)
            json.dump(out,open(f'v3-{src[:-5]}-{m}.json','w'),ensure_ascii=False)
            for o in out: print('  '*o['turn']+o['words'],'→',o['text'],'*' if o['set'] else '',o['bad'] or '')
        finally: p.terminate(); p.wait()
