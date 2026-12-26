"""End-to-end Linux tests against a disposable, loopback-only foundry."""
import concurrent.futures
import contextlib
import json
import os
from pathlib import Path
import socket
import statistics
import struct
import subprocess as sp
import tempfile
import time
import urllib.error
import urllib.request

binary = os.environ.get('BIN', 'target/debug/specimen')
tmp = tempfile.TemporaryDirectory()
root = Path(tmp.name)
cfg = root/'specimen.toml'
with socket.socket() as sock:
    sock.bind(('127.0.0.1', 0))
    port = sock.getsockname()[1]
origin = f'http://127.0.0.1:{port}'
base = Path('examples/foundry.toml').read_text().replace('47391', str(port))
cfg.write_text(base)
sp.run(['sh','examples/seed.sh'], check=True, env=dict(os.environ,CONFIG=str(cfg)))
secret_text = 'Private-'+os.urandom(6).hex()
preview = dict(family_id='sans',style_id='regular',text=secret_text)

def cli(*args, stdin='', fails=False):
    p=sp.run([binary,'--config',cfg,*args],capture_output=True,input=stdin,text=True,timeout=15)
    assert (p.returncode!=0)==fails, (args,p.stderr)
    return p.stdout.strip()

def req(path, body=None,status=200,key=None,headers=None):
    h={'Content-Type':'application/json',**(headers or {})}
    if key:h['Authorization']='Bearer '+key
    if body is not None and not isinstance(body,bytes):body=json.dumps(body).encode()
    try:
        r=urllib.request.urlopen(urllib.request.Request(origin+path,body,h),timeout=12)
    except urllib.error.HTTPError as e:
        r=e
    data=r.read()
    if r.status==429:
        assert r.headers['Retry-After']==('1' if b'"busy"' in data else '60')
    assert r.status==status,(path,r.status,data[:150])
    assert 'no-store' in r.headers['Cache-Control']
    assert not data.startswith((b'OTTO',b'wOFF',b'wOF2',b'\0\1\0\0'))
    assert bytes(str(root),'utf8') not in data and b'.private' not in data
    if 'json' in r.headers['Content-Type']:
        return json.loads(data)['error' if status>=400 else 'data']
    return data

def post(d=preview,status=201,**kw):
    return req('/v1/previews',d,status,**kw)

@contextlib.contextmanager
def serve(proxy=None,**settings):
    data=base if not proxy else f'trusted_proxy="{proxy}"\n'+base
    for k,v in settings.items():
        data='\n'.join(f'{k}={v}' if line.startswith(k+'=') else line for line in data.splitlines())
    cfg.write_text(data)
    p=sp.Popen([binary,'--config',cfg,'serve'],stdout=sp.PIPE,stderr=sp.STDOUT)
    try:
        for _ in range(100):
            try:
                if req('/readyz')['ok']: break
            except OSError: time.sleep(.025)
        else: raise RuntimeError('startup failed')
        yield
    finally:
        p.terminate()
        logs=p.communicate(timeout=3)[0]
        assert secret_text.encode() not in logs and key.encode() not in logs
        cfg.write_text(base)

def policy(name,access):
    manifest=json.loads(Path('fixtures/v1/mono.json').read_text())
    manifest.update(id=name,access=access)
    path=root/(name+'.json')
    path.write_text(json.dumps(manifest))
    cli('import',path,'fixtures/v1/DejaVuSansMono.ttf','--yes')

policy('hidden','disabled')
policy('locked','authenticated')
policy('listed','catalog')
key=cli('issue','locked')
assert key.encode() not in (root/'.private/catalog.sqlite').read_bytes()
link=root/'link'
link.symlink_to(Path('fixtures/v1/DejaVuSansMono.ttf').resolve())
cli('import','fixtures/v1/mono.json',link,'--dry-run',fails=True)
assert 'glyphs' in cli('import','fixtures/v1/mono.json','fixtures/v1/DejaVuSansMono.ttf','--dry-run')
cli('discover','http://example.org',fails=True)
cli('discover',origin+'/elsewhere',fails=True)

