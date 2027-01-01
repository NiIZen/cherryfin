# Cherryfin Native: Aufbau und Eigenheiten

Nativer Jellyfin-Client für LG webOS, in Rust. Kein Browser: Die Oberfläche zeichnet SDL2, das Video
spielt LGs Medienserver (`com.webos.media`) als Originaldatei auf der Ebene dahinter.

- Anmeldung: Server wird im Heimnetz gefunden; dann per Handy (QR-Code, tippen oder einfügen), Quick Connect oder
  Profil und Passwort mit Fernbedienung oder Zeiger. Das Passwort wird weder gespeichert noch protokolliert.
- Oben Lupe, Start, Filme, Serien, Entdecken und Zahnrad; Genres, Sammlungen und Favoriten als Kacheln unter „Entdecken“
  (einzeln in die Leiste holbar). Kennt der Server keine Sammlungen, stehen dort die Filmreihen. Detailseite mit Besetzung, ähnlichen Titeln und „Über“ (Handlung,
  Informationen, Bild und Ton, Datei); A-Z-Leiste
- Bewertungen mit den Zeichen der Portale neben den Genres auf der Detailseite (`src/ratings.rs`): IMDb, Rotten Tomatoes, Metacritic, TMDb, TVmaze
- Entdecken (`src/discover.rs`): Reihen von JustWatch, IMDb und TMDb, abgeglichen mit der eigenen Bibliothek; fehlende
  Titel bei Seerr anfragen (auch aus der Suche); Kalender aus Sonarr und Radarr
- „Überrasch mich“ (`src/surprise.rs`): fünf Fragen, dann ein passender Titel aus der Bibliothek
- „Muss aus sein um …“ (`src/until.rs`): zeigt nur, was bis zur gewählten Uhrzeit zu Ende ist, auch angefangene Titel
- Filmreihen ergänzen (`src/gaps.rs`): fehlende Teile der eigenen Reihen, mit Anfrage bei Seerr
- Filmkarte (`src/map.rs`): vom Film zu Darstellern und Regie und weiter zu deren Titeln in der Bibliothek; auch als
  erster Kreis unter „Besetzung und Crew“
- Szenensuche (`src/quotes.rs`): einen Satz in die Suche tippen, der Film startet an der Stelle. Dafür liest die App die
  Textuntertitel der Bibliothek einmal ein, solange kein Film läuft
- Lieblingsszenen (`src/scenes.rs`): Stelle im Film merken (Lesezeichen neben den Einstellungen im Film, gelbe Taste oder Handy; das Menü „Szenen“ springt zu gemerkten), Reihe unter „Favoriten“
- Zwei Untertitel gleichzeitig (`src/second.rs`): Untertitel → „Zweiter Untertitel …“, die Sprache wird gemerkt
- Wissen in der Pause (`src/know.rs`): Dreharbeiten und Hintergründe aus der deutschen Wikipedia, ohne Handlung
- Sofortstart (`src/warm.rs`): lädt den Film schon auf seiner Seite unsichtbar vor. HDR-Filme bereitet die App nur vor,
  weil der Fernseher sonst schon auf der Filmseite das Bild umschaltet
- Trailer (`src/trailer.rs`): eigene Dateien vom Server, sonst von YouTube (Fenster oder, wenn es fehlt, die YouTube-App des Fernsehers); auch für Titel, die
  noch fehlen, und für kommende aus dem Kalender. Zurück aus YouTube
  geht es über das App-Symbol, die App merkt sich die Stelle. Von selbst zurückzuspringen erlaubt webOS fremden Apps nicht. Startet YouTube dabei neu,
  fragt es zuerst nach dem Profil.
- Trailer von YouTube laufen im Fenster einer kleinen Web-App (`trailer/`, eigenes Paket; eine native App kann keine Webseite zeigen).
  Die Seite `src/trailer.html` liefert Cherryfin selbst über 127.0.0.1. Nur `youtube-nocookie.com` verwenden: Web-Apps teilen sich die
  Cookies, und beim Entfernen einer App löscht webOS die Daten ihrer besuchten Seiten, auch die Anmeldung der YouTube-App.
