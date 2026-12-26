export type Style = {id:string; name:string; version:string; axes?:Axis[]}
export type Axis = {tag:string; min:number; default:number; max:number}
export type Family = {
  id:string; name:string; styles:Style[]; license_url:string; purchase_url?:string
  access:'catalog'|'public'|'authenticated'
}
export type Preview = {
  family_id:string; style_id:string; text:string; size_px?:number
  width_px?:number; height_px?:number; foreground?:string; background?:string
  axes?:Record<string,number>; tracking?:number; line_height?:number
  align?:'left'|'center'|'right'; direction?:'ltr'|'rtl'; language?:string
}
export type Proof = Required<Pick<Preview,'family_id'|'style_id'|'width_px'|'height_px'>> & {
  url:string; preview_id:string; expires_at:number; warnings:string[]
}

export class Specimen {
  readonly origin:string
  #key?:string
  constructor(origin:string, key?:string){
    const u = new URL(origin)
    if (origin!==u.origin || !(u.protocol==='https:' ||
      (u.protocol==='http:' && ['127.0.0.1','localhost','[::1]'].includes(u.hostname))))
      throw Error('Expected HTTPS origin or loopback HTTP')
    this.origin=origin
    this.#key=key
  }
  async #read(path:string, preview?:Preview){
    const headers:Record<string,string>={'Specimen-Version':'20261226'}
    if(preview){
      headers['Content-Type']='application/json'
      if(this.#key) headers.Authorization='Bearer '+this.#key
    }
    const res=await fetch(this.origin+path,{method:preview?'POST':'GET', headers,
      body:JSON.stringify(preview), redirect:'error', credentials:'omit', signal:AbortSignal.timeout(10000)})
    if(!res.ok) throw Error('Specimen HTTP '+res.status)
    return res
  }
  async discover(){
    const {data}=await (await this.#read('/.well-known/specimen.json')).json()
    if(data.version!=='20261226'||data.api_base!==this.origin+'/v1') throw Error('Incompatible discovery')
    return data
  }
  async search(filters:Record<string,string>={}):Promise<{items:Family[],next_cursor?:string}>{
    return (await (await this.#read('/v1/families?'+new URLSearchParams(filters))).json()).data
  }
  async family(id:string):Promise<Family>{
    if(!/^[a-z0-9][a-z0-9-]{0,63}$/.test(id)) throw Error('Invalid ID')
    return (await (await this.#read('/v1/families/'+id)).json()).data
  }
  async preview(input:Preview):Promise<Proof>{
    const {data}=await (await this.#read('/v1/previews',input)).json()
    if(data.family_id!==input.family_id||data.style_id!==input.style_id) throw Error('Unexpected proof')
    return data
  }
  async png(proof:Proof){
    const path='/v1/previews/'+proof.preview_id
    if(!/^[a-f0-9]{64}$/.test(proof.preview_id)||proof.url!==this.origin+path) throw Error('Invalid proof')
    const res=await this.#read(path)
    if(res.headers.get('Content-Type')!=='image/png') throw Error('Expected PNG')
    return new Uint8Array(await res.arrayBuffer())
  }
}
