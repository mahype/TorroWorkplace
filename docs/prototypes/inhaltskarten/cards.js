// Inhaltskarten: eine Definition je Art, drei Darstellungen (A minimal, B informationsreich, C handlungsorientiert).
// Alle Daten sind Beispiele; die Felder sind genau die der Spalte „Zeigt“ in docs/inhaltskarten.md.
const q=new URLSearchParams(location.search);
const root=document.documentElement;
root.dataset.theme=q.get('theme')||'dunkel';
root.dataset.density=q.get('density')||'standard';
if(q.get('w'))root.style.setProperty('--w',q.get('w')+'px');
const esc=s=>String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/"/g,'&quot;');
const ic=(n,c='')=>`<svg class="i ${c}"><use href="#${n}"/></svg>`;
// Karten (Stand = Zeile der Liste in docs/inhaltskarten.md). actions[0] ist der Haupt-Knopf; kind 'decide' = ein Mensch entscheidet etwas.
const D={
web:{icon:'globe',src:'example.org',pic:{k:'img',r:'r32',i:'image'},title:'Designing calm software',
  one:'A long read on interfaces that stay out of the way.',
  facts:[['align-left','A long read on interfaces that stay out of the way and what to leave out.',1]],
  actions:[{t:'Open',i:'arrow-up-right'},{t:'Open in browser'}]},
yt:{icon:'video',src:'youtube.com',pic:{k:'vid',r:'r169',play:1},title:'Quiet interfaces in practice',
  one:'12:41 · Example Channel',facts:[['clock','12:41'],['user','Example Channel']],
  actions:[{t:'Play',i:'play'},{t:'Open on YouTube'}]},
mail:{icon:'mail',src:'Mail · anna@example.org',tag:'untrusted',time:'Thu 09:12',title:'API review notes',
  one:'Anna Berg, Thu 09:12 · Hi Sven, here are my notes for Thursday.',
  facts:[['user','Anna Berg · Thu, 16 Oct'],['align-left','Hi Sven, here are my notes for Thursday. The open points are …',1]],
  actions:[{t:'Open in mail',i:'mail'}]},
event:{icon:'calendar',src:'Calendar · Work',sheet:['Oct','16'],title:'API review',
  one:'Thu, 16 Oct · 14:00–15:00 · Room 2.14',
  facts:[['clock','Thu, 16 Oct · 14:00–15:00'],['map-pin','Room 2.14 · Office Berlin'],['users','Anna, Jonas, Mira +2']],
  band:'Overlaps with “Design sync”, 14:30–15:00',actions:[{t:'Open in calendar',i:'calendar'}]},
task:{icon:'square-check',src:'Tasks · Work',title:'Send offer to Anna',check:1,
  one:'Due Fri, 17 Oct · High priority',
  facts:[['calendar','Due Fri, 17 Oct'],['flag','High priority'],['list-checks','List: Work']],
  actions:[{t:'Open in tasks',i:'square-check'},{t:'Done',i:'check',kind:'done'}]},
contact:{icon:'book-user',src:'Contacts',av:'AB',title:'Anna Berg',
  one:'Example GmbH · anna@example.org',facts:[['building-2','Example GmbH'],['mail','anna@example.org']],
  actions:[{t:'Open in contacts',i:'book-user'}]},
ncfile:{icon:'cloud',src:'Files · cloud.example.org',pic:{k:'img',r:'r32',i:'image'},title:'Floorplan v2.png',
  one:'2.1 MB · Projects / Berlin',facts:[['hard-drive','2.1 MB'],['folder','Projects / Berlin']],
  actions:[{t:'Open in Nextcloud',i:'cloud'}]},
pdf:{icon:'file-text',src:'Files · cloud.example.org',pic:{k:'sym',r:'r32',i:'file-text',note:'No preview yet'},title:'Offer 2026-114.pdf',
  one:'12 pages · 1.4 MB',facts:[['files','12 pages'],['hard-drive','1.4 MB']],
  actions:[{t:'Open',i:'arrow-up-right'},{t:'Save as…',i:'download'}]},
gh:{icon:'git-pull-request',src:'GitHub · torro/workplace',title:'#142 Calendar: overlapping events',
  chip:{t:'Open',tone:'ok'},one:'Issue #142 · torro/workplace · Open',
  facts:[['circle-dot','Issue #142 · Open'],['folder','torro/workplace']],
  actions:[{t:'Open on GitHub',i:'arrow-up-right'}]},
ghpr:{icon:'git-pull-request',src:'GitHub · torro/workplace',title:'#143 Fix overlap check',
  chip:{t:'Merged',tone:'merged'},one:'Pull request #143 · torro/workplace · Merged',
  facts:[['git-merge','Pull request #143 · Merged'],['folder','torro/workplace']],
  actions:[{t:'Open on GitHub',i:'arrow-up-right'}]},
map:{icon:'map-pin',src:'openstreetmap.org',pic:{k:'map',r:'r32',i:'map-pin'},title:'Office Berlin',
  one:'Example Street 1, 10115 Berlin',facts:[['map-pin','Example Street 1, 10115 Berlin']],
  actions:[{t:'Open in maps',i:'map-pin'}]},
mapoff:{icon:'map-pin',src:'openstreetmap.org',pic:{k:'sym',r:'r32',i:'map-pin',note:'Map image is off'},title:'Office Berlin',
  one:'Example Street 1, 10115 Berlin',facts:[['map-pin','Example Street 1, 10115 Berlin']],
  actions:[{t:'Open in maps',i:'map-pin'}]},
mcp:{icon:'image',src:'From ArtCraft (external, untrusted)',tag:'external',pic:{k:'img',r:'r32',i:'image'},title:'Poster draft, v3',
  one:'Generated from “calm interfaces”.',facts:[['align-left','Generated from “calm interfaces”.',1]],
  actions:[{t:'Open',i:'arrow-up-right'}]},
note:{icon:'sticky-note',src:'Notes',title:'Weekly planning',
  one:'Meetings · Monday: check the offer, call Jonas …',
  facts:[['tag','Meetings'],['align-left','Monday: check the offer, call Jonas about the schedule and book the room.',1]],
  actions:[{t:'Open in notes',i:'sticky-note'}]},
photo:{icon:'image',src:'Photos',pic:{k:'photo',r:'r32',i:'image'},title:'Fri, 10 Oct 2026',
  one:'Berlin, Germany',facts:[['calendar','Fri, 10 Oct 2026'],['map-pin','Berlin, Germany']],
  actions:[{t:'Open in photos',i:'image'}]},
album:{icon:'album',src:'Photos',pic:{k:'photo',r:'r32',i:'images'},title:'Berlin 2026',
  one:'128 photos · Oct 2026',facts:[['images','128 photos'],['calendar','Oct 2026']],
  actions:[{t:'Open in photos',i:'images'}]},
quote:{icon:'message-square-quote',src:'Chat · Team Berlin',time:'Today 10:14',title:'Ben',
  one:'“Please check the offer before Friday.”',
  facts:[['user','Ben · Team Berlin'],['clock','Today 10:14'],['align-left','Please check the offer before Friday, Anna had one more question.',1]],
  actions:[{t:'Open in chat',i:'message-square-quote'}]},
draft:{icon:'file-pen-line',src:'Mail draft · anna@example.org',title:'Re: API review notes',
  one:'To Anna Berg · Hi Anna, thanks for the notes.',
  facts:[['user','To: Anna Berg'],['align-left','Hi Anna, thanks for the notes. I agree with points 1 and 3 …',1]],
  actions:[{t:'Send',i:'arrow-up-right',kind:'decide'},{t:'Review',i:'eye'}]},
sugg:{icon:'sparkles',src:'Suggested from mail · anna@example.org',tag:'untrusted',title:'Add event: API review',
  one:'Thu, 16 Oct · 14:00–15:00 · Room 2.14',
  facts:[['clock','Thu, 16 Oct · 14:00–15:00'],['map-pin','Room 2.14']],
  actions:[{t:'Accept',i:'check',kind:'decide'},{t:'Dismiss',i:'x'}]},
};
const ORDER=['web','yt','mail','event','task','contact','ncfile','pdf','gh','map','mcp','note','photo','album','quote','draft','sugg'];

