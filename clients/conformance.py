"""Check the public subset against a running implementation."""
import argparse
import json
import struct
from urllib.error import HTTPError
from specimen import Specimen


def check(condition, label):
    if not condition:
        raise ValueError(label)


def run(origin):
    api=Specimen(origin)
    discovery=api.discover()
    for name in ('foundry','capabilities'):
        check(api._read('/v1/'+name)==discovery[name], name)
    limits=discovery['capabilities']['limits']
    page=api.search(limit=10)
    for _ in range(100):
        family=next((f for f in page['items'] if f['access']=='public'),None)
        if family or not page.get('next_cursor'):
            break
        page=api.search(limit=10,cursor=page['next_cursor'])
    check(family,'Need a public family')
    key=family['id']
    check(api.family(key)==family,'family lookup')
    check(api._read('/v1/families/'+key+'/styles')==family['styles'],'styles')
    style=family['styles'][0]['id']
    settings=dict(width_px=64,height_px=48,size_px=min(limits['size'],24))
    proof=api.preview(key,style,'A',**settings)
    check(proof['media_type']=='image/png' and 'text' not in proof,'proof metadata')
    check(struct.unpack('>II',api.png(proof)[16:24])==(64,48),'PNG dimensions')
    try:
        api.preview(key,style,'',**settings)
    except HTTPError as e:
        check(e.code==422 and json.load(e)['error']['code']=='invalid_text','error contract')
    else:
        raise ValueError('Empty text accepted')
    print('Discovery, public catalog, render, PNG and validation checks passed')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('origin')
    run(parser.parse_args().origin)
