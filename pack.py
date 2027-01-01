"""Pack app/ plus the built binary into a webOS package: pack.py <binary> [--public]
--public leaves out config.json (your server address) and adds the Homebrew Channel manifest, both in release/public/."""
import hashlib, io, json, os, shutil, sys, tarfile, time
PUBLIC, REPO = '--public' in sys.argv, 'https://github.com/NiIZen/cherryfin'
info = json.load(open('app/appinfo.json', encoding='utf-8'))
ID, VER, now = info['id'], info['version'], int(time.time())
base = f'usr/palm/applications/{ID}'
files = {f'{base}/{n}': open(f'app/{n}', 'rb').read() for n in os.listdir('app') if n not in ('config.example.json', *(['config.json'] if PUBLIC else []))}
files |= {f'{base}/licenses/{n}': open(p, 'rb').read() for n, p in (('GPL-3.0.txt', 'LICENSE'), ('Inter-OFL.txt', 'fonts/LICENSE'), ('third-party.md', 'THIRD-PARTY.md'))}
files[f'{base}/{info["main"]}'] = open(sys.argv[1], 'rb').read()
files[f'usr/palm/packages/{ID}/packageinfo.json'] = json.dumps({'id': ID, 'version': VER, 'app': ID}).encode()

def targz(files):
    buf, dirs = io.BytesIO(), set()
    with tarfile.open(fileobj=buf, mode='w:gz', format=tarfile.GNU_FORMAT) as t:
        def add(name, data=None):
            ti = tarfile.TarInfo('./' + name); ti.mtime = now; ti.uname = ti.gname = 'root'
            if data is None: ti.type = tarfile.DIRTYPE; ti.mode = 0o1777 if name == f'{base}/data' else 0o755; t.addfile(ti)
            else: ti.size = len(data); ti.mode = 0o755 if name.endswith('/' + info['main']) else 0o644; t.addfile(ti, io.BytesIO(data))
        for name, data in files.items():
            parts = name.split('/')[:-1]
            for i in range(1, len(parts) + 1):
                d = '/'.join(parts[:i])
                if d not in dirs: dirs.add(d); add(d)
            add(name, data)
        if any(n.startswith(base + '/') for n in files): add(f'{base}/data')  # writable for the app's own user
    return buf.getvalue()

folder = 'release/public' if PUBLIC else 'release'
os.makedirs(folder, exist_ok=True)
def pack(i, files, arch):
    data = targz(files)
    control = targz({'control': (f'Package: {i["id"]}\nVersion: {VER}\nSection: misc\nPriority: optional\nArchitecture: {arch}\nInstalled-Size: {len(data) // 1024}\n'
        f'Maintainer: {i["vendor"]}\nDescription: {i["title"]}\nwebOS-Package-Format-Version: 2\nwebOS-Packager-Version: 1.0.0\n').encode()})
    out = f'{folder}/{i["id"]}_{VER}_{arch}.ipk'
    with open(out, 'wb') as f:
        f.write(b'!<arch>\n')
        for name, body in [('debian-binary', b'2.0\n'), ('control.tar.gz', control), ('data.tar.gz', data)]:
            f.write(f"{name:<16}{now:<12}{0:<6}{0:<6}{'100644':<8}{len(body):<10}`\n".encode() + body + b'\n' * (len(body) % 2))
    print(out, os.path.getsize(out), 'bytes'); return out
# The window for trailers is an app of its own: a native one cannot show a web page, and a package registers only one app.
second = json.load(open('trailer/appinfo.json', encoding='utf-8')); assert second['version'] == VER and second['id'] == ID + '.trailer'
window = {f'usr/palm/applications/{second["id"]}/{n}': open(f'trailer/{n}', 'rb').read() for n in os.listdir('trailer')} | {f'usr/palm/packages/{second["id"]}/packageinfo.json': json.dumps({'id': second['id'], 'version': VER, 'app': second['id']}).encode()}
made = [(info, pack(info, files, 'arm')), (second, pack(second, window, 'all'))]
if PUBLIC:
    shutil.copy('docs/icon160.png', folder); raw = REPO.replace('github.com', 'raw.githubusercontent.com') + '/main/docs/icon160.png'; listed = []
    for i, out in made:
        body = open(out, 'rb').read()
        # Size and checksum only fit this exact package.
        m = {'id': i['id'], 'version': VER, 'type': i['type'], 'title': i['title'], 'appDescription': i['appDescription'],
            'iconUri': f'{REPO}/releases/latest/download/icon160.png', 'sourceUrl': REPO, 'rootRequired': False, 'ipkUrl': os.path.basename(out),
            'ipkHash': {'sha256': hashlib.sha256(body).hexdigest()}, 'ipkSize': len(body)}
        json.dump(m, open(f'{folder}/{i["id"]}.manifest.json', 'w', newline='\n'), indent=2)
        m = m | {'ipkUrl': f'{REPO}/releases/download/v{VER}/{os.path.basename(out)}', 'iconUri': raw}
        listed.append({'id': i['id'], 'title': i['title'], 'iconUri': raw, 'shortDescription': i['appDescription'] + '. Tested on one TV only: LG OLED C3 (2023), webOS 26.', 'manifest': m})
    # The list the Homebrew Channel reads after "Add repository"; commit it only once the release is online.
    json.dump({'paging': {'page': 1, 'count': len(listed), 'maxPage': 1, 'itemsTotal': len(listed)}, 'packages': listed}, open('homebrew.json', 'w', newline='\n'), indent=2)