with serve():
    discovery=json.loads(cli('discover',origin))
    assert discovery['version']=='20261226'
    assert req('/v1/foundry',headers={'Specimen-Version':discovery['version']})['id']==origin
    req('/v1/foundry',headers={'Specimen-Version':'0.1'},status=400)
    assert b'href="/docs"' in req('/')
    assert b"/compare?left=cardo" in req("/family/cardo") and b"Editorial" in req("/compare")
    assert b'/v1/previews' in req(discovery['links']['docs'])
    assert b"version: '20261226'" in req(discovery['links']['openapi'])
    for schema in ['Limits','Family','Proof','Preview']:
        path='/schemas/'+schema+'.json'
        with urllib.request.urlopen(origin+path) as response:
            assert json.load(response)==json.loads(Path(path[1:]).read_text())
    req('/schemas/Cargo.toml',status=404)
    assert json.loads(cli('inspect',origin,'sans'))['id']=='sans'
    assert json.loads(cli('search',origin,'--query','serif'))['items']
    assert len(req('/v1/families?supports=Arab')['items'])==1
    page=req('/v1/families?limit=2')
    assert len(page['items'])==2
    assert req('/v1/families?cursor='+page['next_cursor'])['items'][0]['id']>page['items'][-1]['id']
    assert len(req('/v1/families/sans/styles'))==2
    assert b'copy-curl' in req('/family/sans') and b'/v1/families/sans/styles' in req('/family/sans')
    assert b'Family metadata' in req('/family/listed') and b'scoped bearer key' in req('/family/locked')
    for route in ['/','/family/sans','/compare','/app.js','/style.css','/healthz','/v1/foundry','/v1/capabilities']:
        assert req(route)
    for route in ['/v1/families/hidden','/../specimen.toml','/%2e%2e/.private/catalog.sqlite','/fixtures/v1/DejaVuSans.ttf','/v1/previews/nope']:
        req(route,status=404)
    req('/v2/families',status=400)
    req('/healthz',headers={'Specimen-Version':'1.0'},status=400)
    post(status=415,headers={'Content-Type':'text/plain'})
    post(status=403,headers={'Origin':'https://invalid.example'})
    post(b'x'*17000,413)
    post(b'{"text":"\xff"}',400)
    post(dict(preview,path='/etc/passwd'),400)
    for invalid in [dict(text='A'*181),dict(text='\0'),dict(text=''.join(map(chr,range(65,140)))),dict(size_px=999),dict(width_px=1600,height_px=800),dict(tracking=99),dict(foreground='#abcd'),dict(features={'test':True}),dict(format='svg'),dict(family_id='../a')]:
        post(dict(preview,**invalid),422)
    assert post(dict(preview,axes={'wght':500}),422)['code']=='unsupported_axis'
    post(dict(preview,style_id='fake'),404)
    post(dict(preview,family_id='hidden'),404)
    post(dict(preview,family_id='listed'),403)
    locked=dict(preview,family_id='locked')
    post(locked,401)
    post(locked,401,key='bad')
    post(status=401,key=key)
    post(locked,key=key)
    cli('revoke',key.split('.')[0])
    post(locked,401,key=key)
    proof=post()
    png=req('/v1/previews/'+proof['preview_id'])
    assert png[:8]==b'\x89PNG\r\n\x1a\n' and struct.unpack('>II',png[16:24])==(1000,300)
    assert post(dict(preview,text='\U0010ffff'))['warnings']==['missing_glyph']
    cli('preview',origin,'sans','regular','--out',root/'test.png',stdin=secret_text)
    assert png==(root/'test.png').read_bytes()
    messages=[dict(id=1,method='initialize'),dict(id=2,method='tools/list')]
    for name,args in [('compare_previews',dict(preview=preview,family_id='serif',style_id='italic')),('get_family',dict(family_id='https://example.org')),('fetch',{})]:
        messages.append(dict(id=len(messages)+1,method='tools/call',params=dict(name=name,arguments=args)))
    replies=[json.loads(s)['result'] for s in cli('mcp',origin,stdin=''.join(json.dumps(dict(r,jsonrpc='2.0'))+'\n' for r in messages)).splitlines()]
    assert len(replies[1]['tools'])==7 and all(r['isError'] for r in replies[3:])
    proofs=json.loads(replies[2]['content'][0]['text'])
    assert len(proofs)==2 and req(proofs[0]['url'].removeprefix(origin))!=req(proofs[1]['url'].removeprefix(origin))
    print('catalog, policy, CLI, MCP and raster retrieval passed')

with serve(ttl_seconds=1,per_minute=1):
    pid=post()['preview_id']
    post(status=429)
    time.sleep(1.05)
    req('/v1/previews/'+pid,status=404)
alice={'X-Specimen-Client-IP':'192.0.2.1'}
bob={'X-Specimen-Client-IP':'192.0.2.2'}
with serve(per_minute=1):
    post(headers=alice)
    post(headers=bob,status=429)
with serve(proxy='127.0.0.1',per_minute=1,reads_per_minute=2):
    req('/.well-known/specimen.json',headers=alice)
    req('/v1/families',headers=alice)
    req('/v1/families/sans',headers=alice,status=429)
    req('/v1/families/sans',headers=bob)
    first=post(headers=alice)
    post(headers={**alice,'X-Forwarded-For':'192.0.2.3'},status=429)
    post(headers=bob)
    assert req('/v1/previews/'+first['preview_id'],headers=alice)
    assert req('/readyz',headers=alice)['ok']
