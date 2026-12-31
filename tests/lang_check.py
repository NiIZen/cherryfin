"""Looks for texts without a translation: every tr/tf key and marked phone text must be in src/lang, and German must not be left bare."""
import glob, re, sys, os
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
rows = [l.split('|') for f in ('settings', 'app', 'phone') for l in open(f'src/lang/{f}.txt', encoding='utf-8').read().splitlines() if not l.startswith('#')]
D = {r[0] for r in rows}; bad = 0; used = set()
def say(*a):
    global bad; bad += 1; print(*a)
for r in rows:
    if len(r) != 6: say('columns', r[0])
src = {f: open(f, encoding='utf-8').read() for f in glob.glob('src/*.rs')}
# Search words, keys and signs that stay as they are.
FINE = {'…', 'ß', 'äöüßÄÖÜ`´µ', 'hörfilm', 'komödie'}
STR = r'"((?:[^"\\]|\\.)*)"'
for f, s in src.items():
    body = s.split('#[cfg(test)]')[0]
    for m in re.finditer(r'(?<![\w])(?:tr|tf)\(' + STR, body):
        used.add(m.group(1))
        if m.group(1) not in D: say('missing', f, m.group(1))
    for n, l in enumerate(body.splitlines(), 1):
        if l.strip().startswith('//'): continue
        for m in re.finditer(STR, l):
            t = m.group(1); used.add(t); before = l[:m.start()]
            if f.endswith(('know.rs', 'told.rs')) or t in FINE: continue
            if re.search(r'(?:tr|tf)\($', before) or t in D: continue
            if re.search(r'log!\([^;]*$', before): continue
            if re.search(r'[äöüÄÖÜß„“…]|\b(der|die|das|und|nicht|ein|eine|kein|wird|ist|mit|von|zu|im|am|Uhr|Film|Folge|Serie|Titel|Staffel)\b', t): say('bare', f'{f}:{n}', t[:110])
# Words from a table are German until tr() has seen them: every plain name that is printed was looked at once, a new one has to be too.
SEEN = {'cam.rs': ['help', 'note'], 'kids.rs': ['t', 'title'], 'login.rs': ['l'], 'mini.rs': ['t'], 'remote.rs': ['l'], 'review.rs': ['a', 'c', 'sub', 't'], 'ui.rs': ['a', 'hint', 'k', 's', 't', 'text', 'title']}
for f, s in src.items():
    for l in s.split('#[cfg(test)]')[0].splitlines():
        if l.strip().startswith('//'): continue
        for m in re.finditer(r'\.g\.print\(\*?([a-z_][\w.]*),', l):
            if m.group(1) not in SEEN.get(os.path.basename(f), ()): say('printed without tr?', f, m.group(1))
for t in re.findall('⟦(.*?)⟧', open('src/phone.html', encoding='utf-8').read()):
    used.add(t)
    if t not in D: say('missing', 'phone.html', t)
if '-v' in sys.argv: print('unused:', [k for k in D if k not in used])
print(len(D), 'texts,', bad, 'problems'); sys.exit(bad > 0)
