const $ = s => document.querySelector(s);
const all = s => [...document.querySelectorAll(s)];
async function api(path, body) {
  const res = await fetch('/v1/' + path, body && {
    method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify(body)
  });
  const data = await res.json();
  if (res.status === 429) {
    const reason = data.error.code === 'busy' ? 'Renderer busy' : 'Rate limit reached';
    throw Error(reason + '. Try again in ' + res.headers.get('Retry-After') + 's.');
  }
  if (!res.ok) throw Error(data.error.code.replaceAll('_',' '));
  return data.data;
}
const limits = api('capabilities').then(c => c.limits);
async function proof(box, settings) {
  const ticket = Symbol();
  box.ticket = ticket;
  box.textContent = 'Rendering…';
  try {
    const l = await limits;
    settings.size_px = Math.min(settings.size_px,l.size);
    settings.width_px = Math.min(1200,l.width,Math.floor(l.pixels/48));
    settings.height_px = Math.min(settings.height_px || 280,l.height,Math.floor(l.pixels/settings.width_px));
    const data = await api('previews',settings);
    if(box.ticket !== ticket) return;
    const img = new Image();
    img.alt = settings.text;
    img.onerror = () => { if (box.ticket === ticket) box.textContent='Proof expired. Render again.' };
    img.src = '/v1/previews/' + data.preview_id;
    box.replaceChildren(img);
    if (data.warnings.length) box.append('Some glyphs are missing.');
  } catch(e) {
    if(box.ticket===ticket) box.textContent = 'Preview unavailable · '+e.message;
  }
}
const filter = $('#filter');
if (filter) {
  const cards = all('article');
  const colors = ['#c9f78e','#ebdeff','#ffc5a5'];
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) if(entry.isIntersecting) {
      const el = entry.target, card = el.closest('article');
      observer.unobserve(el);
      proof(el,{family_id:card.dataset.id, style_id:el.dataset.style,text:el.dataset.text,
        height_px:226,size_px:144,align:'center',foreground:colors[cards.indexOf(card)%3],background:'#1c1e1c'});
    }
  });
  all('.sample').forEach(el => observer.observe(el));
  let run = 0;
  async function search() {
    const seq=++run, ids=new Set(), q=new URLSearchParams(new FormData(filter));
    try {
      let page;
      do {
        page=await api('families?'+q);
        if(seq!==run)return;
        page.items.forEach(f=>ids.add(f.id));
        q.set('cursor',page.next_cursor);
      } while(page.next_cursor);
      cards.forEach(el=>el.hidden=!ids.has(el.dataset.id));
      $('#empty').textContent='No matching families.';
      $('#empty').hidden=ids.size>0;
    } catch {
      $('#empty').textContent='Search unavailable.';
      $('#empty').hidden=false;
    }
  }
  filter.onsubmit=e=>{e.preventDefault();search()};
  filter.onchange=search;
  filter.querySelector('input').oninput=search;
}
const editor=$('#editor');
if(editor){
  async function render(){
    const settings=Object.fromEntries(new FormData(editor));
    for(const k of ['size_px','line_height','tracking'])settings[k]=Number(settings[k]);
    for(const row of all('.proof')){
      const [family_id,style_id]=row.querySelector('select').value.split('/');
      await proof(row.querySelector('.output'),{...settings,family_id,style_id});
    }
  }
  editor.onsubmit=e=>{e.preventDefault();render()};
  editor.onchange=e=>{if(e.target.tagName==='SELECT')render()};
  $('#invert').onclick=()=>{
    const {background:b,foreground:f}=editor.elements;
    [b.value,f.value]=[f.value,b.value];
    render();
  };
  render();
}

const playground=$('#playground');
if(playground){
  const endpoint=$('#endpoint'), example=$('#example'), request=$('#request');
  const output=$('#response'), result=$('#result');
  example.onchange=()=>{
    const [family_id,style_id]=example.value.split('/');
    request.value=JSON.stringify({family_id,style_id,text:'Good things take time.'},null,2);
  };
  example.onchange();
  endpoint.onchange=()=>$('#payload').hidden=endpoint.value!=='previews';
  endpoint.onchange();
  playground.onsubmit=async event=>{
    event.preventDefault();
    const button=playground.querySelector('button');
    button.disabled=true;
    result.replaceChildren();
    output.textContent='Sending…';
    try{
      const post=endpoint.value==='previews';
      const response=await fetch('/v1/'+endpoint.value,post?{
        method:'POST',headers:{'Content-Type':'application/json'},body:request.value
      }:undefined);
      const json=await response.json();
      output.textContent='HTTP '+response.status+'\n'+JSON.stringify(json,null,2);
      if(response.ok && post){
        const img=new Image();
        img.alt='Rendered proof';
        img.src='/v1/previews/'+json.data.preview_id;
        result.append(img);
      }
    }catch{output.textContent='Could not read the API response.'}
    finally{button.disabled=false}
  };
}