function picHtml(p,cls=''){
  if(!p)return'';
  const inner=p.play?`<span class="play">${ic('play')}</span>`:ic(p.i||'image');
  return `<div class="pic ${p.k} ${p.r} ${cls}">${inner}${p.note?`<span class="note">${esc(p.note)}</span>`:''}</div>`;
}
function lead(c,size){ // Kachel / Kalenderblatt / Avatar vor dem Titel
  if(c.sheet)return `<div class="sheet"><div class="mo">${c.sheet[0]}</div><div class="day">${c.sheet[1]}</div></div>`;
  if(c.av)return `<div class="av">${c.av}</div>`;
  return '';
}
const tg=c=>c.tag?`<span class="tag">${c.tag}</span>`:'';
const sharedTag=(c,chat)=>chat&&!c.tag&&['mail','event','task','contact','note','photo','album'].includes(c.id)?'<span class="tag n">shared card</span>':'';
const chip=c=>c.chip?`<span class="chip tone-${c.chip.tone}"><i></i>${c.chip.t}</span>`:'';
const T=(t,cls='')=>`<div class="${cls}" title="${esc(t)}">${esc(t)}</div>`;
function btn(a,cls=''){return `<button class="btn ${cls} ${a.kind==='decide'?'primary':''}" ${a.i&&!a.t?'':''}>${a.i?ic(a.i,'s14'):''}${esc(a.t)}</button>`}
function acts(c,chat){return chat?c.actions.filter(a=>!['decide','done'].includes(a.kind)).slice(0,2):c.actions}

