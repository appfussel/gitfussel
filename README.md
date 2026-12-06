<p align="center">
  <img src="src-tauri/icons/icon.svg" width="112" alt="">
</p>

<h1 align="center">gitfussel</h1>

<p align="center">A small desktop Git client for Linux and Windows.</p>

## Download

Get the latest build from [Releases](../../releases):

- **Linux:** `gitfussel-<version>-linux-x86_64.AppImage`, make it executable and run it
- **Windows:** `gitfussel-<version>-windows-x64-portable.zip`, unpack and start `gitfussel.exe`

Git has to be installed. Windows also needs the WebView2 runtime, which comes with Windows 10 and 11.

## Features

- **Changes:** stage single lines or hunks, commit, amend, fixup and squash commits
- **Log:** graph, filters, search by message or changed content, bisect
- **Branches:** smart checkout, merge, rebase, interactive rebase, cherry-pick
- **Remotes:** fetch in the background, pull, push with preview
- **Conflicts:** three-way merge view
- **More:** reflog, stashes, tags, worktrees, submodules, Git LFS, patches, file history
- **Command palette:** every action by name, Ctrl+Shift+A or double Shift

## Development

```sh
pnpm install
pnpm tauri dev
```

Tests: `LC_ALL=C cargo test -p ide-vcs`

## License

[AGPL-3.0-or-later](LICENSE).

The Git backend in `crates/` is vendored from [OpenIDEA](https://github.com/l0ng-ai/openidea)
under the Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE), [NOTICE](NOTICE), [UPSTREAM.md](UPSTREAM.md)).
Colors and file icons are from [Catppuccin](https://github.com/catppuccin) under the MIT License
([src/assets/file-icons/LICENSE](src/assets/file-icons/LICENSE)).
