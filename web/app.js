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
  let queue=Promise.resolve();
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) if(entry.isIntersecting) {
      const el = entry.target, card = el.closest('article');
      observer.unobserve(el);
      queue=queue.then(()=>proof(el,{family_id:card.dataset.id, style_id:el.dataset.style,text:el.dataset.text,
        height_px:226,size_px:144,align:'center',foreground:colors[cards.indexOf(card)%3],background:'#1c1e1c'}));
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
function axisValues(row){
  return Object.fromEntries([...row.querySelectorAll('[data-axis]')].map(e=>[e.dataset.axis,Number(e.value)]));
}
function axisControls(row){
  const face=row.querySelector('.face');
  const box=row.querySelector('.axes');
  const setup=()=>{
    box.replaceChildren();
    const selected=face.selectedOptions[0].dataset;
    const labels={wght:'Weight',wdth:'Width',opsz:'Optical size',slnt:'Slant',GRAD:'Grade',ital:'Italic'};
    const instances=JSON.parse(selected.instances);
    const preset=document.createElement('select');
    const sliders=[];
    if(instances.length){
      const label=document.createElement('label');
      label.append('Named instance',preset);
      preset.add(new Option('Custom',''));
      instances.forEach((item,i)=>preset.add(new Option(item.name,i)));
      box.append(label);
    }
    for(const axis of JSON.parse(selected.axes)){
      const wrap=document.createElement('label');
      const slider=document.createElement('input');
      const value=document.createElement('output');
      Object.assign(slider,{type:'range',min:axis.min,max:axis.max,step:'any',value:axis.default});
      slider.dataset.axis=axis.tag;
      const sync=()=>{value.value=String(Number(slider.value).toFixed(2).replace(/\.?0+$/,''))};
      slider.oninput=()=>{preset.value='';sync()};
      sliders.push({slider,axis,sync});
      wrap.append((labels[axis.tag]||axis.tag)+' ',value,slider);
      box.append(wrap);
      sync();
    }
    preset.onchange=()=>{
      if(!preset.value)return;
      for(const {slider,axis,sync} of sliders){
        slider.value=instances[Number(preset.value)].axes[axis.tag]??axis.default;
        sync();
      }
      row.dispatchEvent(new Event('input',{bubbles:true}));
    };
  };
  face.addEventListener('change',setup);
  setup();
}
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
  const params=new URLSearchParams(location.search);
  if(location.pathname==='/compare'){
    all('.face').forEach((face,i)=>{
      const id=params.get(i?'right':'left');
      const choice=[...face.options].find(opt=>opt.value.split('/')[0]===id);
      if(choice)face.value=choice.value;
    });
  }
  const layouts={
    Editorial:['A walk along the coast\nAt low tide the path opens onto a shelf\nof dark stone, worn smooth by the sea.',42,0,1.35,'left','#221c19','#f5ecdb'],
    Branding:['Forma Studio',108,1,1,'center','#e6efd5','#163e34'],
    Poster:['NIGHT SHIFT\nOPEN 24H',100,4,1,'center','#191716','#ff684b'],
    Interface:['Workspace     /     Settings\nNotifications                          On\nSave changes',36,0,1.65,'left','#e8eaff','#232a42']
  };
  for(const button of all('[data-layout]'))button.onclick=()=>{
    const fields=['text','size_px','tracking','line_height','align','foreground','background'];
    layouts[button.dataset.layout].forEach((value,i)=>editor.elements[fields[i]].value=value);
    editor.elements.size_px.value=Math.min(editor.elements.size_px.value,editor.elements.size_px.max);
    render();
  };
  all('.proof').forEach(axisControls);
  function requestFor(row){
    const settings=Object.fromEntries(new FormData(editor));
    for(const k of ['size_px','line_height','tracking'])settings[k]=Number(settings[k]);
    const [family_id,style_id]=row.querySelector('select').value.split('/');
    return {family_id,style_id,...settings,axes:axisValues(row)};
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
  editor.onchange=e=>{if(e.target.matches('select,[data-axis]'))render()};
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
