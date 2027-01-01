// Takes down what can be seen of real pages, for `anone-eval pages`:
//
//     node pages.js LIST FOLDER
//
// Each line of LIST has the name of a topic as in `topics.tsv`, or `-` for none, an address, and a pattern for the links on that page of
// which two are looked at as well. It needs Playwright. The pages belong to others, so keep them out of the repository.

const {chromium}=require('playwright'),fs=require('fs');
const [,,list,out]=process.argv; fs.mkdirSync(out,{recursive:true});
// What a screen reader would get of what can be seen now: a tree of roles and texts.
const walk=()=>{const W=innerWidth,H=innerHeight;
 const seen=r=>r.width>0&&r.height>0&&r.bottom>0&&r.right>0&&r.top<H&&r.left<W;
 const go=e=>{ if(e.nodeType==3){const t=e.data.replace(/\s+/g,' ').trim(); if(!t)return null; const g=document.createRange(); g.selectNode(e); return seen(g.getBoundingClientRect())?{role:'text',text:t}:null}
  if(e.nodeType!=1||/^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|HEAD|SVG|svg)$/.test(e.tagName))return null;
  const c=getComputedStyle(e); if(c.display=='none'||c.visibility=='hidden'||e.getAttribute('aria-hidden')=='true')return null;
  if(/^(INPUT|TEXTAREA|SELECT)$/.test(e.tagName)||e.isContentEditable)return {role:'field',text:e.value||e.innerText||''};
  if(e.tagName=='IMG')return null;
  const k=[...(e.shadowRoot||e).childNodes].map(go).filter(Boolean); return k.length?{role:/^H[1-6]$/.test(e.tagName)?'heading':'group',text:'',children:k}:null};
 return {url:location.href,title:document.title,tree:go(document.body)}};
(async()=>{const b=await chromium.launch({proxy:process.env.HTTPS_PROXY?{server:process.env.HTTPS_PROXY}:undefined});
 const c=await b.newContext({viewport:{width:1280,height:800},locale:'ja-JP',ignoreHTTPSErrors:true,userAgent:'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36'});
 const jobs=fs.readFileSync(list,'utf8').trim().split('\n').map(l=>l.split(/\s+/)); let n=0;
 const shoot=async(p,topic,name)=>{await p.waitForTimeout(1200);const d=await p.evaluate(walk);fs.writeFileSync(`${out}/${name}.json`,JSON.stringify({topic,...d}));console.log(topic,name,(d.title||'').slice(0,60))};
 const one=async([topic,url,pat])=>{const p=await c.newPage();const name=new URL(url).hostname.replace(/\W/g,'_')+(n++);try{
   await p.goto(url,{timeout:15000,waitUntil:'domcontentloaded'}); await shoot(p,topic,name+'_a');
   if(pat){const u=await p.evaluate(pat=>[...new Set([...document.links].filter(a=>new RegExp(pat).test(a.href)&&a.textContent.trim().length>5).map(a=>a.href))],pat);
    for(const [i,x] of [u[2],u[Math.floor(u.length/2)]].entries()) if(x){await p.goto(x,{timeout:15000,waitUntil:'domcontentloaded'});await shoot(p,topic,name+'_'+'bc'[i])}
    if(!u.length)console.log('no links',url)}
 }catch(e){console.log('FAIL',url,String(e).slice(0,90))}await p.close()};
 const work=async()=>{while(jobs.length)await one(jobs.shift())}; await Promise.all([1,2,3,4,5].map(work)); await b.close()})();
