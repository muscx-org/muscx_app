"""Local synthetic library for emulator UI/audio checks; no real music or accounts.

Run: python scripts/dev/mock-subsonic.py
Then: adb reverse tcp:18080 tcp:18080
Connect the native debug app to http://127.0.0.1:18080 with any test credentials.
"""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlparse, parse_qs
from io import BytesIO
import json
import threading
import wave

ROOT = Path(__file__).resolve().parents[2]
ART = ROOT / "crates/muscx-desktop/assets/art"
CATALOG = [
    ("Glass Harbor", "Clara Vance", "album_midnight_reverie.jpg"),
    ("Analog Letters", "The Paper Kites", "album_analog_letters.jpg"),
    ("Solaris Echoes", "Nils Frahm", "album_solaris_echoes.jpg"),
    ("Paper Lanterns", "Hana Vu", "album_paper_lanterns.jpg"),
    ("Subterranean Bloom", "Burial", "album_subterranean_bloom.jpg"),
    ("In Rainbows", "Radiohead", "art_in_rainbows.jpg"),
]
ALBUMS = [dict(id=f"album-{i}", name=name, artist=artist, artistId=f"artist-{i}", coverArt=f"cover-{i}", songCount=3, duration=270, year=2026, created=f"2026-12-{23-i:02d}T00:00:00Z") for i, (name, artist, _) in enumerate(CATALOG)]
TRACKS = [dict(id=f"song-{i}-{j}", title=["Glass Harbor", "Velvet Static", "Midnight Signal"][j] if i == 0 else f"{album['name']} {j+1}", artist=album["artist"], artistId=album["artistId"], album=album["name"], albumId=album["id"], coverArt=album["coverArt"], track=j+1, duration=90, suffix="wav", contentType="audio/wav", bitDepth=16, samplingRate=8000) for i, album in enumerate(ALBUMS) for j in range(3)]
ARTISTS = [dict(id=f"artist-{i}", name=artist, albumCount=1, coverArt=f"cover-{i}") for i, (_, artist, _) in enumerate(CATALOG)]
PLAYLIST = dict(id="playlist-1", name="Evening collection", owner="review", comment="A synthetic playlist for native UI checks", songCount=6, duration=540, coverArt="cover-0", public=False)
buffer = BytesIO()
with wave.open(buffer, "wb") as audio:
    audio.setnchannels(1)
    audio.setsampwidth(2)
    audio.setframerate(8000)
    audio.writeframes(bytes(8000 * 2 * 90))
WAV = buffer.getvalue()
saved_queue = None
lock = threading.Lock()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass  # Authenticated URLs must not appear in request logs.

    def binary(self, data, content_type):
        start, end = 0, len(data) - 1
        ranged = self.headers.get("Range", "")
        if ranged.startswith("bytes="):
            first, _, last = ranged[6:].partition("-")
            start = int(first or 0)
            end = min(int(last) if last else end, end)
        if start >= len(data):
            self.send_response(416)
            self.end_headers()
            return
        self.send_response(206 if ranged else 200)
        self.send_header("Content-Type", content_type)
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Length", str(end - start + 1))
        if ranged:
            self.send_header("Content-Range", f"bytes {start}-{end}/{len(data)}")
        self.end_headers()
        try:
            self.wfile.write(data[start:end+1])
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_GET(self):
        global saved_queue
        url = urlparse(self.path)
        method = url.path.rsplit("/", 1)[-1].removesuffix(".view")
        params = parse_qs(url.query)
        one = lambda key, default="": params.get(key, [default])[0]
        if method == "stream":
            return self.binary(WAV, "audio/wav")
        if method == "getCoverArt":
            try:
                cover = ART / CATALOG[int(one("id").split("-")[-1])][2]
                return self.binary(cover.read_bytes(), "image/jpeg")
            except (ValueError, IndexError, FileNotFoundError):
                self.send_error(404)
                return
        body = dict(status="ok", version="1.16.1", type="Synthetic library")
        if method == "getAlbumList2":
            albums = ALBUMS[::-1] if one("type") == "random" else ALBUMS
            body["albumList2"] = dict(album=albums[:int(one("size", "500"))])
        elif method == "getArtists":
            body["artists"] = dict(index=[dict(name="A-Z", artist=ARTISTS)])
        elif method == "getPlaylists":
            body["playlists"] = dict(playlist=[PLAYLIST])
        elif method == "getAlbum":
            album = next(a for a in ALBUMS if a["id"] == one("id"))
            body["album"] = dict(album, song=[t for t in TRACKS if t["albumId"] == album["id"]])
        elif method == "getArtist":
            artist = next(a for a in ARTISTS if a["id"] == one("id"))
            body["artist"] = dict(artist, album=[a for a in ALBUMS if a["artistId"] == artist["id"]])
        elif method == "getPlaylist":
            body["playlist"] = dict(PLAYLIST, entry=TRACKS[:6])
        elif method == "getSong":
            body["song"] = next(t for t in TRACKS if t["id"] == one("id"))
        elif method in ("search3", "getStarred2"):
            query = one("query").casefold()
            matches = lambda item: query in json.dumps(item).casefold()
            body["searchResult3" if method == "search3" else "starred2"] = dict(song=[t for t in TRACKS if matches(t)], album=[a for a in ALBUMS if matches(a)], artist=[a for a in ARTISTS if matches(a)])
        elif method == "getOpenSubsonicExtensions":
            body["openSubsonicExtensions"] = [dict(name="indexBasedQueue", versions=[1])]
        elif method in ("savePlayQueue", "savePlayQueueByIndex"):
            with lock:
                ids = params.get("id", [])
                index = int(one("currentIndex", "0"))
                if method == "savePlayQueue" and one("current") in ids:
                    index = ids.index(one("current"))
                saved_queue = dict(entry=[next(t for t in TRACKS if t["id"] == i) for i in ids], currentIndex=index, position=int(one("position", "0")), changedBy="Native review")
        elif method in ("getPlayQueue", "getPlayQueueByIndex"):
            with lock:
                body["playQueueByIndex" if method.endswith("ByIndex") else "playQueue"] = saved_queue or {}
        elif method == "getLyricsBySongId":
            body["lyricsList"] = dict(structuredLyrics=[dict(synced=True, lang="en", line=[dict(start=0, value="A quiet moment"), dict(start=10000, value="Across the harbor"), dict(start=20000, value="The evening comes around")])])
        payload = json.dumps({"subsonic-response": body}).encode()
        return self.binary(payload, "application/json")


if __name__ == "__main__":
    print("Synthetic music server: http://127.0.0.1:18080", flush=True)
    ThreadingHTTPServer(("127.0.0.1", 18080), Handler).serve_forever()
