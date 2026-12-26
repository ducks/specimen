class TypeSpecimen extends HTMLElement {
  static observedAttributes=['foundry','family','style','size','text']
  #controller
  #url
  #queued=false
  #schedule(){
    if(this.#queued)return
    this.#queued=true
    queueMicrotask(()=>{this.#queued=false; if(this.isConnected)this.#refresh()})
  }
  connectedCallback(){ this.#schedule() }
  attributeChangedCallback(){ if(this.isConnected && this.#controller) this.#schedule() }
  disconnectedCallback(){
    this.#controller?.abort()
    this.#controller=undefined
    if(this.#url) URL.revokeObjectURL(this.#url)
  }
  async #refresh(){
    this.disconnectedCallback()
    this.#controller=new AbortController()
    const {signal}=this.#controller
    const attr=name=>this.getAttribute(name)
    this.textContent='Rendering…'
    try{
      const origin=attr('foundry')||location.origin
      const u=new URL(origin)
      if(origin!==u.origin || !(u.protocol==='https:' ||
        (u.protocol==='http:' && ['localhost','127.0.0.1','[::1]'].includes(u.hostname)))) throw Error()
      const options={credentials:'omit',redirect:'error',referrerPolicy:'no-referrer',signal}
      const text=attr('text')||'Type specimen'
      const res=await fetch(origin+'/v1/previews',{...options,method:'POST',
        headers:{'Content-Type':'application/json'},body:JSON.stringify({
          family_id:attr('family'),style_id:attr('style')||'regular',size_px:Number(attr('size')||56),text
        })})
      if(!res.ok) throw Error()
      const {data}=await res.json()
      if(!/^[0-9a-f]{64}$/.test(data.preview_id)) throw Error()
      const png=await fetch(origin+'/v1/previews/'+data.preview_id,options)
      if(!png.ok || png.headers.get('Content-Type')!=='image/png') throw Error()
      const blob=await png.blob()
      if(signal.aborted)return
      const img=new Image()
      img.alt=text
      img.src=this.#url=URL.createObjectURL(blob)
      this.replaceChildren(img)
      if(data.warnings.length)this.append('Some glyphs are missing.')
    }catch{
      if(!signal.aborted)this.textContent='Preview unavailable.'
    }
  }
}
if(!customElements.get('type-specimen')) customElements.define('type-specimen',TypeSpecimen)
