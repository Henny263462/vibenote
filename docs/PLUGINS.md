# Plugins (plan)

Nothing of this exists yet. This page fixes the direction so that the app grows towards it.

## Goals

- A plugin can never crash the app or read files it was not given
- One file per plugin, the same on every machine
- Any language that compiles to WebAssembly works, Rust comes first

## How it should work

A plugin is a folder in `%LOCALAPPDATA%\VibeNote\plugins`:

```
wordcount/
  plugin.json
  plugin.wasm
```

```json
{
  "format": "vibenote/plugin@1",
  "id": "org.example.wordcount",
  "name": "Word count",
  "version": "1.0.0",
  "api": 1,
  "needs": ["pages.read", "commands"]
}
```

`plugin.wasm` is a WebAssembly component that runs in [Wasmtime](https://wasmtime.dev). It has no access to disk, network or clock. It gets only the functions listed in `needs`, and the app asks the user before it turns a plugin on.

| Right | Allows |
| --- | --- |
| `commands` | Add commands to the palette, with shortcuts |
| `pages.read` | Read text, links, tags and tasks |
| `pages.write` | Change pages through the normal edit path, so undo and history work |
| `blocks` | Draw a code block of a certain language, for example `mermaid` |
| `panel` | Show a view in the right panel, described as data and not as pixels |
| `net:example.org` | Load from this one host |

Events: page opened, page saved, page renamed, notebook opened.

Limits: every call has a time and memory budget. A plugin that exceeds it is stopped and the app says so.

## What is prepared

- Every action is a command with an id in `crates/app/src/commands.rs`. Plugin commands join the same table
- `crates/core` knows nothing about windows, so the same functions can be offered to plugins
- `Book` already tells its listeners about opened, moved, removed and changed pages
- Unknown fields in the files are kept, so a plugin can store its own data in a page

## Steps

1. Load components, `commands` and `pages.read`
2. `pages.write` and events
3. `blocks` and `panel`
4. A list of plugins inside the app
