# Tutorial videos

How the PeroxIDE videos are made: the formula, approved with Rust from Zero Part 1 (cut
2, 2026-12-01). Everything is made on this machine from a script: the IDE records
itself, Chatterbox speaks the narration, and Rivet, the anvil narrator, is drawn frame
by frame. An episode can be re-made whenever the IDE changes.

## The formula

**On screen**
- PeroxIDE as an app window (title bar, traffic lights, soft shadow) on a calm, neutral
  desktop. The camera eases in on results (the terminal output) and back out.
- **Rivet** narrates from beside the window. Rules for Rivet:
  - It points with the artist's own short stub arm, which swings out at its own length,
    at most about 40 degrees up. Arms never stretch, never have fists or fingers, and
    never rise above the head. The drawn left arm stays as it is.
  - To point at something far away it hops along the floor to stand near it (never over
    it), with a shadow under it, leans in, and faces it (it can be mirrored; the
    headband's dots stay red, yellow, green). It hops home before a zoom.
  - Its head is never cut off, hopping included.
  - It blinks, glances, breathes, bobs while talking; it hops or smiles when something
    works; it waves at the start and the end.
- What Rivet points at gets a soft orange ring.
- On-screen captions are drawn last, as a dark label at the bottom centre: nothing,
  Rivet included, covers them.
- When the narration mentions downloading PeroxIDE, a browser window with the website's
  download page replaces the IDE and scrolls from top to bottom.
- Intro: Rivet hops in and waves beside the title, with the jingle (no talking). Outro:
  what's next and the download link, Rivet waving.

**Sound**
- Voice: Chatterbox, in VCTK speaker p244's voice (`voices/p244.wav`, a woman from
  Manchester). Spoken a sentence at a time, with pauses set by the punctuation.
- Lip-sync: the mouth follows the narration's loudness 30 ms ahead, shut between
  words. Check every episode with `check_lipsync.py` (offset 0 or -1 frames, mouth shut
  in silence and open in speech, 100% each), and look at its filmstrip.
- The jingle (`build/jingles`, cut from `Tech_Tutorial_Stinger.mp3`) on the intro and outro.

**Words**
- Calm, plain, for someone who has never programmed. Short sentences; full stops where a
  speaker would breathe.
- PeroxIDE is said "peroxide". Part 1 alone introduces it as "Perox-I-D-E, or peroxide…
  you know, a chemical that causes rusting".
- Point out what the IDE does by itself that a beginner may notice (the grey type hints,
  the closing brace), and tell them not to worry.
- The terminal prompt is "MyComputer" (never the real user or host name). The programs
  are made under `/Users/Shared/rust-from-zero` (`PEROX_VIDEO_WORK`), so the path cargo
  prints in the Output panel names no one either. Check a still of each build.
- Every episode steers viewers to PeroxIDE: the download link is said, shown as a
  caption, shown on the website, and on the outro, and is in the description.
- The YouTube description has chapters from 0:00 and credits the voice (VCTK, CC BY 4.0).

**Review**
- Each cut goes on a new review page (an artifact); earlier ones stay for reference.
- The review copy is 720p to fit the page; the master is 1080p.
- Masters, subtitles and the description go to `build/`.

## Files

| File | What it does |
|---|---|
| `episodes/epNN_*.py` | An episode: titles, YouTube text, and narration segments, each with what happens while it's said. `pilot.py` is the one-minute pilot of the format. |
| `record.py` | Speaks the segments (Chatterbox, `--ref` voice), drives PeroxIDE over MCP in step, records the IDE's frames, and notes Rivet's cues (located on screen with `view.locate`). |
| `direct.py` | Turns a recording into the episode: the stage, the camera, Rivet, lip-sync, captions, the website; intro and outro; subtitles and the YouTube description. |
| `scene.py` | The desktop, the window, the camera, the highlight ring, the browser, captions. |
| `character/` | Rivet: `cutout.py` and `rig.py` make the rig from the artist's picture (`anvil-source.png`), `anvil.py` draws it. |
| `check_lipsync.py` | Measures lip-sync on a finished episode, and draws a filmstrip. |
| `site_shot.sh` | Captures the website's download page for the browser moments. |
| `tts_chatterbox.py` | The narration, run in the Chatterbox environment. |
| `make_video.py`, `jingle.py` | The first pipeline (Kokoro voice); `direct.py` uses its subtitle and description code. |

## Make an episode

```sh
cd media
# Once: the two Python environments (the voice model downloads on first use, ~3 GB).
uv venv --python 3.12 .venv && uv pip install --python .venv/bin/python numpy scipy pillow soundfile imageio-ffmpeg opencv-python-headless faster-whisper
uv venv --python 3.11 .tts-venv && uv pip install --python .tts-venv/bin/python chatterbox-tts "setuptools<81"
.venv/bin/python character/cutout.py && .venv/bin/python character/rig.py   # Rivet's rig, into character/build
# The jingles: build/jingles/jingle-intro.wav and jingle-outro.wav, cut from the stinger.

# Each episode (about 3 hours on an M-series Mac for 8 minutes: ~30 min of narration,
# the recording in real time, then ~2 hours of rendering on 7 cores).
PYTHON=.venv/bin/python ./site_shot.sh                 # the download page, if the site changed
cargo build --release -p peroxide
.venv/bin/python record.py episodes/ep01_first_program.py build/ep01 --ref voices/p244.wav
.venv/bin/python direct.py build/ep01 --jingles build/jingles --workers 7
.venv/bin/python check_lipsync.py build/ep01 --strip 30 --face 60 720 460 1000
```

`words.py` prints when each word of the narration is said (after `record.py
--only-audio`), to set the `("at", s)` cues before recording.

`direct.py --seconds 20` renders only the start, to check a change. Narration is cached
by text and voice, so re-recording after a script change only speaks what changed. The
recording uses its own IDE (port 27895, its own settings), never the one you work in.

## Writing an episode

Each segment is `{"say": "…", "do": [actions], "pause": seconds}`, with optional
`"chapter"` (for the YouTube chapters) and `"spoken"` (what's said, when it should
differ from the subtitles). The actions run while the segment is spoken, in order:

| Action | Does |
|---|---|
| `("at", s)` | Waits until `s` seconds into the segment |
| `("cmd", id, args)` | Runs any IDE command; `{WORK}` in arguments is the episode's scratch folder |
| `("type", text, chars_a_second)` | Types like a person (brackets close themselves, as in the IDE) |
| `("keys", "⌘R")` | Shows a shortcut on screen |
| `("clear", file)` | Empties a file |
| `("wait", s)`, `("wait_build", s)` | Waits, or waits for the build and then `s` |
| `("point", what, s)` | Rivet points at `what` for `s` seconds: a `view.locate` key (`menu.File`, `toolbar.build.run`, `panel.terminal`, `explorer.src/main.rs`…) or `(line, column, end_column)` in the editor |
| `("zoom", what, factor, s, ring)` | The camera eases in on `what`; `ring` adds the highlight |
| `("hop",)`, `("wave", s)`, `("happy", s)` | Rivet hops, waves, or smiles with its eyes shut |
| `("caption", text, s)` | A caption on the top layer |
| `("website", s)` | The browser with the download page, scrolling, for `s` seconds |

Time cues to the voice: a segment's sentence starts can be read from its narration
file (`build/epNN/audio/`) once it has been spoken.
