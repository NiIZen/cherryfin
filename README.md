# Cherryfin Native

![Cherryfin Native](docs/icon160.png)

Native Jellyfin client for LG webOS TVs, written in Rust. There is no browser inside: SDL2 draws the interface, and the TV's own media player plays the original file.
Independent project, not affiliated with LG, Apple or the Jellyfin project.

The app was written entirely by Claude Code.

> [!IMPORTANT]
> **Tested on one TV only:** LG OLED C3 (2023, OLED77C39LC), rooted, webOS 26 (11.2.0), firmware 43.21.71.
> Other models, other webOS versions and TVs without root have not been tried yet. It may work there, but nobody has checked. Please report how it goes under [Issues](../../issues), with model and webOS version.

[![Demo video](docs/demo.webp)](docs/demo.mp4)

*Click the preview for the full video (recorded with 0.9.8). All movies, shows, people and ratings in it and in the pictures are invented; the artwork was drawn for this demo.*

## Special features

**New in 0.9.9**

| | |
| --- | --- |
| ![Profiles](docs/screens/profiles.jpg) | ![Home with your own picture at the top right](docs/screens/home.jpg) |
| **Who's watching?** Everybody in the house stays signed in and keeps their own progress, favorites, kept scenes and languages. | **One press to change over.** Your own picture at the top right opens the choice. With two people the other one is already selected. |
| ![A requested movie has arrived](docs/screens/ready.jpg) | ![Next season on the series page](docs/screens/seasons.jpg) |
| **Your request is here.** The TV and your phone tell you as soon as something you requested can be watched. With Seerr and Home Assistant this also works while the TV is off. | **The next season, before you have it.** A series page also shows seasons that are announced, or out but missing in your library, with dates and episodes. OK requests them through Seerr. |

**Trailers inside the app**, also new: they play in a window of their own instead of the YouTube app, and the remote can pause and wind them. This needs the small second package “Cherryfin Trailer”.

**Also special**

- **Finer winding:** hold OK on the time line and pull up; the higher, the finer. One press takes you back after a jump.
- **Quote search:** type a line from a movie and it starts at that point.
- **Movie map:** wander from movies to people and on to other movies.
- **“Surprise me”:** a few questions, one suggestion. **“Must be over by …”** only offers what still fits tonight.
- **Missing parts:** finds the gaps in your movie series and requests them.
- **Background facts** while a movie is paused, without spoilers, and **two subtitles** at once.
- **The phone** types for you, works as a remote control and gets a note when the TV waits for text.

## Pictures

| | |
| --- | --- |
| ![Liquid Glass home](docs/screens/glass-home.jpg) | ![Movies](docs/screens/movies.jpg) |
| ![Movie page](docs/screens/details.jpg) | ![Player](docs/screens/player.jpg) |
| ![Time line with chapters and preview](docs/screens/timeline.jpg) | ![Finer winding: hold OK and pull up](docs/screens/finer.jpg) |
| ![Request titles](docs/screens/requests.jpg) | ![Surprise me](docs/screens/surprise.jpg) |
| ![Search](docs/screens/search.jpg) | ![Movie map](docs/screens/map.jpg) |
| ![Liquid Glass](docs/screens/glass.jpg) | ![Player with Liquid Glass](docs/screens/glass-player.jpg) |
| ![Saved scene](docs/screens/scene.jpg) | ![Kids mode](docs/screens/kids.jpg) |
| ![Year in review](docs/screens/review.jpg) | ![Sign in](docs/screens/signin.jpg) |

**Languages:** German, English, French, Spanish, Italian and Dutch. The app follows the language of the TV; you can also pick one in the settings (first entry). The translations were machine-made and have not been checked by native speakers, corrections are welcome.

## Does it need a rooted TV?

It is built to work without root. The app is a normal webOS package, runs inside the TV's app sandbox with its own restricted user, and uses no root functions.

| | Regular TV, Developer Mode | Rooted TV, Homebrew Channel |
| --- | --- | --- |
| Installing | from a computer | from a computer or on the TV |
| Expiry | LG removes the app when the Developer Mode session runs out, so renew it in time | none |