// ---------- A: minimal ----------
function A(c,chat){
  const as=acts(c,chat), main=as[0];
  const mainBtn=main?`<button class="btn icon ghost" title="${esc(main.t)}" aria-label="${esc(main.t)}">${ic('arrow-up-right')}</button>`:'';
  const lead_=lead(c)||`<div class="tile">${ic(c.icon)}</div>`;
  const hasPic=c.pic&&c.pic.k!=='sym';
  return `<article class="card a ${hasPic?'pc':''}">
    ${hasPic?picHtml(c.pic):''}
    <div class="row">${hasPic?'':lead_}
      <div class="t">${T(c.title,'title nw')}${c.one?`<div class="one" title="${esc(c.one)}">${esc(c.one)}</div>`:''}
        <div class="meta">${hasPic?ic(c.icon,'s14'):''}<span class="s nw" title="${esc(c.src)}">${esc(c.src)}</span>${tg(c)}${sharedTag(c,chat)}</div></div>
      ${mainBtn}</div></article>`;
}
// ---------- B: informationsreich ----------
function B(c,chat){
  const as=acts(c,chat);
  const facts=c.facts.map(f=>`<div class="fact ${f[2]?'tx':''}">${ic(f[0])}<div class="v ${f[2]?'':'nw'}" title="${esc(f[1])}">${esc(f[1])}</div></div>`).join('');
  const lead_=lead(c);
  const body=`<div class="tr">${T(c.title,'title nw')}${chip(c)}</div>`;
  return `<article class="card b">
    <div class="src">${ic(c.icon,'s14')}<span class="s nw" title="${esc(c.src)}">${esc(c.src)}</span>${tg(c)}${sharedTag(c,chat)}${c.time?`<span class="time">${c.time}</span>`:''}</div>
    ${picHtml(c.pic)}
    <div class="top">${lead_}<div class="t">${body}<div class="facts">${facts}</div></div></div>
    <div class="actions">${as.map((a,i)=>btn(a,i?'ghost':'')).join('')}</div></article>`;
}
// ---------- C: handlungsorientiert ----------
function C(c,chat){
  const as=acts(c,chat), main=as[0];
  const decide=!chat&&c.actions.find(a=>a.kind==='decide');
  const facts=c.facts.slice(0,2).map(f=>`<div class="fact ${f[2]?'tx':''}">${ic(f[0])}<div class="v ${f[2]?'':'nw'}" title="${esc(f[1])}">${esc(f[1])}</div></div>`).join('');
  const lead_=lead(c);
  let foot;
  if(decide){const others=c.actions.filter(a=>a!==decide);
    foot=`${btn(decide,'main')}${others.map(a=>btn(a)).join('')}`;
  }else{
    const done=!chat&&c.actions.find(a=>a.kind==='done');
    foot=`${btn(main,'main')}${as.slice(1).filter(a=>a!==done).map(a=>btn(a,'ghost')).join('')}`;
  }
  return `<article class="card c">
    ${c.pic?picHtml(c.pic,'bleed'):''}
    <div class="in"><div class="src">${ic(c.icon,'s14')}<span class="s nw" title="${esc(c.src)}">${esc(c.src)}</span>${tg(c)}${sharedTag(c,chat)}${c.time?`<span class="time">${c.time}</span>`:''}</div>
      <div class="top">${lead_}<div class="t"><div class="tr">${c.check&&!chat?`<span class="cb" title="Mark as done" aria-label="Mark as done">${ic('check')}</span>`:''}${T(c.title,'title nw')}${chip(c)}</div><div class="facts">${facts}</div></div></div>
      ${c.band?`<div class="band">${ic('triangle-alert')}<span>${esc(c.band)}</span></div>`:''}</div>
    <div class="foot">${foot}</div></article>`;
}
const R={a:A,b:B,c:C};
const NAME={a:'A · Minimal',b:'B · Informationsreich',c:'C · Handlungsorientiert'};
const card=(v,id,chat)=>R[v]({...D[id],id},chat);

