"""Dependency-free Python client for Specimen 20261226."""
import json
import re
from urllib import request, parse


class Direct(request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


class Specimen:
    def __init__(self, origin, key=None):
        url = parse.urlsplit(origin)
        if (not url.hostname or origin != f'{url.scheme}://{url.netloc}' or '@' in origin
                or '\\' in origin or any(c.isspace() for c in origin)
                or not (url.scheme == 'https' or url.scheme == 'http'
                        and url.hostname in ('127.0.0.1', 'localhost', '::1'))):
            raise ValueError('Use an HTTPS origin or local development server')
        self.origin, self.key = origin, key
        self.http = request.build_opener(Direct(), request.ProxyHandler({}))

    def _read(self, path, data=None, image=False):
        req = request.Request(self.origin+path, headers={'Specimen-Version':'20261226'})
        if data is not None:
            req.data = json.dumps(data, ensure_ascii=False).encode()
            req.add_header('Content-Type','application/json')
            if self.key:
                req.add_header('Authorization','Bearer '+self.key)
        limit = (10 if image else 1)*1024**2
        with self.http.open(req, timeout=10) as response:
            body = response.read(limit+1)
            if len(body)>limit:
                raise ValueError('Response too large')
            if image:
                if response.headers.get_content_type()!='image/png' or not body.startswith(b'\x89PNG\r\n\x1a\n'):
                    raise ValueError('Expected PNG')
                return body
            return json.loads(body)['data']

    def discover(self):
        data = self._read('/.well-known/specimen.json')
        if data['version']!='20261226' or data['api_base']!=self.origin+'/v1':
            raise ValueError('Incompatible discovery')
        return data

    def search(self, **filters):
        return self._read('/v1/families?'+parse.urlencode(filters))

    def family(self, key):
        if not re.fullmatch('[a-z0-9][a-z0-9-]{0,63}',key):
            raise ValueError('Invalid family')
        return self._read('/v1/families/'+key)

    def preview(self, family_id, style_id, text, **settings):
        proof = self._read('/v1/previews',dict(settings,family_id=family_id,style_id=style_id,text=text))
        if (proof['family_id'],proof['style_id']) != (family_id,style_id):
            raise ValueError('Unexpected proof')
        return proof

    def png(self, proof):
        key = proof['preview_id']
        if not re.fullmatch('[0-9a-f]{64}',key) or proof['url']!=self.origin+'/v1/previews/'+key:
            raise ValueError('Invalid proof URL')
        return self._read('/v1/previews/'+key,image=True)
