"""The invented collection as a Jellyfin server: demo.py <port> <secondsToRun> [manual]"""
import http.server, io, json, os, random, sys, threading, time
from urllib.parse import urlparse, parse_qs
from PIL import Image
HERE = os.path.dirname(os.path.abspath(__file__)); ART = os.path.join(HERE, '..', 'film', 'out')
D = json.load(open(os.path.join(HERE, '..', 'film', 'data.json'))); PP, RR = D['people'], D['roles']; MIN = 600000000
def utc(t=None): return time.strftime('%Y-%m-%dT%H:%M:%S.0000000Z', time.gmtime(t or time.time()))
FAV, SEEN = set('m0 m28 m30 m43 m38 x0 x5'.split()), set(f'm{n}' for n in range(48) if n % 7 in (2, 5)); POS = {'m1': 52, 'm28': 81, 'm38': 23, 'm23': 64}
AGE = {0: '0+', 6: '6+', 12: '12+', 16: '16+'}
def cast(x):
    n = x['seed']; l = [n % 24, (n * 5 + 7) % 24, (n + 3) % 24, (n * 7 + 11) % 24, (n * 3 + 5) % 24, (n * 11 + 2) % 24]; l = list(dict.fromkeys(l))
    o = [{'Id': f'p{p}', 'Name': PP[p], 'Role': RR[(n + i * 5) % 16], 'Type': 'Actor', 'PrimaryImageTag': 'x'} for i, p in enumerate(l)]
    d = (n * 13 + 1) % 24; return o + [{'Id': f'p{d}', 'Name': PP[d], 'Role': '', 'Type': 'Director', 'PrimaryImageTag': 'x'}]
def media(x): return [{'Id': 's' + x['id'], 'Bitrate': 62000000, 'Size': 48 * 10**9, 'Container': 'mkv', 'DefaultAudioStreamIndex': 1, 'MediaStreams': [
    {'Type': 'Video', 'Index': 0, 'Codec': 'hevc', 'Width': 3840, 'Height': 2160, 'VideoRangeType': 'DOVIWithHDR10'}, {'Type': 'Audio', 'Index': 1, 'Codec': 'truehd', 'Channels': 8, 'DisplayTitle': 'English - TrueHD Atmos - 7.1', 'Language': 'eng'},
    {'Type': 'Audio', 'Index': 2, 'Codec': 'eac3', 'Channels': 6, 'DisplayTitle': 'Spanish - Dolby Digital+ - 5.1', 'Language': 'spa'}, {'Type': 'Subtitle', 'Index': 3, 'Codec': 'subrip', 'IsTextSubtitleStream': True, 'IsExternal': True, 'Language': 'eng', 'DisplayTitle': 'English'}]}]
WISH = D['wishes']; SERIES = {w['of']: n for n, w in enumerate(WISH) if w['of']}
def ids(x): return {'ProviderIds': {'Tmdb': str(5000 + int(x['id'][1:])), **({'TmdbCollection': str(100 + SERIES[x['id']])} if x['id'] in SERIES else {})}} if x['id'][0] == 'm' else {}
def seerr(p, q):
    f = lambda w: {'id': 8000 + int(w['id'][2:]), 'mediaType': 'movie', 'title': w['title'], 'overview': w['text'], 'releaseDate': f"{w['year']}-05-01", 'posterPath': f"/P-{w['id']}.jpg"}
    if p.endswith('/auth/me'): return {'id': 1}
    here = 5 if HERE_NOW or time.time() - BORN > READY else 3
    if p.endswith('/request'): return {'results': [] if READY > 1e8 and not ASKED else [{'type': 'movie', 'status': 2, 'media': {'tmdbId': 8005, 'status': here}}]}
    if p.endswith('/movie/8005'): return f(WISH[5]) | {'mediaInfo': {'status': here}}
    if '/collection/' in p: k = WISH[int(p.rsplit('/', 1)[1]) - 100]; o = MAP[k['of']]; return {'name': o['title'] + ' Collection', 'parts': [{'id': 5000 + int(o['id'][1:]), 'mediaType': 'movie', 'title': o['title'], 'releaseDate': f"{o['year']}-05-01"}, f(k)]}
    if p.endswith('/search'):
        t = q.get('query', [''])[0].lower(); own = [{'id': 5000 + int(m['id'][1:]), 'mediaType': 'movie', 'title': m['title'], 'releaseDate': f"{m['year']}-05-01", 'mediaInfo': {'status': 5, 'jellyfinMediaId': m['id']}} for m in D['movies'] if t in m['title'].lower()]
        return {'results': [f(w) for w in WISH if t in w['title'].lower()] + own}
    return {'results': []}
