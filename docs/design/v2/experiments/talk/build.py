import json
L=lambda f:[json.loads(l) for l in open(f)]
def merge(src,now):
    out=[]; n=L(now); a=json.load(open(f'v3-{src}-sara1b.json')); b=json.load(open(f'v3-{src}-sara3b.json'))
    for x,y,z in zip(n,a,b):
        assert x['words']==y['words']==z['words']
        r=dict(w=x['words'],r=[[x['text'],int(x['set'])],[y['text'],int(y['set'])],[z['text'],int(z['set'])]])
        if y['turn']==0: out.append(dict(k=y['kind'],t=[r]))
        else: out[-1]['t'].append(r)
    return out
D=json.dumps(dict(a=merge('cases','now-gemma-3-270m-it-q8_0.jsonl'),b=merge('hold','now-hold.jsonl')),ensure_ascii=False).replace('<','\\u003c')
others=[('sarashina2.2 3B','2.4 GB','1.8秒','うん、大変だったね。でも、次は大丈夫だよね？','案2。受け答えがいちばん自然'),
('sarashina2.2 1B','1.1 GB','0.9秒','先輩だったのか。怒られちゃったんだね。でも、学ぶこともあるよね','案1。だいたい合うが、ときどき言葉が崩れる'),
('sarashina2.2 3B RP版','2.4 GB','1.4秒','それは、ちょっとやだね','子どもらしくて短い。見せたお手本の中身（アイスなど）を何度も言う'),
('Gemma 4 E2B','3.7 GB','1.1秒','えー、どうしたの？何があったの？','自然だが、いちばん大きい'),
('Gemma 3 1B','1.2 GB','0.5秒','あら、それは大変ね。大丈夫だよ。','速い。「ただいま」に「おやすみ」と返すなど、ずれる'),
('LFM2.5 1.2B JP','0.8 GB','2.6秒','あら、そうだったの？ごめんね、次は気をつけるね','自分が怒られたことになる。話がそれる'),
('LFM3 1.7B','1.4 GB','3.7秒','あは、レンちゃんのせいで？ 笑っていいよ。','新しいが、この台本では日本語が不自然'),
('Qwen3.5 2B','1.9 GB','1.4秒','ええや、先輩に怒られた？','変な方言のようになる'),
('sarashina2.2 0.5B','0.7 GB','0.9秒','そうだったのか。ぼくの先輩は厳しさで有名な人なのですね。','長く話しすぎ、作り話が多い'),
('Gemma 3 270M','0.4 GB','0.2秒','了解。','今のおすすめ。中身を書かせると会話にならない')]
rows=''.join('<tr>'+''.join(f'<td{" class=q" if i==3 else ""}>{c}</td>' for i,c in enumerate(r))+'</tr>' for r in others)
html='''<!DOCTYPE html><html lang="ja"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>anoneの返事くらべ</title>
<meta name="claude:search" content="デスクトップの小さな同居人 anone に同じ言葉で話しかけ、今の版と二つの案の返事を横に並べた一覧。メモリと待ち時間の棒、ほかのモデルとの比較、残っている弱点ものせた、読むためのページ。会話の種類でしぼり込める。">
<link href="https://fonts.googleapis.com/css2?family=Zen+Maru+Gothic:wght@500;700&display=swap" rel="stylesheet">
<style>
:root{color-scheme:light dark;--bg:light-dark(#fff,#151a1c);--ink:light-dark(#1b2528,#eef3f2);--mute:light-dark(#566468,#a3b2b5);--top:light-dark(#ffd94a,#4a3c05);--me:light-dark(#1f6f78,#7fd0d6);--line:light-dark(#d9dfe0,#344044);--now:light-dark(#edf0f0,#232b2e);--one:light-dark(#fff1b8,#3d3410);--two:light-dark(#c9eef0,#0f434a)}
:root[data-theme=light]{color-scheme:light}:root[data-theme=dark]{color-scheme:dark}
*{box-sizing:border-box;min-width:0}
body{margin:0;background:var(--bg);color:var(--ink);font:500 16px/1.65 "Zen Maru Gothic","Hiragino Maru Gothic ProN","Yu Gothic",sans-serif;overflow-x:clip}
.band{padding:clamp(28px,4vw,56px) max(5vw,16px)}.in{max-width:1160px;margin:auto}
.top{background:var(--top)}h1{font-size:clamp(28px,4.4vw,46px);line-height:1.25;margin:0 0 14px;text-wrap:balance}h2{font-size:clamp(22px,3vw,30px);line-height:1.3;margin:0 0 12px}p{max-width:68ch;margin:0 0 12px}
.hero{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:14px;margin-top:24px}
.hero>div{background:var(--bg);border-radius:20px;padding:18px}.hero b{font-size:19px;display:block}.hero p{margin:6px 0 0}
.say{background:var(--now);border-radius:16px 16px 16px 4px;padding:9px 14px}.p1 .say{background:var(--one)}.p2 .say{background:var(--two)}
.bar{display:block;font-size:14px;margin-top:10px}.bar i{display:block;height:10px;border-radius:5px;background:var(--me);margin-top:3px}
#f{display:flex;flex-wrap:wrap;gap:8px;margin:16px 0}button{font:inherit;min-height:44px;padding:6px 16px;border-radius:22px;border:1px solid var(--line);background:var(--bg);color:var(--ink);cursor:pointer}button[aria-pressed=true]{background:var(--me);color:var(--bg);border-color:var(--me)}:focus-visible{outline:3px solid var(--me);outline-offset:2px}
.c{border-top:1px solid var(--line);padding:18px 0}.k{color:var(--mute);font-size:14px}
.w{margin:10px 0 8px auto;width:fit-content;max-width:90%;background:var(--me);color:var(--bg);border-radius:16px 16px 4px 16px;padding:8px 14px}
.r{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px}.r small,.head{font-size:13px;color:var(--mute)}.r .l{display:none}.head{position:sticky;top:0;background:var(--bg);padding:10px 0;z-index:1;font-weight:700;color:var(--ink)}
table{border-collapse:collapse;width:100%}th,td{text-align:start;padding:10px 12px 10px 0;border-bottom:1px solid var(--line);vertical-align:top}th{font-size:14px;color:var(--mute)}td:nth-child(2),td:nth-child(3){white-space:nowrap}
ul{padding-left:1.2em;max-width:70ch}li{margin-bottom:6px}.note{font-size:14px;color:var(--mute)}
@media(max-width:640px){.hero,.r{grid-template-columns:minmax(0,1fr)}.head{display:none}.r{gap:6px}.r .l{display:block;font-size:13px;color:var(--mute)}table{font-size:14px}.stack thead{display:none}.stack tr{display:grid;padding-block:10px;border-bottom:1px solid var(--line)}.stack td{display:flow-root;border:0;padding:3px 0 3px 7em;white-space:normal!important}.stack td::before{content:attr(data-l);float:left;width:6.5em;margin-left:-7em;color:var(--mute)}}
</style><script>new MutationObserver(()=>{for(const c of document.querySelectorAll('.stack td:not([data-l])')){let i=0,p=c;while(p=p.previousElementSibling)i+=p.colSpan;c.dataset.l=c.closest('table').rows[0].cells[i]?.textContent||''}}).observe(document,{childList:true,subtree:true})</script></head><body>
<div class="band top"><div class="in"><h1>返事の中身もモデルに書かせると、会話になります</h1>
<p>「先輩に怒られちゃってさ」と話しかけたときの返事です。今の版は、言われたことをくり返すか、型どおりの相づちを言いかえるだけでした。おすすめは案2、メモリを軽くしたいときは案1です。</p>
<div class="hero">
<div><b>今の版</b><p class="say">ええ、怒っちゃったんだね</p><span class="bar">メモリ 0.37 GB<i style="width:16%"></i></span><span class="bar">待ち時間 0.7秒<i style="width:39%"></i></span><p class="note">Gemma 3 270M</p></div>
<div class="p1"><b>案1（軽い）</b><p class="say">先輩だったのか。それは驚いたね</p><span class="bar">メモリ 1.1 GB<i style="width:48%"></i></span><span class="bar">待ち時間 0.9秒<i style="width:49%"></i></span><p class="note">sarashina2.2 1B</p></div>
<div class="p2"><b>案2（おすすめ）</b><p class="say">へえ、どんなことで？</p><span class="bar">メモリ 2.4 GB<i style="width:100%"></i></span><span class="bar">待ち時間 1.8秒<i style="width:100%"></i></span><p class="note">sarashina2.2 3B</p></div>
</div><p class="note" style="margin-top:14px;color:inherit">待ち時間は45の言葉の真ん中の値。案2は遅いときで4.5秒、別の25の言葉では真ん中が2.0秒、最大8.1秒でした。Linux の4コア、CPU だけで測っています。Mac ではまだ測っていません。</p></div></div>
<div class="band"><div class="in"><h2>同じ言葉に、三つがどう返したか</h2>
<p>持ち主はレン、子はモコ、友達はポポ（ハルの家の子）という設定です。返事は選び直さず、出たものをそのまま載せました。「決まった文」は、モデルを使わずに出した返事です。</p>
<div id="f"></div><div class="r head"><span>今の版</span><span>案1（軽い）</span><span>案2（おすすめ）</span></div><div id="l"></div></div></div>
<div class="band" style="background:var(--now)"><div class="in"><h2>事実は、今までどおりコードが守ります</h2><ul>
<li>友達のことを聞かれたら、覚えていることだけを決まった文で答えます。覚えていなければ「知らない」です。モデルに任せると「ハルさんは元気だよ」のような作り話をしました。今の版は「ポポってなにが好きなの？」にボールの話を返すので、どの記憶で答えるかの選び方も直した形で試しています。</li>
<li>自分のことを聞かれたら、覚えていることを渡してモデルに書かせ、足したものがないか確かめます。</li>
<li>雑談は検査をゆるめました。英語、敬語、くり返し、聞いていない友達の名前、「昨日」「最近」などの作り話は落とします。最大3回書き直し、だめなら決まった文です。</li>
<li>「もう全部いやになった」のような重い言葉には、モデルを使わず決まった文で返します。</li></ul>
<h2 style="margin-top:28px">まだ残る弱点</h2><ul>
<li>案2も、ときどき話がずれます（「かわいいね」に「エサちょうだい」、「好き？」に「気ままな同居人だし」）。</li>
<li>案1は言葉が崩れることがあります（「つい興奮使っちゃった」）。「ただいま」には3回とも敬語になり、「そっかあ」に落ちました。</li>
<li>検査は、できない約束（「ふいておくね」）や小さな作り話をすべては止められません。</li>
<li>試した話し方は「おだやか」だけです。ほかの五つは、案が決まってから合わせます。</li></ul></div></div>
<div class="band"><div class="in"><h2>十のモデルに、中身を書かせてみた結果</h2>
<p>検査をつける前の、そのままの返事です。話しかけたのは「先輩に怒られちゃってさ」。</p>
<table class="stack"><thead><tr><th>モデル</th><th>メモリ</th><th>待ち時間</th><th>返事</th><th>見立て</th></tr></thead><tbody>'''+rows+'''</tbody></table>
<p class="note" style="margin-top:14px">Gemma 3 270M、LFM3、Qwen3.5 は、最初の渡し方だけで試した値です。メモリは Gemma 3 270M、LFM2.5、sarashina の 1B と 3B、Gemma 4 がアプリと同じしくみでの実測、ほかは実験用のサーバーでの値です。sarashina は日本語に英語を混ぜやすく（1B は44の返事のうち22、3B は5）、案1と案2では日本語の文字だけを書けるようにして防いでいます。</p></div></div>
<script>{const D='''+D+''';
const esc=s=>s.replace(/[&<>"']/g,c=>'&#'+c.charCodeAt()+';'),N=['今の版','案1（軽い）','案2（おすすめ）'];
const kinds=['すべて',...new Set(D.a.map(c=>c.k)),'調整に使っていない言葉'];let on='すべて';
const card=c=>`<div class="c"><span class="k">${esc(c.k)}</span>${c.t.map(t=>`<p class="w">${esc(t.w)}</p><div class="r">${t.r.map((r,i)=>`<div class="p${i}"><span class="l">${N[i]}</span><div class="say">${esc(r[0])}</div>${r[1]?'<small>決まった文</small>':''}</div>`).join('')}</div>`).join('')}</div>`;
const last=kinds.at(-1),draw=()=>{f.innerHTML=kinds.map(k=>`<button aria-pressed="${k===on}">${k}</button>`).join('');
const a=on===last?[]:D.a.filter(c=>on==='すべて'||c.k===on),b=on==='すべて'||on===last?D.b:[];
l.innerHTML=a.map(card).join('')+(b.length?'<h2 style="margin-top:32px">調整に使っていない言葉</h2><p>検査や渡し方を直すのに使っていない、初めての話しかけです。</p>'+b.map(card).join(''):'')};
const f=document.getElementById('f'),l=document.getElementById('l');f.onclick=e=>{if(e.target.tagName==='BUTTON'){on=e.target.textContent;draw()}};draw()}</script></body></html>'''
open('page/index.html','w').write(html)
