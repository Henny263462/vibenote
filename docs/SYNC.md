# Sync

VibeNote can keep a notebook the same on all your devices and share it with other people. It uses [VibeSync](https://github.com/Henny263462/vibesync), a small server anyone can run. Without an account nothing changes: your notebooks stay on your computer.

## Start

1. Open Settings, Sync, and create an account. The server is [sync.henny.dev](https://sync.henny.dev) unless you enter another one
2. Keep the rescue key. If you forget the password, only this key brings your notes back
3. Switch on the notebooks you want to sync

On the next device sign in at the same place. Your notebooks are listed there, and you choose where to save them. All Vibe apps on one computer share the account.

The cloud at the bottom left shows how things are. Click it for details.

## Together

"Share this notebook" in the command palette or on the Sync page invites people by e-mail or with a link. They can edit or only read. You can change that later or remove somebody. Their copy stays on their computer but no longer changes.

If several people have the same page open, you see their cursors with names, and strokes while they are being drawn. Undo takes back only what you did yourself.

## What is synced

| | |
| --- | --- |
| Synced | Every file of the notebook, also in other formats |
| Only on this device | `.vibenote` with trash, page history and search index, open tabs, settings |
| Only between your own devices | What you know of your flashcards. Other people of the notebook have their own |

## When two people change the same thing

| What | Result |
| --- | --- |
| Text | Merged letter by letter |
| Boxes | Each side of a box by itself: if one person moves it and another writes in it, both stay. If both move it at once, one place wins |
| Drawings | Merged stroke by stroke |
| Sections, order, colours | Merged entry by entry |
| Pictures, PDF and other files | Both files stay, the second one is named `… (conflict)` |
| One deletes a page, another writes in it | The page stays |

You can keep working without a connection. The changes are merged when it is back. Other programs can change the files too, even while a page is open.

VibeNote deletes nothing because the server is gone, because you left a notebook or because the folder is suddenly empty. Pages others delete go to your trash.

## Privacy

Contents, titles and file names are encrypted on your computer. The server sees accounts, who shares something with whom, sizes and times, but not what you write. See [how VibeSync protects your data](https://github.com/Henny263462/vibesync/blob/main/docs/SECURITY.md).

## Your own server

[Hosting VibeSync](https://github.com/Henny263462/vibesync/blob/main/docs/HOSTING.md) takes one container. Then enter its address in the field "Server".

## For developers

- `crates/app/src/cloud` holds the account, one mirror for each synced notebook and the flashcards
- `crates/app/src/board/live` connects an open page with its document. While it does, only the mirror writes the page to disk
- `crates/core/src/page/blend.rs` merges two states of a page, `live.rs` turns a changed page into small edits of its text
- A notebook is a space of the kind `vibenote/notebook`. Flashcards are in the private space `vibenote/own`