def base(x): return ids(x) | {'Id': x['id'], 'Name': x['title'], 'SortName': x['title'].lower().removeprefix('the ').removeprefix('a '), 'ProductionYear': x['year'], 'PremiereDate': f"{x['year']}-{1 + x['seed'] % 12:02}-14T00:00:00.0000000Z", 'Genres': x['genres'], 'Overview': x['text'], 'OfficialRating': AGE[x['age']],
    'CommunityRating': x['score'], 'BackdropImageTags': ['x'], 'ImageTags': {'Primary': 'x', 'Logo': 'x'}, 'People': cast(x)}
def movie(x, full=True):
    i = x['id']; o = base(x) | {'Type': 'Movie', 'RunTimeTicks': x['mins'] * MIN, 'Trickplay': {'s' + i: {'320': {'Width': 320, 'Height': 134, 'TileWidth': 10, 'TileHeight': 10, 'ThumbnailCount': 588, 'Interval': 10000}}} if i == 'm0' else {}, 'UserData': {'PlaybackPositionTicks': POS.get(i, 0) * MIN, 'PlayedPercentage': 100 * POS.get(i, 0) / x['mins'], 'Played': i in SEEN and i not in POS, 'IsFavorite': i in FAV}}
    if full: o['MediaSources'] = media(x); o['Chapters'] = [{'StartPositionTicks': t * MIN, 'Name': n} for t, n in ((0, 'The Crossing'), (22, 'An Old Signal'), (48, 'Storm Warning'), (76, 'The Last Night'))]
    return o
def show(x): return base(x) | ({'ProviderIds': {'Imdb': 'tt0000001'}} if x['id'] == 'x0' else {}) | {'Type': 'Series', 'Status': 'Continuing', 'UserData': {'Played': False, 'UnplayedItemCount': x['seed'] % 5 + 2, 'IsFavorite': x['id'] in FAV}}
NAMES = ['Arrival', 'The Second Letter', 'Storm Warning', 'Low Tide', 'Old Friends', 'The Empty House', 'Nightfall', 'What the Sea Keeps']; ORDER = [(s, n) for s in (1, 2) for n in range(1, 9)]
TEXT = ['A stranger steps off the last ferry and asks for a house that burned down years ago.', 'A letter turns up with a stamp that has not been printed yet.', 'The harbour closes, the phones go dead and somebody is still out there.', 'What the water gives back at low tide does not belong to anyone in town.']
def episode(k, s, n):
    x = MAP[k]; i = f'e{k}_{s}_{n}'; at = {('x0', 1, 4): 21, ('x5', 2, 1): 35}.get((k, s, n), 0)
    return {'Id': i, 'Type': 'Episode', 'Name': NAMES[(n - 1 + (s - 1) * 3) % 8], 'SeriesName': x['title'], 'SeriesId': k, 'ParentIndexNumber': s, 'IndexNumber': n, 'RunTimeTicks': x['mins'] * MIN, 'ParentBackdropItemId': k, 'ParentLogoItemId': k, 'SeriesPrimaryImageTag': 'x', 'ImageTags': {'Primary': 'x'},
        'Overview': TEXT[(n + s) % 4], 'UserData': {'PlaybackPositionTicks': at * MIN, 'PlayedPercentage': 100 * at / x['mins'], 'Played': s == 1 and n < 4}, 'MediaSources': media(x)}
