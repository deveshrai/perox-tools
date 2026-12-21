# Assistant

A PeroxIDE showcase sample: a chat assistant that runs on this device. Its built-in engine
runs language models in the app itself, in pure Rust: no server to install, and nothing
sent anywhere. The same source runs on Windows, macOS, Linux and Android tablets.

![Tool calls with the built-in engine](docs/tools.png)

- **A built-in engine.** Qwen2.5 models in GGUF, the format llama.cpp uses, run in-process
  with [candle](https://github.com/huggingface/candle) on the CPU: about 20 tokens a
  second for the 1.5B model on an Apple-silicon Mac, about 12 on an Android emulator for
  the 0.5B one. Four models to choose from in the Model tab, downloaded from Hugging Face
  in the app with progress: 0.5B, 1.5B, Coder 1.5B and 3B.
- **Or a server**: Ollama, or any OpenAI-compatible server such as llama.cpp's
  `llama-server` or LM Studio, with a connection test.
- **Streaming**: answers appear as they're written; Stop ends one.
- **Tool calling**: a calculator, the clock and a web page reader come with it. The model
  calls them (several at once if it likes), sees the results and carries on; each call and
  result shows as a card.
- **MCP**: connect Model Context Protocol servers over HTTP (`http://…/mcp token`) or, on
  desktops, a command (`npx -y @modelcontextprotocol/server-filesystem ~/notes`). Their
  tools join the model's. PeroxIDE's own MCP server works too: the assistant can drive
  the IDE.
- **Project assistant**: choose a folder and the assistant can list, read and search its
  files, and nothing outside it, to answer about the code.
- **Plan, do, review**: a planner writes a plan using the tools there are, the assistant
  follows it, and a reviewer checks the answer and gives the final one.
- **Code**: code blocks with Copy and Save.
- **Chats** are kept (SQLite), titled from their first message.

| | |
|---|---|
| ![MCP: PeroxIDE's own server](docs/mcp.png) | ![Code](docs/code.png) |
| ![Project assistant, plan, do, review](docs/project.png) | |

## Run it

```sh
cargo run -p ai-assistant --release           # from the PeroxIDE repository
cargo run -p ai-assistant --release -- --ask "What is 1234 * 5678?"
cargo run -p ai-assistant --release -- --project path/to/code --tab 2
cargo test -p ai-assistant
```

Download a model in the Model tab first (0.5B, 469 MB, is the quickest to try). Debug
builds work too: the workspace optimises candle even in them.

Or open it in PeroxIDE (*File › Open Sample…*, also on Android) and press Run.

## How it's made

Every window and part was made in PeroxIDE's form designer, driven over MCP by an AI agent
(Claude Code). [BUILDING.md](BUILDING.md) is the record.

- `ui/main_window.slint`: chats, the conversation and composer, and the Model, Tools and
  Project panel; `ui/parts/`: MessageView (text, code, tool call and result blocks),
  SessionRow, ModelCard, ToolRow, ServerRow, Tabs.
- `src/llm.rs`: the engines (built-in, Ollama, OpenAI-compatible), Qwen's chat format and
  tool calls; `src/agent.rs`: a turn, with tools, and plan, do, review; `src/tools.rs`: the
  built-in tools; `src/mcp.rs`: MCP over HTTP and stdio; `src/models.rs`: the model
  catalogue and downloads; `src/store.rs`: chats and settings; `src/main.rs`: the window.

Models: Qwen2.5 by Alibaba Cloud (Apache 2.0, Qwen licence for 3B), from Hugging Face.
