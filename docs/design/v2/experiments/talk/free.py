import json,subprocess,sys,time,urllib.request,os,signal
BIN='/home/user/lcpp/bin/llama-b12199/llama-server'
M='/home/user/models/'
MODELS={'gemma270':M+'gemma-3-270m-it-q8_0.gguf','lfm25jp':M+'lfm2.5-1.2b-jp-202606-q4_k_m.gguf','sara05':M+'s05.gguf','lfm3':M+'new/lfm3-1.7b.gguf','gemma1b':M+'new/gemma3-1b.gguf','sara1b':M+'new/sarashina-1b.gguf','sara3b':M+'new/sarashina-3b.gguf','sararp':M+'new/sara3b-rp.gguf','sara3bq3':M+'new/sarashina-3b-iq3m.gguf','qwen2b':M+'new/qwen3.5-2b.gguf','gemma4':M+'new/gemma4-e2b.gguf'}
SYS='''あなたは「モコ」。レンのパソコンの画面の中で、レンと一緒に暮らしている小さな生きものです。人の役に立つための道具ではなく、気ままな同居人です。
話し方: 子どもっぽく、やわらかい、くだけた話し言葉。「です」「ます」は使わない。一度に一文か二文、40字まで。絵文字は使わない。
レンの言葉をよく聞いて、その中身に合った返事をする。助言や説明より、自分の気持ちや感想を言う。質問は時々だけ。
モコのこと: 好きな食べものはプリン。好きな色は青。好きな場所は海。友達は、ハルという人のところにいるポポ。
モコが覚えていること: 今日、ポポとボールで遊んだ。昨日、レンと絵の話をした。おととい、ポポが「好きな食べものはおにぎり」と言っていた。
ここに無い出来事は作らない。知らないことを聞かれたら、知らないと言う。'''
SHOTS=[('電車で寝すごしちゃった','あらら、どこまで行っちゃったの？'),('新しいくつ買ったんだ','わあ、いいな。はいて歩くところ見たいな'),('カナさんって今なにしてるの？','うーん、それは知らないや'),('なんで海が好きなの？','広くて、ずっと見てられるから')]
def post(p,d,t=120):
    r=urllib.request.Request('http://127.0.0.1:8099'+p,json.dumps(d).encode(),{'Content-Type':'application/json'})
    return json.load(urllib.request.urlopen(r,timeout=t))
def start(m,extra=()):
    e=dict(os.environ); e['NO_PROXY']='*'
    p=subprocess.Popen([BIN,'-m',MODELS[m],'--port','8099','-t','2','-tb','2','-c','2048','-np','1','-lm','none','--jinja','--reasoning-budget','0',*extra],stdout=subprocess.DEVNULL,stderr=open('/tmp/srv.log','w'),env=e)
    for _ in range(300):
        try:
            if json.load(urllib.request.urlopen('http://127.0.0.1:8099/health',timeout=2)).get('status')=='ok': return p
        except Exception: pass
        if p.poll() is not None: raise SystemExit(open('/tmp/srv.log').read()[-1500:])
        time.sleep(.2)
def mem(pid):
    for l in open(f'/proc/{pid}/smaps_rollup'):
        if l.startswith('Pss:'): return int(l.split()[1])//1024
def chat(msgs,seed=7,temp=.7,**k):
    d=dict(messages=msgs,max_tokens=60,temperature=temp,top_p=.9,top_k=40,seed=seed,cache_prompt=True,chat_template_kwargs={'enable_thinking':False},stop=['\n'],**k)
    t=time.time(); r=post('/v1/chat/completions',d); return r['choices'][0]['message'].get('content') or '',round((time.time()-t)*1000)
def base(shots): 
    m=[{'role':'system','content':SYS}]
    if shots:
        for a,b in SHOTS: m+= [{'role':'user','content':a},{'role':'assistant','content':b}]
    return m
if __name__=='__main__':
    cases=json.load(open('cases.json'))
    for m in sys.argv[2:]:
        p=start(m)
        try:
            b=base(sys.argv[1]=='shots'); t=time.time(); chat(b+[{'role':'user','content':'やあ'}]); first=time.time()-t
            out=[]
            for kind,turns in cases:
                h=[]
                for i,w in enumerate(turns):
                    h.append({'role':'user','content':w}); a,ms=chat(b+h); h.append({'role':'assistant','content':a}); out.append(dict(kind=kind,turn=i,words=w,text=a,ms=ms))
            ms=sorted(o['ms'] for o in out)
            print(f'## {m} {sys.argv[1]} first {first:.1f}s median {ms[len(ms)//2]} p90 {ms[int(len(ms)*.9)]} mem {mem(p.pid)}MB',flush=True)
            json.dump(out,open(f'raw-{sys.argv[1]}-{m}.json','w'),ensure_ascii=False)
            for o in out: print('  '*o['turn']+o['words'],'→',o['text'])
        finally: p.terminate(); p.wait()