key=cli('issue','sans')
with serve(proxy='127.0.0.1',per_minute=1,key_per_minute=2):
    post(headers=alice)
    post(key=key,headers=alice)
    post(key=key,headers=alice)
    post(key=key,headers=bob,status=429)
    post(headers=bob)
with serve(proxy='127.0.0.1',global_per_minute=2):
    post(key='invalid',headers=alice,status=401)
    post(headers=alice)
    post(key=key,headers=bob)
    post(headers=bob,status=429)
    post(key=key,headers=alice,status=429)
    assert req('/v1/families',headers=bob)
with serve(per_minute=1,key_per_minute=1):
    post(key='bad',status=401)
    post(b'bad',status=400)
    post(status=429)
print('trusted proxy, per-IP, read, keyed, invalid attempt and global quotas passed')
with serve(timeout_ms=1):
    post(status=504)
with serve(jobs=1):
    def attempt(_):
        try:post()
        except AssertionError as e:
            if "busy" in str(e):return 'busy'
            raise
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        assert 'busy' in list(pool.map(attempt,range(6)))
print('expiry, rate, timeout and concurrency passed')
with serve():
    def measure(_):
        start=time.monotonic()
        post(dict(preview,text='Office — café'))
        return (time.monotonic()-start)*1000
    start=time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        times=sorted(pool.map(measure,range(20)))
    print(f'20 POSTs, concurrency 2, 1000x300: {20/(time.monotonic()-start):.2f} proofs/s, median {statistics.median(times):.1f} ms, p95 {times[18]:.1f} ms')

flex='fixtures/v1/flex/'
record=json.loads(Path(flex+'family.json').read_text())
record['styles'][0]['axes'][0]['max']=9999
(root/'bad.json').write_text(json.dumps(record))
cli('import',root/'bad.json',flex+'face.ttf','--dry-run',fails=True)
with serve():
    style=req('/v1/families/roboto-flex/styles')[0]
    assert 'GRAD' in req('/v1/capabilities')['axes']
    def variable(axes,status=201):
        return post(dict(preview,family_id='roboto-flex',style_id='variable',text='Office',axes=axes),status)
    assert variable({'XTRA':400},422)['code']=='unsupported_axis'
    assert variable({'wght':950},422)['code']=='axis_out_of_range'
    def image_for(axes):
        proof=variable(axes)
        assert proof['axes']['wght']==axes.get('wght',400)
        return req('/v1/previews/'+proof['preview_id'])
    default=image_for({})
    for tag,value in [('wght',800),('wdth',60),('opsz',80),('GRAD',100),('slnt',-9)]:
        assert image_for({tag:value})!=default
    assert image_for(style['instances'][0]['axes'])!=default
print('variable axes, bounds, named instances, proof changes passed')
with serve():
    sheet=root/'pairs.html'
    sp.run(['python3','examples/pairings.py','--binary',binary,'--foundry',origin,
            '--offline','--name','Clay & Co','--out',sheet],check=True,timeout=30)
    report=sheet.read_text()
    assert report.count('data:image/png;base64,')==9 and report.count('license ↗')==6
    assert 'Clay &amp; Co' in report and '/v1/previews/' not in report
wizard=root/'wizard.toml'
sp.run([binary,'--config',wizard,'setup'],input='Ink\nhttps://example.com\n\n\nwizard-data\n',text=True,check=True)
draft=root/'draft.json'
font='fixtures/v1/DejaVuSans.ttf'
cli('draft','book','--out',draft,font)
manifest=json.loads(draft.read_text())
assert manifest['access']=='disabled' and manifest['name']=='DejaVu Sans'
cli('import',draft,font,'--yes',fails=True)
manifest.update(license='DejaVu',license_url='https://example.com/license',provenance='Test fixture')
draft.write_text(json.dumps(manifest))
cli('import',draft,font,'--yes')
cli('admin',stdin='book\nBook face\npublic\nv2\nyes\n')
assert 'book/style-1' in cli('doctor')
base='embed_origins=["https://shop.example"]\n'+base
with serve():
    assert b'playground' in req('/spec') and b'20261226' in req('/spec.md')
    sp.run(['python3','clients/conformance.py',origin],check=True)
    headers={'Origin':'https://shop.example'}
    post(headers=headers)
    post(headers=headers,key='invalid',status=403)
    req('/v1/families',headers=headers,status=403)
    with urllib.request.urlopen(urllib.request.Request(origin+'/v1/previews',method='OPTIONS',headers=headers)) as r:
        assert r.status==204 and r.headers['Access-Control-Allow-Origin']==headers['Origin']