- Profile (`src/who.rs`): `data/session.json` hält alle Angemeldeten, jeder mit eigener Gerätenummer und eigenem Schlüssel. `who::TURN` zählt bei jedem
  Wechsel hoch, damit späte Antworten des vorigen Kontos verfallen. Szenen, letzte Suchen und gemerkte Sprachen liegen je Person in `prefs["of"]`.
- „Jetzt zum Ansehen da“ (`src/ready.rs`): vergleicht alle fünf Minuten die Anfragen bei Seerr mit `data/wishes.json`. Ist der Fernseher aus, meldet Seerr
  selbst über seinen Webhook an Home Assistant; den trägt die App auf Wunsch ein und schweigt dann selbst, damit nichts doppelt kommt.
- Neue Staffeln (`src/fresh.rs`): TVmaze über die IMDb-Nummer, Titel und Handlung in der Sprache der App von JustWatch.
- Ein `relaunch` holt das Fenster nicht nach vorn, das macht `App::front`.
- Kamerabild im Film (`src/cam.rs`): kommt als Startparameter von Home Assistant, steht oben rechts in der Ecke und hält
  den Film auf Wunsch an. Zurück schließt es, OK lässt den Film weiterlaufen.
- Handy als Fernbedienung (`src/phone.html`, `src/remote.rs`): stöbern, am Fernseher starten, spulen, Ton und Untertitel
  wählen. Einmal verbinden unter Einstellungen → Server und App. Auch andere Jellyfin-Apps können den Fernseher steuern.
- Mitteilung ans Handy (`src/push.rs`): Wird am Fernseher Suche, Anmeldung oder das Verbinden eines Dienstes geöffnet,
  meldet Home Assistant das ans Handy. Antippen öffnet die Eingabeseite.
- Gemeinsam schauen (`src/together.rs`): SyncPlay mit allen Jellyfin-Apps, die es können
- „Dein Jahr“ (`src/review.rs`): Rückblick auf Filme, Serien, Genres, Darsteller und Rekorde
- Eigene Bewertung mit 1 bis 5 Sternen; steht auf dem Jellyfin-Server
- Kindermodus (`src/kids.rs`): eigene Startseite nach Altersfreigabe, einfache Seiten, großer Player, Tageslimit,
  Verlassen nur mit PIN; bleibt auch nach einem Neustart an
- Rund 100 Einstellungen hinter dem Zahnrad (`src/settings.rs`): Aussehen, Startseite, Leiste, Bibliothek, Wiedergabe,
  Überspringen, Ton, Untertitel, Entdecken, Kinder, Server und App
- Alles bewegt sich mit Federn statt festen Abläufen (`src/motion.rs`)
- Suche mit Soforttreffern aus der ganzen Bibliothek, tolerant bei Tippfehlern und Umlauten, auch nach Personen.
  Tasten ohne Treffer sind abgedunkelt; tippen geht auch am Handy per QR-Code oder mit einer echten Tastatur.
- Neue, geänderte und gelöschte Titel erscheinen von selbst (WebSocket zu Jellyfin, `src/sync.rs`)
- „Bilder ändern“: Poster, Hintergrund und Schriftzug aus den Online-Quellen von Jellyfin wählen (nur Administratoren)
- Wiedergabe mit Fortsetzen, Springen, Tonspuren, Untertiteln (PGS und Text), Intro überspringen, Spulbildern und
  nächster Folge; gewählte Sprachen werden gemerkt. Intro und Spulbilder nur, wenn der Server sie liefert.
- Kapitelauswahl, Technik-Anzeige und Untertitelsuche im Internet (über ein Untertitel-Plugin am Jellyfin-Server)
- Kann der Fernseher eine Datei nicht abspielen, verpackt der Server sie neu oder rechnet sie um, ohne Nachfrage.
  MP4-Dateien mit einer zweiten Bildspur für Dolby Vision verpackt er immer gleich neu, der Fernseher lädt sie sonst endlos (Bild dann in HDR10)

