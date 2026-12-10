#!/usr/bin/env python3
"""Set GitHub Actions secrets via libsodium sealed box (PyNaCl)."""
import sys
import json
import urllib.request
from pathlib import Path
from nacl import encoding, public

owner, repo, name, value = sys.argv[1:5]
token = Path('/home/z/my-project/noosphere/.secrets/gh.token').read_text().strip()

req = urllib.request.Request(
    f'https://api.github.com/repos/{owner}/{repo}/actions/secrets/public-key',
    headers={'Authorization': f'Bearer {token}'},
)
with urllib.request.urlopen(req) as r:
    pk = json.load(r)

sealed = public.SealedBox(public.PublicKey(pk['key'].encode(), encoding.Base64Encoder()))
enc = sealed.encrypt(value.encode())
body = json.dumps({
    'encrypted_value': encoding.Base64Encoder.encode(enc).decode(),
    'key_id': pk['key_id'],
}).encode()

put = urllib.request.Request(
    f'https://api.github.com/repos/{owner}/{repo}/actions/secrets/{name}',
    data=body,
    method='PUT',
    headers={
        'Authorization': f'Bearer {token}',
        'Content-Type': 'application/json',
    },
)
with urllib.request.urlopen(put) as r:
    print(name, '->', r.status, 'OK' if r.status in (201, 204) else 'FAIL')
