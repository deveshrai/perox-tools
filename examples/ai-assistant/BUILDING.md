# Building Assistant with PeroxIDE

How this sample was made: by an AI agent (Claude Code) driving PeroxIDE over MCP, with the
IDE's own commands. The brief: Ollama and llama.cpp, chat sessions, tool calling, MCP, a
project assistant mode and streaming responses, with the stretch goals of multi-agent
workflows and a code generation assistant. Every form had to be made in the designer.

## The engine: llama.cpp's models, in Rust

The brief's owner asked for the model to run inside the app, natively in Rust, rather than
needing an Ollama or llama.cpp install. That's candle: it reads GGUF, llama.cpp's
format, and runs quantized Qwen2 models on the CPU. Before any design, a 60-line test
checked it end to end:

- built for macOS and cross-built for Android, with tokenizers' pure-Rust regex
  (`unstable_wasm`) instead of Oniguruma's C;
- Qwen2.5 0.5B Q4_K_M answered "Name three planets" correctly at 19 tokens a second on the
  Mac and 12 on the Android tablet emulator.

Ollama and OpenAI-compatible servers (llama.cpp's own server among them) are there too, as
engines to switch to.

## 1. The parts

**MessageView** is a message as blocks, each a kind: prose, code (a dark box with its
language, Copy and Save), a tool call, a tool's result, or a note. Its struct holds an
array of another struct, `Message { …, blocks: [Block] }`, repeated inside with
`for b in root.msg.blocks` and an `if b.kind == …` for each kind. The others:
**SessionRow**, **ModelCard** (download progress, Use), **ToolRow** (a Switch),
**ServerRow**, **Tabs**.

> **Gap: a struct that uses another struct, declared in the same file, came before it.**
> `designer.declare_struct` put each new struct right after the imports, so `Message`
> landed above `Block` and Slint refused the unknown type. **Fix:** a new struct goes after
> the file's other structs.

## 2. The window

Three columns: the chats; the conversation (a ListView of MessageViews, an empty state,
the composer with Send that becomes Stop); and a panel with Model, Tools and Project tabs.

Copying a code block to the clipboard needed no Rust: the window has a hidden `TextInput`,
and MessageView's `copy_clicked` handler, written in the designer, runs
`clip.text = text; clip.select-all(); clip.copy();`.

Work on threads (the model, downloads, MCP connections, server tests) hands its events to
the window through a channel, then calls `background_done`, a callback declared for it.

## 3. The code

```
file.write { path: "src/llm.rs", … }      // engines, ChatML, tool-call parsing (tests)
file.write { path: "src/agent.rs", … }    // a turn with up to six tool rounds; plan, do, review
file.write { path: "src/tools.rs", … }    // calculator, clock, web pages, project files (tests)
file.write { path: "src/mcp.rs", … }      // MCP over HTTP and stdio (tests, with a stdio server in sh)
file.write { path: "src/models.rs", … }   // the catalogue and downloads
file.write { path: "src/store.rs", … }    // chats and settings (tests)
file.write { path: "src/main.rs", … }     // the window
build.build {}                            // built the first time
build.snapshot { args: ["--ask", "What is 1234 * 5678? Then tell me today's date."] }
```

## 4. Look, fix, look again

Every screenshot here is the app answering a real question with a real model, the 0.5B and
1.5B models running in the app.

- The first answer called the calculator and the clock in one reply, but only the first
  call's card showed: the second went to "the last message", which by then was the first
  call's result. Calls now go to the latest answer.
- The calculator read `-2^2` as 4 (the minus bound tighter than the power); it's -4 now,
  and the test checks it.
- The speed shown counted reading the prompt; it's generation's now (about 20 tokens a
  second for 1.5B).
- Asked to use PeroxIDE's tools, the model answered without them: `--ask` sent the
  question before the MCP connection was up. With `--mcp`, the app connects first. It then
  called PeroxIDE's `execute` with `app.info` and reported the IDE's version and project.
- A server connected twice (saved, then given again); an address that's connected is
  skipped.
- In project mode the 1.5B model fetched `github.com/username/…/README.md` with the web
  reader instead of reading the local file, and the planner suggested `git` and `nano`.
  The planner is now told which tools exist, and project mode offers the project tools
  without the web reader. Then it listed the files and answered from them.
- Markdown headings and bold markers showed as `###` and `**`; prose drops them.
- The composer's hint promised Ctrl+Return, which it doesn't do; the hint is just a hint
  now.
- A big MCP server (PeroxIDE has four tools, others have dozens) could fill a small model's
  prompt: the model is given at most 24 tools, those switched on in the Tools tab.

Not done: the brief's voice mode (it needs speech recognition and synthesis on every
system, a sample of its own).
