# Demo-Video und Bilder

Alles im Video ist erfunden: 48 Filme und 14 Serien samt Covern (`data.py`, `art.js`), Darsteller mit gezeichneten Porträts, der Leuchtturm-Film (`film.js`). Es kommt nichts aus einer echten Bibliothek.

1. `data.py`, dann `serve.py` starten und `art.html` öffnen: `await all()` zeichnet Cover, Hintergründe, Schriftzüge und Porträts.
2. Aufnahmefassung der App: Kopie von `src/` mit `src/aufnahme.patch`, `src/clock.rs` und `src/reel.rs`. Sie läuft mit eigener Uhr am Fernseher, spielt ein Drehbuch ab und schickt jedes Bild an den PC (`shotreel.py`). Das installierte Programm wird dafür vertauscht und danach zurückgelegt (`reel.sh`).
3. Bibliothek dazu: `src/demo.py`. Drehbücher: `scenes*.py`.
4. Schnitt im Browser: `demo.html`, Reihenfolge und Texte in `parts.js`, `make('demo.mp4', PARTS, 2.8e6)`.
5. `make('demo.mp4', PARTS, 2.8e6)` liefert 1080p (liegt bei der Veröffentlichung unter „Releases“), mit `0.85e6` entsteht die 720p-Fassung `docs/demo.mp4`, die unter 10 MB bleibt.

`PC-ADRESSE` und `TV-ADRESSE` vor Gebrauch ersetzen.