// ---------- Zustände, Kurzformen, Chat ----------
function states(v){
  const fr=(inner,cls='')=>`<article class="card ${v} ${cls}" style="${v==='c'?'':''}">${v==='c'?`<div class="in">${inner}</div>`:inner}</article>`;
  const loading=fr(`<div class="src">${ic('globe','s14')}<span class="s">example.org</span></div><div class="sk" style="width:60%;height:14px"></div><div class="sk" style="width:90%"></div><div class="sk" style="width:75%"></div><div class="faint" style="font-size:12px;line-height:16px">Loading … (the card keeps its place)</div>`);
  const fail=fr(`<div class="src">${ic('globe','s14')}<span class="s">example.org</span></div><div class="fact" style="min-height:var(--fact)">${ic('triangle-alert')}<span>Not available right now</span></div><div class="actions"><button class="btn">${ic('refresh-cw','s14')}Try again</button></div>`);
  const gone=fr(`<div class="gone">${ic('lock')}<span>No longer available</span></div>`);
  const priv=fr(`<div class="note">${ic('shield')}<span>This message shows content from <b style="font-weight:500;color:var(--text)">example.org</b>.</span></div><div class="actions"><button class="btn">${ic('eye','s14')}Show once</button><button class="btn">${ic('check','s14')}Always allow example.org</button><button class="btn ghost">${ic('ban','s14')}Never for example.org</button></div>`,'wait');
  return {loading,fail,gone,priv};
}
function minis(v){
  const rows=[['mail','Anna Berg · API review notes','Thu'],['mail','Jonas Klein · Re: Offer','Wed'],['mail','Billing · Invoice 2026-114','Mon']];
  return `<div class="minis">${rows.map(r=>`<div class="mini">${ic(r[0],'s14')}<span class="g nw" title="${esc(r[1])}">${esc(r[1])}</span><span class="x">${r[2]}</span>${v==='c'?`<button class="btn icon ghost" style="height:28px;width:28px" title="Open">${ic('arrow-up-right','s14')}</button>`:''}</div>`).join('')}</div>`;
}
function chatMsg(v){
  return `<div class="msg"><div class="who">Ben <span>10:14</span></div><div>See #142 and the pull request, file attached:</div>
   <div class="cards">${['gh','ghpr','ncfile'].map(id=>card(v,id,true)).join('')}</div></div>`;
}
function variantPage(v){
  const s=states(v);
  document.body.insertAdjacentHTML('beforeend',`<div class="page">
   <h1>${NAME[v]}<small>${root.dataset.theme} · Dichte ${root.dataset.density} · Karte ${q.get('w')||440} px breit</small></h1>
   <section><h2>Karten im Assistenten<small>Haupt-Knopf zuerst; weitere Knöpfe nur, wo die Variante sie zeigt</small></h2>
     <div class="grid">${ORDER.map(id=>card(v,id,false)).join('')}</div></section>
   <section><h2>Weitere Fälle<small>Zustand der Karte ändert sich, nicht ihr Platz</small></h2>
     <div class="grid">${card(v,'mapoff')}${card(v,'ghpr')}${s.loading}${s.fail}${s.gone}${s.priv}</div></section>
   <section><h2>Kurzform<small>Treffer 4 bis 10: eine Zeile, 40 hoch</small></h2><div style="width:var(--w,440px)">${minis(v)}</div></section>
   <section><h2>Chat mit Leuten<small>nur Knöpfe, die nichts schreiben</small></h2>${chatMsg(v)}</section></div>`);
}
function comparePage(ids,title){
  const row=id=>`<div class="rl">${D[id].title}</div>${['a','b','c'].map(v=>card(v,id,false)).join('')}`;
  document.body.insertAdjacentHTML('beforeend',`<div class="page"><h1>${title||'Vergleich der drei Varianten'}<small>${root.dataset.theme} · Dichte ${root.dataset.density} · Karte ${q.get('w')||400} px breit</small></h1>
   <div class="cmp"><div></div>${['a','b','c'].map(v=>`<div class="hd"><b>${NAME[v].split(' · ')[0]}</b>${NAME[v].split(' · ')[1]}</div>`).join('')}
   ${ids.map(row).join('')}</div></div>`);
}
