# Repo Scout

A local AI agent that answers questions about any code folder. Built in Rust with [Rig](https://github.com/0xPlaygrounds/rig), [Axum](https://github.com/tokio-rs/axum) and [Ollama](https://ollama.com).

<!-- Add a screenshot: ![Repo Scout](docs/screenshot.png) -->

Watch the full build: YOUR_VIDEO_LINK

## Features

- Lists, searches and reads files to find real answers
- Shows every step on a live diagram
- Saves your chats, grouped by folder
- Runs on your own computer, with no API key
- Read only, and locked to the folder you choose

## Quick start

You need [Rust](https://rustup.rs) 1.97.1 or newer and [Ollama](https://ollama.com/download).

```sh
ollama pull qwen3.5:9b
git clone https://github.com/YOUR_GITHUB_USERNAME/repo-scout
cd repo-scout
cargo run --release
```

Open http://localhost:3000.

To change the model, port or limits, copy `.env.example` to `.env` and edit it. On a computer with about 8 GB of RAM, use `MODEL=qwen3.5:4b`.

## How it works

| File | What it does |
|---|---|
| `src/agent.rs` | Builds the Rig agent and runs the loop |
| `src/tools/` | The three tools, and the sandbox that keeps them in one folder |
| `src/routes.rs` | The web server and event stream |
| `src/chats.rs` | Saves chats as JSON files |
| `src/folders.rs` | Lists folders for the picker |
| `static/` | The interface, in plain HTML, CSS and JavaScript |

## Safety

- The server only accepts connections from your own computer.
- Tools can't leave the chosen folder, even through links.
- `.env` files and private keys are never read.
- Files ignored by `.gitignore` don't appear in lists or searches.

The model can still be wrong. Check its answer against the files it mentions.

## Tests

```sh
cargo test
```

## License

[MIT](LICENSE). The Codynn name and logo are not covered by this license. Replace them if you publish your own version.
