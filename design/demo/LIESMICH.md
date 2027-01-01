# Demo-Video und Bilder

Alles im Video ist erfunden: 48 Filme und 14 Serien samt Covern (`data.py`, `art.js`), Darsteller mit gezeichneten Porträts, der Leuchtturm-Film (`film.js`). Es kommt nichts aus einer echten Bibliothek.

1. `data.py`, dann `serve.py` starten und `art.html` öffnen: `await all()` zeichnet Cover, Hintergründe, Schriftzüge und Porträts, `await wishes()` die Cover der fehlenden Titel für „Titel anfragen“.
2. Aufnahmefassung der App: Kopie von `src/` mit `src/aufnahme.patch`, `src/clock.rs` und `src/reel.rs`. Sie läuft mit eigener Uhr am Fernseher, spielt ein Drehbuch ab und schickt jedes Bild an den PC (`shotreel.py`). Das installierte Programm wird dafür vertauscht und danach zurückgelegt (`reel.sh`).
3. Bibliothek dazu: `src/demo.py`. Drehbücher: `scenes*.py`; `take.sh sd nd se ne` nimmt mehrere nacheinander auf (`sf`, `sg` und `sa` stammen aus `scenes3.py`, alles Übrige aus `scenes4.py` und `scenes5.py`, `sb` aus `scenes.py`; seit 0.9.9 `sp`, `sq` und `sh` aus `scenes6.py`). `scenes6.py` zuletzt laufen lassen, aber `sc` und `sd` aus `scenes4.py` nehmen: Jedes Skript schreibt beim Laden auch die alten Fassungen. In `parts.js` heißen die Ordner der 0.9.9-Aufnahmen `ta_*`. Kommt währenddessen ein Kamerabild (Babyschrei), hört die Aufnahme auf und das Bild bleibt stehen (`KAMERA` in der Ausgabe).
4. Schnitt im Browser: `demo.html`, Reihenfolge und Texte in `parts.js`, `make('demo.mp4', PARTS, 2.8e6)`.
5. `make('demo.mp4', PARTS, 2.8e6)` liefert 1080p (liegt bei der Veröffentlichung unter „Releases“), mit `0.72e6` entsteht die 720p-Fassung `docs/demo.mp4`, die unter 10 MB bleibt.

**Nur Bilder** (ohne Video): `ME=http://PC-ADRESSE:8769 READY=18 python src/demo.py 8769 60` starten und die App mit `testServer` und den Einstellungen aus `reelset.json` öffnen. Die Bibliothek kennt vier Profile, `READY` lässt nach so vielen Sekunden einen angefragten Film ankommen, und `/tvmaze` liefert die nächste Staffel (dafür `fresh::AT` in der Kopie auf die PC-Adresse stellen). In der Kopie auch den QR-Code auf eine Beispieladresse stellen, sonst steht die des Fernsehers im Bild.

`PC-ADRESSE` und `TV-ADRESSE` vor Gebrauch ersetzen.
