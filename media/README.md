# Tutorial videos

How the PeroxIDE videos are made. Everything is generated on this machine: the screen
recordings come from the IDE itself, the voice from a local neural text-to-speech model,
the jingle from a synthesizer in code. An episode is a script, so it can be re-made
whenever the IDE changes.

| File | What it does |
|---|---|
| `episodes/epNN_*.py` | An episode: its title, and narration segments, each with what the IDE does while it's said. |
| `record.py` | Speaks each segment (Kokoro, a British voice), drives PeroxIDE over MCP in step with it, and records the IDE's own frames (`record.start`), with the screen locked or not. |
| `make_video.py` | Intro (the PeroxIDE animation, title, jingle), the recording with its narration, outro; subtitles. 1080p H.264. |
| `jingle.py` | The intro and outro jingle, synthesized. |

## Make one

```sh
# Once: tools, the voice model (Apache-2.0, about 350 MB), the animation and the jingle.
uv venv .venv && uv pip install --python .venv/bin/python kokoro-onnx soundfile numpy pillow imageio-ffmpeg
mkdir -p models && cd models && for f in kokoro-v1.0.onnx voices-v1.0.bin; do
  curl -LO https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/$f; done && cd ..
cargo run -p perox-brand --release --example frames -- build/anim 760 120
.venv/bin/python jingle.py build

# Each episode.
cargo build --release -p peroxide
.venv/bin/python record.py episodes/ep01_first_program.py build/ep01
.venv/bin/python make_video.py build/ep01 --anim build/anim --jingles build
```

Voices: `bm_george` (the default), `bm_fable`, `bm_lewis`, `bm_daniel`; `--voice` and
`--speed` change them.

## Writing an episode

Each segment is `{"say": "…", "do": [actions], "pause": seconds}`. The actions run while
the segment is spoken, in order: `("cmd", id, args)` any IDE command; `("type", text,
chars a second)` types like a person; `("keys", "⌘R")` shows a shortcut on screen;
`("caption", text, seconds)`; `("at", seconds)` waits until that far into the segment;
`("wait", seconds)`; `("wait_build",)` until the build is done; `("clear", file)`. `{WORK}`
in arguments is the episode's scratch folder.
