"""Das Zeichen der App: Kugel und Sichel im Verlauf (Nummer 29 aus ../varianten, Verlauf Nummer 1 aus ../weich). `python bauen.py [Datei.svg]` übernimmt eine Zeichnung als
icon.svg und schreibt daraus die drei PNGs der App. Neues Bild = neuer Dateiname, sonst zeigt das Hauptmenü des Fernsehers das alte weiter."""
import os, subprocess, sys
from PIL import Image
here = os.path.dirname(os.path.abspath(__file__)); root = os.path.join(here, '..', '..', '..')
svg = open(sys.argv[1] if len(sys.argv) > 1 else os.path.join(here, 'icon.svg'), encoding='utf-8').read()
open(os.path.join(here, 'icon.svg'), 'w', encoding='utf-8').write(svg)
page, shot = os.path.join(here, 'x.html'), os.path.join(here, 'x.png')
open(page, 'w').write('<!DOCTYPE html><style>body{margin:0}svg{display:block;width:1280px;height:1280px}</style>' + svg)
subprocess.run([r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe', '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1', '--default-background-color=00000000', '--window-size=1280,1280', '--user-data-dir=' + os.environ['TEMP'] + r'\edge-icons', '--screenshot=' + shot, 'file:///' + page.replace('\\', '/')], timeout=60, capture_output=True)
i = Image.open(shot).convert('RGBA'); assert i.size == (1280, 1280)
for f, s in [('app/icon-6.png', 80), ('app/largeIcon-6.png', 130), ('docs/icon160.png', 160)]: i.resize((s, s), Image.LANCZOS).save(os.path.join(root, f), optimize=True)
os.remove(page); os.remove(shot)