| Taste | Oberfläche | Film |
|---|---|---|
| OK | öffnen, lang drücken: Menü | Pause / weiter |
| links / rechts | blättern, am rechten Rand zur A-Z-Leiste | 10 s zurück / 30 s vor (einstellbar); bei „Szene merken“ und „Einstellungen“ von Knopf zu Knopf; im Menü zwischen den Überschriften |
| hoch | Reihe wechseln, oben zu den Reitern | Zeitleiste und Knöpfe ein und aus, der Film läuft weiter |
| runter | Reihe wechseln | auf die Zeitleiste; bei „Nächste Folge“ oder „Überspringen“: ausblenden |
| Gelb | – | Szene merken |
| Blau | kleinen Film groß machen | Film klein in die Ecke |
| Zurück | eine Ebene zurück, am Ende beenden | einmal: Film beenden, zweimal: klein weiterschauen |
| Zeiger, Klick, Rad | alles direkt bedienbar, Reiter oben öffnen beim Draufzeigen (`src/aim.rs`), am Bildrand rollen Reihen und Seiten weiter | Zeitleiste, Knöpfe |

Ton, Untertitel und Qualität stehen auf der Detailseite neben „Abspielen“ hinter einem runden Symbol,
und im Film als runde Symbole mit demselben Menü (hoch, dann links / rechts und OK). „Original“ ist die unveränderte Datei; jede andere Qualität rechnet der Server um (H.264, HLS).
Die Qualität gilt für den Film oder die ganze Serie, bis die App beendet wird; den Standard legen die Einstellungen fest.

Bildrate: Videos bis 4K mit 120 Bildern/s spielt der Fernseher direkt. Die Oberfläche läuft mit 60 Hz, mehr bietet LGs
Grafiktreiber Apps nicht an.

Film in der Ecke (`src/mini.rs`): Nach dem ersten Zurück tritt der Film etwas zurück und wartet knapp eine halbe Sekunde auf das
zweite. Ohne zweites endet er, jede andere Taste holt ihn zurück. Klein erreicht man ihn mit runter am Seitenende oder hoch
aus der Leiste; Zurück auf der Startseite macht ihn wieder groß. Play, Pause und Stopp gelten dann dem kleinen Film.
Das Bild liegt auf einer Videoebene hinter dem Fenster, gezeichnet wird nur das Loch darin (`Gfx::punch`).

## Bauen (Windows, Git Bash)

    rustup target add armv7-unknown-linux-gnueabi
    python -m venv .toolchain && .toolchain/Scripts/python -m pip install ziglang cargo-zigbuild
    cp app/config.example.json app/config.json   # Serveradresse eintragen
    bash build.sh                                # -> release/*.ipk
    bash test.sh                                 # Tests bauen, laufen auf dem Fernseher
    bash build.sh --public                       # Paket zum Weitergeben -> release/public/

Alle LG-Bibliotheken werden erst zur Laufzeit geladen (`src/dl.rs`), ein webOS-SDK ist nicht nötig.
`tests/mock_server.py` spielt Jellyfin: App mit `{"testServer":"http://<pc>:<port>"}` starten.
Für umgerechnete Filme zeigt `HLS_DIR` auf einen Ordner mit `main.m3u8` und MP4-Segmenten.

## Eigenheiten

- Anmeldung und Einstellungen liegen im App-Ordner unter `data/`; Deinstallieren löscht sie.
- Der Startparameter `{"itemId":"…"}` öffnet einen Titel, auch wenn die App schon läuft. Von Skripten aus geht auch
  `POST http://127.0.0.1:8098/open/<id>`, nur vom Fernseher selbst erreichbar.
- Die Handy-Seite liegt auf Port 8097 hinter einem Zufallsschlüssel und nimmt nur bei offener Anmeldung, Suche
  oder Verbindungsseite eines Dienstes etwas an. Mit einem verbundenen Handy bleibt sie offen; „Handy trennen“ macht den
  Schlüssel ungültig. Sie läuft unverschlüsselt im Heimnetz.
- Für die Bewertungen fragt die App api.agregarr.org (IMDb), Wikidata und api.tvmaze.com, alle ohne Konto. Hinaus geht nur
  die IMDb-Nummer des Titels, abschaltbar unter „Bibliothek“. Rotten Tomatoes und TMDb stammen sonst vom Jellyfin-Server.
  Der HTTP-Client der App kann kein HTTPS, deshalb läuft das über das `libcurl` des Fernsehers.
- Seerr, Sonarr und Radarr: Adresse und API-Schlüssel liegen in `data/services.json` (nur für die App lesbar), die
  Schlüssel gehen nur an die eingetragene Adresse. Leere Adresse trennt die Verbindung.
