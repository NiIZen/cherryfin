"""Pretend Jellyfin server for UI tests on the TV: mock_server.py <port> <secondsToRun> [video file] [manual]. 'manual' never approves Quick Connect. Prints every POST body."""
import base64, http.server, json, os, random, struct, sys, threading, time, zlib, hashlib
from urllib.parse import urlparse, parse_qs
CLIP = 'https://github.com/RobinFrcd/AerialShots/releases/download/french-alps-2022-v1/robinfrcd_french_alps_sea_of_clouds_4k_hevc.m4v'
TITLES = ['Der lange Weg nach Hause', 'Nordlicht', 'Eine außergewöhnlich lange Überschrift für einen Film', 'Kap Arkona', 'Stille Wasser', 'Zugvögel', 'Glut', 'Das Haus am See']

def png(w, h, seed):
    c = hashlib.md5(seed.encode()).digest()
    rows = b''.join(b'\0' + bytes(v for x in range(w) for v in (c[0] * (h - y // 2) // h, c[1] * (h - y // 2) // h, (c[2] + x // 8) % 256)) for y in range(h))
    chunk = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(rows, 1)) + chunk(b'IEND', b'')

SOCKETS = []
BORN = time.time(); QUICK = []; HOOK = {'enabled': False, 'types': 0, 'options': {'webhookUrl': os.environ.get('HOOK', '')}}
READY = float(os.environ.get('READY', 1e9))  # seconds until what was asked for is there
def tell(w, d):
    b = json.dumps(d).encode(); w.write(bytes([0x81]) + (bytes([len(b)]) if len(b) < 126 else b'\x7e' + struct.pack('>H', len(b))) + b); w.flush()
SKEW = 5.0  # this server's clock runs ahead, so that the app has to notice
def utc(t=None): t = (t or time.time() + SKEW); return time.strftime('%Y-%m-%dT%H:%M:%S', time.gmtime(t)) + f'.{int(t % 1 * 1e7):07}Z'
GROUP = {'people': ['Mara'], 'on': False, 'pos': 0, 'at': 0, 'play': False, 'n': 0, 'item': None}
def push(d):
    for w in list(SOCKETS):
        try: tell(w, d)
        except OSError: SOCKETS.remove(w)
def update(kind, data): push({'MessageType': 'SyncPlayGroupUpdate', 'Data': {'GroupId': 'g-1', 'Type': kind, 'Data': data}})
def order(what, pos, wait=0.8):
    GROUP.update(pos=pos, at=time.time() + wait, play=what == 'Unpause')
    push({'MessageType': 'SyncPlayCommand', 'Data': {'GroupId': 'g-1', 'PlaylistItemId': f'p-{GROUP["n"]}', 'When': utc(time.time() + SKEW + wait), 'PositionTicks': pos, 'Command': what, 'EmittedAt': utc()}})
def place(): return GROUP['pos'] + (max(0, int((time.time() - GROUP['at']) * 1e7)) if GROUP['play'] else 0)
def queue(item, pos):
    GROUP.update(n=GROUP['n'] + 1, item=item, pos=pos, play=False)
    update('PlayQueue', {'Reason': 'NewPlaylist', 'Playlist': [{'ItemId': item, 'PlaylistItemId': f'p-{GROUP["n"]}'}], 'PlayingItemIndex': 0, 'StartPositionTicks': pos, 'IsPlaying': False})
def syncplay(what, d):
    print('syncplay', what, {k: v for k, v in d.items() if k != 'When'}, f'{(ago(d["When"])):+.1f}s' if 'When' in d else '', flush=True)
    if what in ('New', 'Join'): GROUP['on'] = True; update('GroupJoined', {'GroupId': 'g-1', 'GroupName': 'Test', 'State': 'Idle', 'Participants': ['Mara'] + (['Ben'] if what == 'Join' else [])})
    if what == 'Join': queue('m4', 200000000)
    if what == 'Leave': GROUP['on'] = False
    if what == 'SetNewQueue': queue(d['PlayingQueue'][0], d['StartPositionTicks'])
    if what == 'Ready': order('Unpause', GROUP['pos'])
    if what == 'Pause': order('Pause', place(), 0.3)
    if what == 'Unpause': order('Unpause', GROUP['pos'])
    if what == 'Seek': order('Seek', d['PositionTicks'], 0.2)
def ago(t): import calendar; return calendar.timegm(time.strptime(t[:19], '%Y-%m-%dT%H:%M:%S')) + float('0' + t[19:-1]) - time.time() - SKEW
def watched():
    out = []; now = time.time()
    for n in range(70): m = movie(n) | {'RunTimeTicks': (80 + n * 3 % 90) * 600000000, 'Genres': [['Drama'], ['Krimi', 'Drama'], ['Komödie'], ['Thriller', 'Krimi'], ['Science Fiction']][n % 5]}; m['UserData'] = {'Played': True, 'LastPlayedDate': utc(now - 86400 * (n * n // 9 + 1) - 3600 * (n % 7))}; out.append(m)
    for n in range(90): e = episode(1 + n % 2, n % 8 + 1) | {'Id': f'w{n}', 'SeriesId': ['x1', 'x1', 'm1', 'm2', 'm3', 'm4'][n % 6], 'SeriesName': ['Leuchtfeuer', 'Leuchtfeuer', 'Zweite Serie', 'Dritte', 'Vierte', 'Fünfte'][n % 6], 'RunTimeTicks': 45 * 600000000}; e['UserData'] = {'Played': True, 'LastPlayedDate': utc(now - 86400 * 2.9 * n - 7200)}; out.append(e)
    return out
FLAGS = {}  # (kind, id) -> bool, set by the marking requests
PEOPLE = [{'Id': f'p{n}', 'Name': a, 'Role': b, 'Type': t, 'PrimaryImageTag': 'x' if n % 3 else None} for n, (a, b, t) in enumerate([('Mara Lindholm', 'Ida', 'Actor'), ('Jonas Petersen', 'Der Leuchtturmwärter', 'Actor'), ('Şule Łukasik', 'Kommissarin', 'Actor'), ('Henrik Aalto', 'Onkel Per', 'Actor'), ('Clara Voss', '', 'Director'), ('Tom Berger', '', 'Writer')] * 2)]

CHAPTERS = [{'StartPositionTicks': t * 10**7 * int(os.environ.get('SPREAD', 1)), 'Name': n} for t, n in ((0, 'Chapter 1'), (20, 'Die Überfahrt'), (45, ''), (70, 'Ein ungebetener Gast'), (95, 'Chapter 5'))]
FETCHED = {}  # id -> names of subtitles loaded through the server
ASKED = []
def service(path, q, key):
    """Pretend Seerr, Sonarr and Radarr below /seerr, /sonarr and /radarr; the key is 'geheim'."""
    if key != 'geheim': return None
    name, p = path[1:].split('/', 1)
    now = lambda d, h=19: time.strftime(f'%Y-%m-%dT{h:02}:15:00Z', time.gmtime(time.time() + d * 86400))
    if p == 'api/v1/auth/me': return {'id': 1}
    if p == 'api/v3/system/status': return {'appName': name.title()}
    m = lambda i, st=0: {'id': 5000 + i, 'mediaType': 'tv' if i % 3 == 2 else 'movie', 'title': f'Wunschfilm {i}', 'name': f'Wunschserie {i}', 'overview': 'Ein Titel, den es hier noch nicht gibt.', 'releaseDate': '2025-03-01', 'firstAirDate': '2024-01-01', **({'mediaInfo': {'status': st}} if st else {})}
    if p == 'api/v1/search': return {'results': [m(i, 2 if i == 1 else 0) for i in range(6)] + [{**m(6), 'mediaInfo': {'status': 5, 'jellyfinMediaId': 'x'}}]}
    there = lambda first=3: 5 if time.time() - BORN > READY else first
    if p == 'api/v1/settings/notifications/webhook': return HOOK
    if p == 'api/v1/request' and READY < 1e9: return {'results': [{'type': 'movie', 'status': 2, 'media': {'tmdbId': 5003, 'status': there()}}, {'type': 'tv', 'status': 2, 'media': {'tmdbId': 5005, 'status': 4}, 'seasons': [{'seasonNumber': 2}]}, {'type': 'movie', 'status': 2, 'media': {'tmdbId': 5006, 'status': 5}}]}
    if p == 'api/v1/movie/5003': return m(3, there())
    if p == 'api/v1/tv/5005': return {**m(5), 'mediaInfo': {'status': 4, 'seasons': [{'seasonNumber': 1, 'status': 5}, {'seasonNumber': 2, 'status': there()}]}}
    if p == 'api/v1/request': return {'results': [{'type': 'movie', 'status': 2, 'media': {'tmdbId': 5000 + i, 'status': 3}} for i in (3, 4)]}
    if p.startswith('api/v1/collection/'): return {'name': 'Der lange Weg Filmreihe', 'parts': [{'id': 700 + i, 'mediaType': 'movie', 'title': f'Der lange Weg {i + 1}', 'releaseDate': f'{y}-05-01' if y else ''} for i, y in enumerate((1990, 1991, 2004, 2031, 0))] + [{'id': 7900 + y, 'mediaType': 'movie', 'title': f'Der lange Weg: {n}', 'releaseDate': f'{y}-05-01'} for y, n in ((2008, 'Heimkehr'), (2012, 'Nordwind'))] * bool(os.environ.get('GAPS'))}
    if p.startswith(('api/v1/movie/', 'api/v1/tv/')): return m(int(p.rsplit('/', 1)[1]) - 5000)
    if name == 'sonarr': return [{'title': f'Folge {d}', 'seasonNumber': 2, 'episodeNumber': d + 3, 'airDateUtc': now(d, 18 + k), 'hasFile': d < 0, 'overview': 'Es wird spannend.', 'series': {'title': ['Leuchtfeuer', 'Andere Serie'][k], 'tmdbId': [901, 902][k], 'overview': 'Serie'}} for d in (-1, 0, 1, 4) for k in (0, 1)]
    return [{'title': 'Kommender Film', 'tmdbId': 77, 'digitalRelease': now(1, 0), 'overview': 'Bald.'}]
def with_subs(d):
    if d.get('MediaSources'):
        m = d['MediaSources'][0] = dict(d['MediaSources'][0]); m['MediaStreams'] = m['MediaStreams'] + [{'Type': 'Subtitle', 'Index': 20 + n, 'Codec': 'subrip', 'IsTextSubtitleStream': True, 'IsExternal': True, 'Language': 'ger', 'DisplayTitle': t} for n, t in enumerate(FETCHED.get(d['Id'], []))]
    return d | {'Chapters': CHAPTERS}

def movie(i, pos=0):
    return {'LocalTrailerCount': int(i == 2), 'RemoteTrailers': [{'Url': 'https://www.youtube.com/watch?v=aqz-KE-bpKQ'}] if i == 1 else [], 'Id': f'm{i}', 'Type': 'Movie', 'Name': TITLES[i % 8], 'ProductionYear': 1990 + i, 'RunTimeTicks': 1201660000, 'BackdropImageTags': ['x'], 'ImageTags': {'Primary': 'x', **({'Logo': 'x'} if i % 4 == 1 else {})}, 'Genres': ['Drama', 'Krimi'], 'OfficialRating': 'DE-16' if i % 3 == 0 else 'DE-12', 'CommunityRating': 5 + i * 7 % 40 / 10, 'People': PEOPLE[i % 4:] + PEOPLE[:i % 3], 'ProviderIds': {'Tmdb': str(700 + i), **({'TmdbCollection': '55'} if i < 2 else {})},
        'Trickplay': {f's{i}': {'320': {'Width': 320, 'Height': 180, 'TileWidth': 5, 'TileHeight': 5, 'ThumbnailCount': 60, 'Interval': 2000}}},
        'Overview': 'Zwei Geschwister kehren nach Jahren an die Küste zurück und finden im Elternhaus Briefe, die alles verändern. ' * 4,
        'UserData': {'PlaybackPositionTicks': pos, 'Played': FLAGS.get(('UserPlayedItems', f'm{i}'), i % 5 == 4), 'IsFavorite': FLAGS.get(('UserFavoriteItems', f'm{i}'), False)}, 'MediaSources': [{'Bitrate': 71000000, 'Id': f's{i}', 'Container': 'mkv', 'DefaultAudioStreamIndex': 1, 'MediaStreams': [
            {'Type': 'Video', 'Index': 0, 'Width': 3840, 'Height': 2160, 'VideoRangeType': 'DOVIWithHDR10'},
            {'Type': 'Audio', 'Index': 1, 'DisplayTitle': 'Deutsch - TrueHD Atmos - 7.1', 'Language': 'ger'}, {'Type': 'Audio', 'Index': 2, 'DisplayTitle': 'Englisch - DTS-HD MA - 5.1', 'Language': 'eng'}, *([{'Type': 'Subtitle', 'Index': 3 + n, 'Codec': 'subrip', 'IsTextSubtitleStream': True, 'IsExternal': True, 'Language': l, 'DisplayTitle': d} for n, (l, d) in enumerate((('ger', 'Deutsch'), ('eng', 'Englisch')))] if i < 12 else [])]}]}

def episode(s, n, details=False):
    e = {'Id': f'e{s}x{n}', 'Type': 'Episode', 'Name': ['Ankunft', 'Der zweite Brief', 'Sturmwarnung vor der äußeren Sandbank', 'Ebbe'][n % 4], 'SeriesName': 'Leuchtfeuer', 'SeriesId': 'x1', 'ParentIndexNumber': s, 'IndexNumber': n, 'RunTimeTicks': 1201660000, 'ParentBackdropItemId': 'x1', 'ImageTags': {'Primary': 'x'},
        'Overview': 'Im Leuchtturm brennt wieder Licht, obwohl er seit Jahren leer steht.', 'UserData': {'PlaybackPositionTicks': 0, 'Played': s == 1 and n < 3}}
    if details: e['MediaSources'] = movie(0)['MediaSources']
    return e
SERIES = {'Id': 'x1', 'ProviderIds': {'Tmdb': '901'} | ({'Imdb': os.environ['SHOW'].split(',')[0], 'Tmdb': os.environ['SHOW'].split(',')[1]} if os.environ.get('SHOW') else {}), 'OfficialRating': 'FSK-6', 'ImageTags': {'Primary': 'x'}, 'Genres': ['Mystery'], 'People': PEOPLE[:5], 'Type': 'Series', 'Name': (os.environ.get('SHOW') or ',,Leuchtfeuer').split(',')[2], 'ProductionYear': 2021, 'BackdropImageTags': ['x'], 'Overview': 'Eine Insel, ein Turm und zu viele Geheimnisse.'}
ORDER = [(s, n) for s in (1, 2) for n in range(1, 9)]

class H(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def guest(self): return 'guesttoken' in (self.headers.get('Authorization') or '')
    def out(self, body, kind='application/json', code=200, head=()):
        b = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code); self.send_header('Content-Type', kind); self.send_header('Content-Length', str(len(b)))
        for k, v in head: self.send_header(k, v)
        self.end_headers(); self.wfile.write(b)
    def file(self, name):
        size = os.path.getsize(name); r = self.headers.get('Range', '')
        a, _, b = r[6:].partition('-'); a = int(a or 0); b = min(int(b or size - 1), size - 1)
        self.send_response(206 if r else 200); self.send_header('Content-Type', 'video/mp4'); self.send_header('Accept-Ranges', 'bytes'); self.send_header('Content-Length', str(b - a + 1))
        if r: self.send_header('Content-Range', f'bytes {a}-{b}/{size}')
        self.end_headers()
        if self.command == 'HEAD': return
        with open(name, 'rb') as f:
            f.seek(a); left = b - a + 1
            try:
                while left > 0 and (d := f.read(min(left, 1 << 18))): self.wfile.write(d); left -= len(d)
            except OSError: pass
    def socket(self):
        key = base64.b64encode(hashlib.sha1((self.headers['Sec-WebSocket-Key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').encode()).digest()).decode()
        self.send_response(101); self.send_header('Upgrade', 'websocket'); self.send_header('Connection', 'Upgrade'); self.send_header('Sec-WebSocket-Accept', key); self.end_headers()
        SOCKETS.append(self.wfile); tell(self.wfile, {'MessageType': 'ForceKeepAlive', 'Data': 20}); self.close_connection = True
        while (h := self.rfile.read(2)): m = self.rfile.read(4 + (h[1] & 127)); print('socket', bytes(b ^ m[i % 4] for i, b in enumerate(m[4:])).decode(errors='replace')[:60], flush=True)
    def do_GET(self):
        if self.path.startswith('/socket'): return self.socket()
        if self.path.startswith(('/seerr/', '/sonarr/', '/radarr/')):
            u = urlparse(self.path); r = service(u.path, u.query, self.headers.get('X-Api-Key')); return self.out(r if r is not None else {}, code=200 if r is not None else 401)
        if self.path == '/mock/add':
            FLAGS['new'] = True
            for w in SOCKETS: tell(w, {'MessageType': 'LibraryChanged', 'Data': {'ItemsAdded': ['n1'], 'ItemsUpdated': [], 'ItemsRemoved': []}})
            return self.out({})
        p = urlparse(self.path); path = p.path
        if path == '/mock/cam': FLAGS['cam'] = FLAGS.get('cam', 0) + 1; return self.out(png(640, 360, str(FLAGS['cam'])), 'image/png')
        if path == '/mock/send': push(json.loads(parse_qs(p.query)['d'][0])); return self.out({})
        if path == '/mock/join': update('UserJoined', 'Ben'); return self.out({})
        if path == '/mock/order': q = parse_qs(p.query); order(q['c'][0], int(q['s'][0]) * 10**7 if 's' in q else place()); return self.out({})
        if path == '/GetUtcTime': t = utc(); return self.out({'RequestReceptionTime': t, 'ResponseTransmissionTime': utc()})
        if path == '/SyncPlay/List': return self.out([{'GroupId': 'g-1', 'GroupName': 'Ben am Tablet', 'State': 'Playing', 'Participants': ['Ben']}])
        if path.endswith('/LocalTrailers'): return self.out([movie(6) | {'Id': 't1', 'Type': 'Trailer', 'Name': 'trailer'}])
        if path == '/Items' and 'isPlayed=true' in p.query and 'Movie,Episode' in p.query: return self.out({'Items': watched()})
        if path == '/Items' and 'ids=' in p.query: return self.out({'Items': [{'Id': i, 'People': PEOPLE[n % 3:n % 3 + 4]} for n, i in enumerate(parse_qs(p.query)['ids'][0].split(','))]})
        if path == '/QuickConnect/Connect': QUICK.append(1); return self.out({'Authenticated': 'manual' not in sys.argv and len(QUICK) == 1})
        if path == '/System/Info/Public': return self.out({'ServerName': 'Testserver'})
        if path == '/Users/Public': return self.out([{'Id': 'u1', 'Name': 'Mara', 'HasPassword': True, 'PrimaryImageTag': 'x'}, {'Id': 'u2', 'Name': 'Gast', 'HasPassword': False}, {'Id': 'u3', 'Name': 'Jonas', 'HasPassword': True}])
        if path == '/Persons': return self.out({'Items': [{'Id': 'p1', 'Type': 'Person', 'Name': 'Jonas Petersen', 'ImageTags': {'Primary': 'x'}}]})
        if path == '/ha/manifest.json': return self.out({'name': 'Home Assistant'})
        if path == '/UserItems/Resume' and self.guest(): return self.out({'Items': [movie(6, 900000000)]})
        if path == '/UserItems/Resume': return self.out({'Items': [movie(3, 600000000), {'Id': 'e1', 'Type': 'Episode', 'Name': 'Ankunft', 'SeriesName': 'Leuchtfeuer', 'SeriesId': 'x1', 'ParentIndexNumber': 1, 'IndexNumber': 2, 'RunTimeTicks': 27000000000, 'ParentBackdropItemId': 'x1', 'Overview': 'Kurz.', 'UserData': {'PlaybackPositionTicks': 9000000000}}]})
        if path == '/Shows/NextUp': return self.out({'Items': [episode(1, 3, True)]})
        if path == '/Shows/x1/Episodes':
            at = next((i for i, (a, b) in enumerate(ORDER) if f'startItemId=e{a}x{b}&' in p.query), None)
            return self.out({'Items': [episode(a, b) for a, b in ORDER + [(0, 1)]] if at is None else [episode(a, b, True) for a, b in ORDER[at:at + 2]]})
        if path.startswith('/MediaSegments/'): return self.out({'Items': [{'Type': 'Intro', 'StartTicks': 30000000, 'EndTicks': 250000000}, {'Type': 'Outro', 'StartTicks': 650000000}] if path.endswith('e1x3') else []})
        if path == '/Genres': return self.out({'Items': [{'Id': f'g{n}', 'Type': 'Genre', 'Name': t} for n, t in enumerate(['Abenteuer', 'Animation', 'Dokumentarfilm', 'Drama', 'Familie', 'Komödie', 'Krimi', 'Science Fiction', 'Thriller', 'Western'])]})
        if path.endswith('/Similar'): return self.out({'Items': [movie(i) for i in range(20, 32)]})
        if path == '/Users/Me': return self.out({**({'Name': 'Gast'} if self.guest() else {'Name': 'Mara', 'PrimaryImageTag': 'x'}), 'Policy': {'IsAdministrator': True}})
        if path.endswith('/RemoteImages'):
            k = p.query.split('type=')[1].split('&')[0]; me = f'http://{self.headers["Host"]}'
            return self.out({'Images': [{'Url': f'{me}/Images/{"Primary" if k == "Primary" else "Backdrop"}/{k}{n}', 'Type': k, 'Language': ['de', 'en', None][n % 3], 'Width': 2000, 'Height': 3000, 'ProviderName': 'TheMovieDb'} for n in range(17)]})
        if '/RemoteSearch/Subtitles/' in path:
            print('subtitle search', path, flush=True); time.sleep(1.5)
            return self.out([{'Id': f'os_{n}', 'Name': f'Der.lange.Weg.2160p.UHD.BluRay-{t}', 'DownloadCount': 100 * n, 'IsHashMatch': n == 2} for n, t in enumerate(('GRUPPE', 'WEB', 'GENAU', 'FERN'))])
        if '/Subtitles/3' in path or '/Subtitles/4' in path:
            say = ['Wo ist der Schlüssel zum Leuchtturm?', 'Er liegt unter dem Stein, wie immer.', 'Du hättest nie zurückkommen dürfen.', 'Und doch stehe ich hier.'] if '/Subtitles/3' in path else ['Where is the key to the lighthouse?', 'Under the stone, as always.', 'You should never have come back.', 'And yet here I am.']
            return self.out({'TrackEvents': [{'StartPositionTicks': n * 4 * 10**7, 'EndPositionTicks': (n * 4 + 3) * 10**7, 'Text': say[n % 4]} for n in range(30)]})
        if '/Subtitles/2' in path: return self.out({'TrackEvents': [{'StartPositionTicks': n * 3 * 10**7, 'EndPositionTicks': (n * 3 + 2) * 10**7, 'Text': f'Geladener Untertitel {n}'} for n in range(60)]})
        if '/Trickplay/' in path: return self.out(png(1600, 900, path), 'image/png')
        if '/Images/Logo' in path: return self.out(png(400, 120, path), 'image/png')
        if path == '/Items/x1': return self.out(SERIES)
        if 'includeItemTypes=BoxSet' in p.query: return self.out({'Items': [{'Id': f'c{n}', 'Type': 'BoxSet', 'Name': f'Sammlung {n}', 'ImageTags': {'Primary': 'x'}} for n in range(5)] if 'isFavorite' not in p.query else []})
        if 'isFavorite=true' in p.query: return self.out({'Items': [movie(i) for i in range(40) if FLAGS.get(('UserFavoriteItems', f'm{i}'))] if 'Types=Movie' in p.query else []})
        if any(k in p.query for k in ('genreIds=', 'personIds=', 'parentId=')): return self.out({'Items': [movie(i) for i in range(9)]})
        if path.startswith('/Items/e') and path.count('/') == 2: return self.out(with_subs(episode(*map(int, path[8:].split('x')), True)))
        if path.startswith('/Items/m') and path.count('/') == 2: return self.out(with_subs(movie(int(path[8:]))))
        if 'searchTerm=' in p.query:
            print('search', p.query.split('searchTerm=')[1].split('&')[0], flush=True)
            return self.out({'Items': [episode(1, 1), SERIES] + [{k: v for k, v in movie(i).items() if k != 'MediaSources'} for i in range(12)]})
        if 'includeItemTypes=Series' in p.query: return self.out({'Items': [SERIES]})
        if 'sortBy=Random' in p.query: return self.out({'Items': [movie(i) for i in random.sample(range(200), 20)]})
        if 'includeItemTypes=Movie,Series,BoxSet' in p.query: return self.out({'Items': [SERIES] + [movie(i) | {'Name': TITLES[i % 8] + (f' {i // 8 + 1}' if i > 7 else '')} for i in range(60)]})
        if path == '/Items' and 'sortBy=SortName' in p.query: return self.out({'Items': [{k: v for k, v in movie(i).items() if k != 'MediaSources'} for i in range(1200)][:1200] if 'Movie' not in p.query or 'limit' in p.query else [{k: v for k, v in movie(i).items() if k != 'MediaSources'} | {'Name': (t := f'{chr(65 + i * 26 // 1200)}{TITLES[i % 8].lower()}'), 'SortName': t} for i in range(1200)]})
        if path == '/Items': return self.out({'Items': ([movie(900) | {'Id': 'n1', 'Name': 'Ganz neu'}] if FLAGS.get('new') else []) + [movie(i) for i in (range(30) if 'DateCreated' in p.query else range(200))]})
        if '/Images/Primary' in path: return self.out(png(240, 360, path), 'image/png')
        if '/Images/Backdrop' in path: return self.out(png(640, 360, path), 'image/png')
        if path.startswith('/Videos/'):
            # m7 is a file no TV can play: only its converted form works.
            if path.startswith('/Videos/m7/stream'): print('unplayable', path, flush=True); return self.out(b'no video at all ' * 65536, 'video/x-matroska')
            print('stream', path, {k: v[0] for k, v in parse_qs(p.query).items() if k in ('allowVideoStreamCopy', 'videoBitrate', 'maxHeight', 'audioStreamIndex', 'playSessionId')}, flush=True) if not path.endswith('.m4s') else None
            # Converted: HLS files from the folder in HLS_DIR (main.m3u8, init.mp4, *.ts or *.m4s).
            name = os.path.join(os.environ.get('HLS_DIR', '.'), path.rsplit('/', 1)[1].replace('master.', 'main.'))
            if path.count('/') == 3 and not path.split('/')[3].startswith('stream') and os.path.isfile(name): return self.out(open(name, 'rb').read(), 'application/vnd.apple.mpegurl' if name.endswith('8') else 'video/mp4')
            return self.file(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3] != 'manual' else self.out(b'', code=302, head=[('Location', CLIP)])
        self.out({}, code=404)
    do_HEAD = do_GET
    def mark(self, on):
        _, kind, item = urlparse(self.path).path.split('/'); FLAGS[kind, item] = on; print('mark', kind, item, on, flush=True); self.out({})
    def do_DELETE(self):
        if '/ActiveEncodings' in self.path: print('stopped', self.path[-40:], flush=True); return self.out({})
        if '/Rating' in self.path: print('unrate', self.path.split('?')[0], flush=True); return self.out({})
        self.mark(False)
    def do_POST(self):
        if self.path.startswith('/ha/') or '/notifications/webhook' in self.path:
            b = self.rfile.read(int(self.headers.get('Content-Length') or 0)).decode(); print('hook', self.path, b, flush=True)
            if self.path.endswith('/webhook'): HOOK.update(json.loads(b))
            return self.out({})
        if self.path.startswith('/seerr/') or '/UserData' in self.path: print('post', self.path.split('?')[0], self.rfile.read(int(self.headers.get('Content-Length') or 0)).decode(), flush=True); return self.out({}, code=201)
        if '/RemoteSearch/Subtitles/' in self.path:
            i = self.path.split('/')[2]; FETCHED.setdefault(i, []).append('Deutsch - SUBRIP - Extern'); print('subtitle load', self.path, flush=True); return self.out({})
        if '/RemoteImages/Download' in self.path: print('download', self.path, flush=True); return self.out({})
        if self.path.startswith('/User') and 'Items/' in self.path: return self.mark(True)
        b = self.rfile.read(int(self.headers.get('Content-Length') or 0))
        if '/RemoteSearch/' in self.path:
            q = json.loads(b)['SearchInfo']; print('text', self.path, q, flush=True); time.sleep(0.4)
            return self.out([{'Name': q['Name'], 'ProviderIds': q['ProviderIds'], 'Overview': f"[{q['MetadataLanguage']}] Two siblings return to the coast after many years and find letters in the house of their parents that change everything they knew."}])
        if self.path == '/QuickConnect/Initiate': return self.out({'Code': '123456', 'Secret': 'mock'})
        if self.path.endswith('AuthenticateByName'):
            d = json.loads(b); ok = d.get('Pw') == ('' if d.get('Username') == 'Gast' else 'test1'); print('login', d.get('Username'), ok, flush=True)
            g = d.get('Username') == 'Gast'; return self.out({'AccessToken': 'guesttoken' if g else 'mocktoken', 'User': {'Id': 'u2' if g else 'u1'}}, code=200 if ok else 401)
        if self.path.endswith('AuthenticateWithQuickConnect'): return self.out({'AccessToken': 'mocktoken', 'User': {'Id': 'u1'}})
        if self.path.startswith('/SyncPlay/'):
            self.send_response(204); self.send_header('Content-Length', '0'); self.end_headers(); return syncplay(self.path.split('/')[2], json.loads(b or b'{}'))
        if 'Capabilities' in self.path: d = json.loads(b); print('capabilities', d['SupportsMediaControl'], len(d['SupportedCommands']), flush=True); return self.out({}, code=200)
        d = json.loads(b); print(self.path, d.get('ItemId'), d.get('PositionTicks', 0) // 10**7, 'audio', d.get('AudioStreamIndex'), flush=True); self.send_response(204); self.send_header('Content-Length', '0'); self.end_headers()
    def log_message(self, *a): pass

s = http.server.ThreadingHTTPServer(('0.0.0.0', int(sys.argv[1])), H)
threading.Thread(target=lambda: (time.sleep(float(sys.argv[2])), s.shutdown()), daemon=True).start()
s.serve_forever()
