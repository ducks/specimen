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
function bounded(settings,l){
  const width_px = Math.min(1200,l.width,Math.floor(l.pixels/48));
  const height_px = Math.min(settings.height_px || 280,l.height,Math.floor(l.pixels/width_px));
  return {...settings,size_px:Math.min(settings.size_px,l.size),width_px,height_px};
}
async function proof(box, settings) {
  const ticket = Symbol();
  box.ticket = ticket;
  box.textContent = 'Rendering…';
  try {
    settings=bounded(settings,await limits);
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
const command=$('#curl-command');
const copy=$('#copy-curl');
const statusLine=$('#copy-status');
if(copy){
  copy.hidden=false;
  copy.onclick=async()=>{
    const text=command.textContent;
    try {
      await navigator.clipboard.writeText(text);
      if(command.textContent===text)statusLine.textContent='Copied to clipboard.';
    } catch {
      const selection=window.getSelection();
      selection.selectAllChildren(command);
      statusLine.textContent='Command selected. Use Ctrl+C or ⌘C to copy.';
    }
  };
}
if(editor){
  function requestFor(row){
    const settings=Object.fromEntries(new FormData(editor));
    for(const k of ['size_px','line_height','tracking'])settings[k]=Number(settings[k]);
    const [family_id,style_id]=row.querySelector('select').value.split('/');
    return {family_id,style_id,...settings};
  }
  async function updateCommand(){
    if(!command)return;
    const l=await limits;
    const body=bounded(requestFor(editor.querySelector('.proof')),l);
    const origin=$('#family-api').dataset.origin;
    // Quoted heredoc prevents shell expansion. JSON escapes embedded newlines.
    command.textContent="curl -fsS '"+origin+"/v1/previews' --json @- <<'SPECIMEN'\n"+
      JSON.stringify(body,null,2)+"\nSPECIMEN";
    statusLine.textContent='';
  }
  async function render(){
    updateCommand();
    for(const row of all('.proof')) await proof(row.querySelector('.output'),requestFor(row));
  }
  editor.addEventListener('input',updateCommand);
  editor.onsubmit=e=>{e.preventDefault();render()};
  editor.onchange=e=>{if(e.target.tagName==='SELECT')render()};
  $('#invert').onclick=()=>{
    const {background:b,foreground:f}=editor.elements;
    [b.value,f.value]=[f.value,b.value];
    render();
  };
  render();
}