- Die Reihen unter „Entdecken“ kommen von apis.justwatch.com und mdblist.com, ohne Konto. Welche Titel in der Bibliothek
  sind, bleibt auf dem Fernseher. Jede Reihe lässt sich abschalten.
- Kamerabild: `{"camera":{"snapshot":"http://<privates IPv4>/…","label":"Haustür","seconds":120,"alert":true}}`.
  Nur Adressen im Heimnetz, die Adresse wird nicht protokolliert, weil sie einen Schlüssel enthalten kann.
- „Dein Jahr“ zählt, wann ein Titel zuletzt lief; mehr merkt sich Jellyfin nicht. Mehrere Titel, die innerhalb von zwei
  Minuten abgehakt wurden, zählen nicht mit. Es wird nur gelesen, und nichts verlässt das Heimnetz.
- Filmreihen ohne Seerr: Die App fragt Wikidata einmal gesammelt nach den Reihen und JustWatch nach Postern der fehlenden
  Teile. Hinaus gehen nur öffentliche TMDb-Nummern und Titel. Das Ergebnis liegt zwei Wochen in `data/gaps.json`.
- Wissen in der Pause: Hinaus geht die IMDb-Nummer an Wikidata und der Artikelname an die Wikipedia. Abschaltbar unter „Wiedergabe“.
- Die eingelesenen Untertitel (`data/lines/`) und die Besetzungen für die Filmkarte (`data/cast.json`) bleiben auf dem
  Fernseher. Blu-ray-Untertitel sind Bilder und nicht durchsuchbar.
- Wer über eine Szene in einen Film springt, ändert erst nach zehn Minuten, wo es beim Fortsetzen weitergeht.
- Trailer für fehlende Titel sucht die App bei api.kinocheck.com. Hinaus geht nur die TMDb-Nummer.
- Mitteilung ans Handy: Unter Einstellungen → Server und App → Home Assistant Adresse und Webhook-ID eintragen. Die App
  schickt `{"open":true,"title":…,"text":…,"url":…}` an `/api/webhook/<ID>`, zum Zurücknehmen `{"open":false}`; die Automation
  dort macht daraus die Mitteilung. Der Link enthält einen eigenen Schlüssel, der nur das Eintippen erlaubt, nicht das
  Fernsteuern, und mit dem Beenden der App verfällt. Er funktioniert nur im Heimnetz.
- PIN vergessen: App beenden und in `data/prefs.json` die Einträge `pin` und `kids` löschen. Die PIN hält Kinder ab,
  sie ist kein Schutz gegen jemanden mit Zugriff auf den Fernseher per SSH.
- Einstellungen stehen in `prefs.json` unter `set`, nur Abweichungen vom Standard. Zum Ausprobieren nimmt die App mit
  `testServer` auch `{"set":{"Accent":2}}` als Startparameter, ohne es zu speichern.
- `{"mouse":[[ms,x,y,rad],…]}` mit `testServer` bewegt den Zeiger zu festen Zeiten nach dem Start, zum Prüfen ohne Fernbedienung; statt des Rads drückt 100 die Taste und 101 lässt sie los. `{"slow":8}` verlangsamt Federn und Überblendungen, damit Bildschirmfotos sie zeigen.
- Knöpfe über einem Film (`film_disc` in `src/frost.rs`): klarer runder Rand mit rund zwei Bildpunkten Glättung, durchscheinende Fläche. Breit auslaufende Ränder und Schatten wirken dort wie Schmutz.
- Design „Liquid Glass“ (`src/frost.rs`, Einstellung `Glass`): Die Seite wird erst in eine Textur gezeichnet, daraus entstehen zwei weiche Fassungen (Leiste und Knöpfe, Fenster).
  `Gfx::pane` und `lit_pane` legen sie unter jede Fläche, am Rand gebogen, dazu Tönung und Lichtkante (`rim`). Ohne die Einstellung zeichnen beide wie früher. Über dem Film gibt es kein weiches Bild, dort nur Tönung.
  Neue Flächen deshalb mit `pane` statt `round` zeichnen.
- Seitenwechsel: `App::keep` zeichnet die alte Seite in eine Textur, `scene` blendet sie über der neuen aus, sobald diese geladen ist
  (spätestens nach 350 ms). Kein Schleier über dem ganzen Bild: das wirkt wie ein Aufblitzen.