MAP = {x['id']: x for x in D['movies'] + D['shows']}; MV, SH = [movie(x) for x in D['movies']], [show(x) for x in D['shows']]
def thin(l): return [{k: v for k, v in m.items() if k not in ('MediaSources', 'Chapters', 'People')} for m in l]
SETS = [('c0', 'Beyond the Stars', 'm12 m16 m28 m32 m33 m47'), ('c1', 'By the Sea', 'm0 m2 m15 m36 m43'), ('c2', 'Cosy Evenings', 'm9 m20 m26 m30 m37'), ('c3', 'After Midnight', 'm3 m4 m13 m23 m24 m35'), ('c4', 'On the Road', 'm18 m25 m40 m44 m34')]
def watched():
    o = []; now = time.time()
    for n in range(74): m = dict(movie(D['movies'][(n * n + n * 3) % 48 if n % 3 else [0, 28, 1, 38, 8][n // 3 % 5]])); m['UserData'] = {'Played': True, 'LastPlayedDate': utc(now - 86400 * (n * 4.6 + 1) - 3600 * (n % 7))}; o.append(m)
    for n in range(120): k = ['x0', 'x0', 'x0', 'x1', 'x5', 'x2', 'x13'][n % 7]; e = episode(k, 1 + n % 2, n % 8 + 1) | {'Id': f'w{n}'}; e['UserData'] = {'Played': True, 'LastPlayedDate': utc(now - 86400 * (n * 2.9 + 12 * (n % 5)) - 5000)}; o.append(e)
    return o
def flex(a, b):  # one letter may be wrong
    a, b = a.lower(), b.lower()
    if a in b: return True
    for w in range(len(b)):
        for l in (len(a) - 1, len(a), len(a) + 1):
            c = b[w:w + l]; i = 0
            while i < min(len(a), len(c)) and a[i] == c[i]: i += 1
            if any(a[i + p:] == c[i + q:] for p, q in ((1, 1), (1, 0), (0, 1))) and len(a) > 4: return True
    return False
CACHE = {}
# The people of the house: name, portrait, own token. Nobody has a password here.
USERS = {'u1': ('Alex', 'p3'), 'u2': ('Mia', 'p4'), 'u3': ('Sam', 'p21'), 'u4': ('Guest', None)}
def user(i): n, p = USERS[i]; return {'Id': i, 'Name': n, 'HasPassword': False, **({'PrimaryImageTag': 'x'} if p else {})}
def face(i, size):
    im = Image.open(f'{ART}/P-{USERS[i][1]}.jpg').convert('RGB').crop((40, 110, 360, 430)).resize((size, size), Image.LANCZOS); o = io.BytesIO(); im.save(o, 'PNG'); return o.getvalue()
# A third season of 'Harbor Lights', as TVmaze would announce it
ON = lambda d: time.strftime('%Y-%m-%d', time.localtime(time.time() + 86400 * d)); START = 12
def tvmaze(p):
    if 'lookup' in p: return {'id': 1}
    if p.endswith('/seasons'): return [{'number': n, 'premiereDate': ON(START) if n == 3 else '2024-01-01'} for n in (1, 2, 3)]
    return [{'season': 3, 'number': n, 'name': t, 'airdate': ON(START + 7 * (n - 1)), 'image': {'medium': f'{ME}/poster/still{n}.jpg'}, 'summary': TEXT[n % 4]} for n, t in enumerate(('Back to the Pier', 'The Third Signal', 'High Water', 'A Light in the Fog', 'The Keeper'), 1)]
ME = os.environ.get('ME', ''); BORN, READY, QUICK = time.time(), float(os.environ.get('READY', 1e9)), []  # READY: seconds until the requested film has arrived
ASKED, HERE_NOW = [], []  # without READY: something was requested, and GET /arrive lets it come
# What the others are in the middle of: title and share seen
OWN = {'u2': [('m9', 40), ('m30', 70), ('x7', 30), ('m19', 55), ('m42', 20)], 'u3': [('m47', 35), ('x13', 60), ('m15', 25), ('m8', 80), ('m27', 45)]}
def resume(i, k): o = movie(MAP[i]) if i[0] == 'm' else episode(i, 1, 4); return o | {'UserData': {'PlaybackPositionTicks': int(MAP[i]['mins'] * MIN * k / 100), 'PlayedPercentage': k, 'Played': False}}
def image(path, q):
    if path in CACHE: return CACHE[path]
    _, _, i, _, kind = path.split('/')[:5]; w, h = int(q.get('fillWidth', ['400'])[0]), int(q.get('fillHeight', ['600'])[0])
    if i[0] == 'c': i = next(c for c in SETS if c[0] == i)[2].split()[0]
    if i[0] == 'w': i = 'x0'
    still = i[0] == 'e'; e = i
    if still: i = i[1:].split('_')[0]
    if kind == 'Logo': b = open(f'{ART}/L-{i}.png', 'rb').read(); return b, 'image/png'
    wide = w > h * 1.2; f = f'{ART}/{"P" if (kind == "Primary" and not still and not (wide and i[0] != "p")) else "B"}-{i}.jpg'; im = Image.open(f).convert('RGB')
    if still:  # a different part of the picture for every episode
        s, n = map(int, e.split('_')[1:]); z = .52 + .06 * (n % 4); W, H = im.size; x = (W - W * z) * ((n * 37 + s * 11) % 10) / 9; y = (H - H * z) * ((n * 53 + s) % 10) / 9; im = im.crop((int(x), int(y), int(x + W * z), int(y + H * z)))
    W, H = im.size; k = max(w / W, h / H); t = im.resize((max(w, round(W * k)), max(h, round(H * k))), Image.LANCZOS); x = (t.width - w) // 2; y = (t.height - h) // (6 if i[0] == 'p' else 2); t = t.crop((x, y, x + w, y + h)); o = io.BytesIO(); t.save(o, 'JPEG', quality=92); return o.getvalue(), 'image/jpeg'
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def out(self, body, kind='application/json', code=200):
        b = body if isinstance(body, bytes) else json.dumps(body).encode(); self.send_response(code); self.send_header('Content-Type', kind); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self):
        p = urlparse(self.path); path, q = p.path, parse_qs(p.query); L = lambda l: self.out({'Items': l, 'TotalRecordCount': len(l)})
        if '/Images/' in path and path.count('/') == 4 and path.startswith('/Items/'):
            try: b = image(path, q)
            except Exception as e: print('image', path, repr(e), flush=True); return self.out({}, code=404)
            return self.out(*b)
        if path.startswith('/Users/') and path.endswith('/Images/Primary'): return self.out(face(path.split('/')[2], int(q.get('maxWidth', ['400'])[0])), 'image/png')
        if path.startswith('/tvmaze/'): return self.out(tvmaze(path))
        if path.startswith('/poster/still'): return self.out(*image(f'/Items/ex0_3_{path[13:-4]}/Images/Primary', {'fillWidth': ['498'], 'fillHeight': ['280']}))
        if '/Trickplay/' in path: return self.out(open(os.path.join(HERE, '..', 'serve', 'sheet' + path.rsplit('/', 1)[1]), 'rb').read(), 'image/jpeg')
        if path.startswith('/poster/'): return self.out(open(f'{ART}/{os.path.basename(path)}', 'rb').read(), 'image/jpeg')
        if path.startswith('/seerr/'): return self.out(seerr(path, q))
        if path == '/QuickConnect/Connect': QUICK.append(1); return self.out({'Authenticated': 'manual' not in sys.argv and len(QUICK) == 1})
        if path == '/System/Info/Public': return self.out({'ServerName': 'Living Room', 'Version': '10.11.0'})
        if path == '/Users/Public': return self.out([user(i) for i in USERS])
        if path == '/Users/Me': return self.out(user(next((i for i in USERS if f'token-{i}' in (self.headers.get('Authorization') or '')), 'u1')) | {'Policy': {'IsAdministrator': True}})
        who = next((i for i in USERS if f'token-{i}' in (self.headers.get('Authorization') or '')), 'u1')
        if path == '/arrive': HERE_NOW.append(1); return self.out({})
        if path == '/UserItems/Resume' and who in OWN: return L([resume(*x) for x in OWN[who]])
        if path == '/UserItems/Resume': return L([movie(MAP['m1']), episode('x0', 1, 4), movie(MAP['m28']), episode('x5', 2, 1), movie(MAP['m38']), movie(MAP['m23'])])
        if path == '/Shows/NextUp': return L([episode('x1', 1, 4), episode('x2', 1, 4), episode('x13', 1, 4), episode('x4', 1, 4), episode('x7', 1, 4)])
        if path.startswith('/Shows/') and path.endswith('/Episodes'):
            k = path.split('/')[2]; o = ORDER
            if 'startItemId' in q: s, n = map(int, q['startItemId'][0].split('_')[1:]); o = ORDER[ORDER.index((s, n)):][:2]
            return L([episode(k, *a) for a in o])
        if path == '/Genres': return L([{'Id': f'g{t}'.replace(' ', '_'), 'Type': 'Genre', 'Name': t} for t in sorted({g for m in MV + SH for g in m['Genres']})])
        if path == '/Persons': t = q.get('searchTerm', [''])[0]; return L([{'Id': f'p{n}', 'Type': 'Person', 'Name': a, 'ImageTags': {'Primary': 'x'}} for n, a in enumerate(PP) if t.lower() in a.lower()])
        if path.endswith('/Similar'): i = path.split('/')[2]; g = set(MAP[i]['genres']); a = [m for m in (MV if i[0] == 'm' else SH) if m['Id'] != i]; return L(thin(sorted(a, key=lambda m: -len(g & set(m['Genres'])))[:12]))
        if path.endswith(('/LocalTrailers',)): return self.out([])
        if path == '/Items':
            if 'isPlayed=true' in p.query and 'Episode' in p.query: return L(watched())
            if 'ids' in q: return L([{'Id': i, 'Type': 'Movie', 'Name': MAP[i]['title'], 'People': cast(MAP[i])} for i in q['ids'][0].split(',') if i in MAP])
            types = q.get('includeItemTypes', [''])[0]; l = (MV if 'Movie' in types or not types else []) + (SH if 'Series' in types or not types else [])
            box = [{'Id': i, 'Type': 'BoxSet', 'Name': n, 'SortName': n.lower(), 'ImageTags': {'Primary': 'x'}, 'BackdropImageTags': ['x']} for i, n, _ in SETS]
            if types == 'BoxSet': return L([] if 'isFavorite' in q else box)
            if types == 'Episode': return L([episode('x0', 1, 4)] if 'isFavorite' in q else [])
            if 'parentId' in q: ids = next((c[2].split() for c in SETS if c[0] == q['parentId'][0]), []); l = [movie(MAP[i]) for i in ids]
            if 'genreIds' in q: g = q['genreIds'][0][1:].replace('_', ' '); l = [m for m in l if g in m['Genres']]
            if 'personIds' in q: l = [m for m in MV + SH if any(a['Id'] == q['personIds'][0] for a in m['People'])]
            if 'isFavorite' in q: l = [m for m in l if m['Id'] in FAV]
            if q.get('isPlayed') == ['false']: l = [m for m in l if not m['UserData']['Played']]
            if 'searchTerm' in q: l = [m for m in l if flex(q['searchTerm'][0], m['Name'])]
            by = q.get('sortBy', [''])[0].split(',')[0]
            if by == 'SortName': l = sorted(l + (box if 'BoxSet' in types else []), key=lambda m: m['SortName'])
            if by == 'Random': l = random.Random(4).sample(l, len(l))
            if by == 'DateCreated': l = sorted(l, key=lambda m: (m['Id'] != 'm0', -int(m['ProductionYear']), m['Name'][::-1]))
            if by == 'CommunityRating': l = sorted(l, key=lambda m: -m['CommunityRating'])
            if by in ('ProductionYear', 'PremiereDate'): l = sorted(l, key=lambda m: -m['ProductionYear'])
            n = int(q.get('startIndex', ['0'])[0]); l = l[n:][:int(q.get('limit', ['999'])[0])]; return L(l if 'MediaSources' in p.query else thin(l))
        if path.startswith('/Items/') and path.count('/') == 2:
            i = path[7:]; return self.out(movie(MAP[i]) if i[0] == 'm' else show(MAP[i]) if i[0] == 'x' else episode(i[1:].split('_')[0], *map(int, i.split('_')[1:])) if i[0] == 'e' else {'Id': i, 'Type': 'Person', 'Name': PP[int(i[1:])], 'ImageTags': {'Primary': 'x'}} if i[0] == 'p' else {})
        if '/Subtitles/' in path: return self.out({'TrackEvents': [{'StartPositionTicks': (4_560_000 + a) * 10000, 'EndPositionTicks': (4_560_000 + b) * 10000, 'Text': t} for a, b, t in ((1500, 4200, 'Keep the light burning.'), (4900, 8200, 'Someone out there is still looking for it.'))]})
        if path.startswith('/MediaSegments/'): return L([])
        print('unknown', self.path[:160], flush=True); self.out({}, code=404)
    do_HEAD = do_GET
    def mark(self, on):
        a = urlparse(self.path).path.split('/'); s = FAV if 'Favorite' in a[1] else SEEN; (s.add if on else s.discard)(a[-1]); self.out({})
    def do_DELETE(self): self.mark(False)
    def do_POST(self):
        b = self.rfile.read(int(self.headers.get('Content-Length') or 0))
        if self.path == '/QuickConnect/Initiate': return self.out({'Code': '482915', 'Secret': 'mock'})
        if 'Authenticate' in self.path: i = next((i for i in USERS if b and USERS[i][0] == json.loads(b).get('Username')), 'u1'); return self.out({'AccessToken': f'token-{i}', 'User': {'Id': i, 'Name': USERS[i][0]}})
        if self.path.endswith('/request'): ASKED.append(1)
        if self.path.startswith(('/UserPlayedItems', '/UserFavoriteItems')): return self.mark(True)
        self.out([] if 'RemoteSearch' in self.path else {})
    def log_message(self, *a): pass
if __name__ == '__main__':
    s = http.server.ThreadingHTTPServer(('0.0.0.0', int(sys.argv[1])), H); threading.Thread(target=lambda: (time.sleep(float(sys.argv[2])), s.shutdown()), daemon=True).start(); s.serve_forever()