- webOS 5 (2020 models) is the minimum by design, not by test; the app relies on a video window function of webOS 5 and newer.
- On some TVs, Developer Mode is known to block video in native apps. If the interface works but no video starts, please report the model.

## Installing without root

1. Create a free LG developer account and install the **Developer Mode** app from the LG Content Store on the TV.
2. Sign in there, turn on **Dev Mode Status** and then **Key Server**.
3. Install [webOS Dev Manager](https://github.com/webosbrew/dev-manager-desktop) on a computer in the same network and add the TV.
4. Download `org.cherryfin.nativetv_<version>_arm.ipk` from [Releases](../../releases/latest) and install it in Dev Manager under **Apps**. For trailers inside the app also install `org.cherryfin.nativetv.trailer_<version>_all.ipk`; without it they open in the YouTube app.

Extend the session in the Developer Mode app from time to time. Once it has expired, the apps installed this way are gone, including their sign-in and settings.

## Installing with the Homebrew Channel (rooted)

1. Open the Homebrew Channel on the TV and go to its settings.
2. Choose **Add repository** and enter this address. The address of the GitHub page itself does not work.

       https://raw.githubusercontent.com/NiIZen/cherryfin/main/homebrew.json

3. Go back to the list, open **Cherryfin Native** and install it. Later versions show up there as an update. **Cherryfin Trailer** in the same list plays trailers inside the app; without it they open in the YouTube app.

## First start

The app looks for Jellyfin servers in the home network. Sign in with your phone (QR code), Quick Connect, or name and password. The password is neither stored nor logged.

The connection to the Jellyfin server is plain **HTTP**, HTTPS is not supported yet. Use the app in your home network only.

## Features

- Movies, shows, collections, genres, favorites and a search that tolerates typos and also takes text from the phone
- Direct play including HDR and Dolby Atmos as far as the TV supports it; otherwise the server repackages or converts the file
- Audio tracks, text and PGS subtitles, two subtitles at once, chapters, skip intro, next episode, preloading for a fast start
- A time line for the Magic Remote: point at it and it opens up with time marks, chapters and a preview; hold OK and pull up to wind finer; one press takes you back after a jump
- Quote search: type a line and the movie starts at that point (reads the text subtitles of the library while the app is open)
- Favorite scenes, background facts while paused, “must be finished by …”, missing parts of movie series, a map of movies and people
- Keep watching in the corner while you browse: press Back twice during a movie (once ends it)
- Two looks: classic, or Liquid Glass with bars, buttons and windows that let the background shine through
- “Surprise me”: a few questions, one suggestion
- Profiles for everybody in the house, trailers inside the app, announced and missing seasons on the series page
- Phone as remote control, SyncPlay, kids mode with PIN, yearly review
- Optional: requests through Seerr with a note on the phone once the title has arrived, starting with the missing parts of your film series, calendar from Sonarr and Radarr, notifications and camera picture through Home Assistant

How to connect the phone and Home Assistant, with ready-made automations: [Phone and Home Assistant](docs/PHONE-AND-HOME-ASSISTANT.md).

## What leaves the home network

No tracking and no account with the app. For extras it asks public services, using only public title numbers and names:

| Service | For |
| --- | --- |
| api.agregarr.org, Wikidata, api.tvmaze.com | ratings, movie series, new seasons |
| Wikipedia (in your language) | facts while paused |
| JustWatch, mdblist.com | rows under “Discover”, posters of missing titles |
| api.kinocheck.com, YouTube (its own player with “Cherryfin Trailer”, else the YouTube app) | trailers |

Ratings, facts, new seasons and the discover rows can be turned off in the settings.

## Building

    rustup target add armv7-unknown-linux-gnueabi
    python -m venv .toolchain && .toolchain/Scripts/python -m pip install ziglang cargo-zigbuild
    bash build.sh --public     # Windows with Git Bash -> release/public/

Structure, quirks and test helpers are described in [docs/ENTWICKLUNG.md](docs/ENTWICKLUNG.md) (German).

## License

[GPL-3.0](LICENSE). Third-party software: [THIRD-PARTY.md](THIRD-PARTY.md).