- Buchstabenleiste neben A-Z-Listen (`src/strip.rs`): Wer mit dem Zeiger daran entlanggleitet oder sie gedrückt hält, zieht die Liste mit;
  bloßes Parken am Rand bewegt nichts. Das Rad springt dort von Buchstabe zu Buchstabe, sonst wird es bei schnellem Drehen schneller,
  ebenso gehaltene Pfeiltasten.
- App-Icon: `python design/icons/heutiges/bauen.py <Datei.svg>`; bei jedem neuen Bild auch den Dateinamen ändern (Skript und `appinfo.json`).
- LGs SDL hat vor den Tastendaten ein Feld mehr als das normale SDL.
- Umgerechnete Filme müssen als HLS mit MP4-Segmenten kommen; mit MPEG-TS-Segmenten lädt LGs Player endlos.
- LGs Player kann keine Header senden, deshalb steht das Token in der Video-Adresse. Im Protokoll wird es geschwärzt.

- Untertitel in MKV-Dateien liest die App über das Inhaltsverzeichnis (Cues) in Teilstücken (`src/mkv.rs`), das dauert
  Millisekunden. Fehlt der Eintrag, liefert Jellyfin die Spur; beim ersten Mal liest es dafür die ganze Datei (Minuten).
- Startparameter `{"quiet":true}` ist zum Testen an echten Bibliotheken: keine Fortschrittsmeldung, keine Änderung am Server,
  keine gespeicherten Einstellungen. `{"rescue":1}` erzwingt das Neuverpacken, `{"rescue":2}` das Umrechnen.

## Offen

DVD-Untertitel (VobSub), ASS-Gestaltung, HTTPS zum Jellyfin-Server.

## Sprachen

- Deutsch steht im Quelltext und ist zugleich der Schlüssel. `src/lang/*.txt` enthält je Zeile `de|en|fr|es|it|nl`; Leerzeichen
  am Rand zählen mit, gerade Anführungszeichen sind nicht erlaubt (die Texte stehen auch in Skripten der Handy-Seite)
- `tr("…")` für feste Texte, `tf("… {} …", &[&x])` mit Werten; `{0}` `{1}` stellt in einer Übersetzung um. Fehlertexte bleiben
  im Code deutsch und werden erst beim Anzeigen nachgeschlagen (`lang::l`), damit Vergleiche stimmen
- Handy-Seite: Texte zwischen `⟦` und `⟧`, ersetzt beim Ausliefern
- Die Sprache kommt aus der Einstellung „Sprache“, sonst vom Fernseher (`getSystemSettings`, `localeInfo`), sonst aus der Umgebung.
  Die letzte Antwort des Fernsehers steht als `tv` in `prefs.json`. Entwicklungshilfe: Startparameter `{"locale": "fr-FR"}`
- Nach der Sprache richten sich auch JustWatch (Land des Fernsehers), Seerr, Wikidata, Wikipedia samt Wortlisten gegen Spoiler, Tastaturen,
  Datum, Komma und die Vorgabe für Untertitel
- Klappentexte (`src/told.rs`): Jellyfin speichert je Titel nur einen Text. Steht er in einer anderen Sprache, fragt die App über
  `POST /Items/RemoteSearch/Movie|Series` den TMDb-Text in der App-Sprache ab; das liest nur und ändert die Bibliothek nicht.
  Folgen kennt dieser Weg nicht: Ihre Texte kommen von JustWatch (fehlt die Sprache, dann englisch), ersatzweise englisch von TVmaze.
  Gemerkt wird alles in `data/texts.json`
- Genre-Namen stehen in `src/lang/genres.txt` und werden nur für die Anzeige übersetzt
- `python tests/lang_check.py` findet fehlende Übersetzungen und liegen gebliebene deutsche Texte

## Veröffentlichen

Version in `Cargo.toml` und `app/appinfo.json` erhöhen, `bash build.sh --public`, Release `v<Version>` mit den drei Dateien aus `release/public/` anlegen,
dann `homebrew.json` einchecken. Diese Liste liest der Homebrew Channel; sie muss zur Prüfsumme des hochgeladenen Pakets passen, also danach nicht neu bauen.

## Demo-Video

`docs/demo.mp4` (720p) und `docs/screens/` entstehen aus einer erfundenen Sammlung, siehe `design/demo/LIESMICH.md`.
