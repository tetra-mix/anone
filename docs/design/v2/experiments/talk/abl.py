import json,re,time,v2,free
W=[t[0] for _,t in json.load(open('cases.json'))+json.load(open('hold.json'))]
for m in ('sara1b','sara3b'):
    p=free.start(m)
    try:
        for own in (True,False):
            n=0; x=[]
            for w in W:
                if own: pr=v2.build([('user',w)])
                else:
                    pr='<|system|>'+v2.SYS+'</s>'+''.join(f'<|user|>{a}</s><|assistant|>{b}</s>' for a,b in v2.SHOTS)+f'<|user|>{w}</s><|assistant|>'
                r=free.post('/completion',dict(prompt=pr,n_predict=40,temperature=.6,top_p=.9,top_k=40,seed=7,cache_prompt=True,stop=['\n']))['content'].replace('</s>','')
                if re.search('[A-Za-zА-я]',r): n+=1; x.append(r)
            print(m,'right cut' if own else 'llama.cpp cut',n,'of',len(W),x[:3],flush=True)
    finally: p.terminate(); p.wait()
