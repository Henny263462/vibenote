# Sync (plan)

Nothing of this exists yet. This page fixes the direction so that the file format stays ready for it.

## Goals

- Your own server: one small program, one folder, no other services
- Works without a connection, catches up later
- Never loses a word or a stroke. When in doubt both versions stay

## How it should work

The unit is the file. The server knows for each notebook a list of path, content hash and revision, and stores contents by hash.

1. The client keeps the last known list in `.vibenote/sync.json`
2. It compares the folder with that list and finds its own changes
3. It fetches the changes since its last revision
4. It uploads its own changes, each with the revision they are based on. The server refuses a change based on an old revision, then the client merges and tries again
5. A WebSocket tells connected devices that there is something new

`.vibenote` is never synced, except for the trash if the user wants it.

## Merging

| File | When both sides changed it |
| --- | --- |
| `*.ink.json` | By stroke id, compared with the last common version. New strokes of both sides stay, removed ones go |
| `layout.json` | By item id, field by field. The later change wins for the same field |
| `section.json`, `notebook.json` | New entries of both sides stay, the order of the later change wins |
| `*.md` | Three way merge by line. If the same line changed, a second file `… (Konflikt).md` is kept |
| Everything else | Both files stay |

Renames are found by page id and content hash, so a renamed page does not arrive as a new one.

## Security

Every device gets its own key that can be withdrawn. Transport is TLS. End to end encryption is planned as an option: names and contents are encrypted on the device, so merging also happens only on the device. This is why the server never merges.

## What is prepared

- Every page, item and stroke has a lasting, unique id
- Ink is stored one stroke per line and already merged by id when another program changes the file
- Texts already keep both versions on conflict
- Changes from outside appear in open pages at once

## Steps

1. `crates/sync` with list, comparison and merging, tested without network
2. `crates/server`
3. Connection, state and history in the app
4. End to end encryption
