# gitfussel

A small desktop Git client built with Tauri and Svelte.

The Git backend (`crates/ide-core`, `crates/ide-vcs`) is vendored from
[OpenIDEA](https://github.com/l0ng-ai/openidea), see [UPSTREAM.md](UPSTREAM.md).

## Features

- Changes: stage, unstage, rollback, hunk staging, commit, amend, commit and push
- Diff: side by side or unified
- Log: graph, filters by text, branch, user and path, commit details
- Branches: checkout (smart checkout), create, rename, delete with restore, merge, rebase
- Remotes: fetch, pull (merge or rebase), push with preview and force-with-lease,
  credential prompts, background fetch
- Stash, patches, tags, worktrees, remotes
- Merge, rebase, cherry-pick and revert with continue, skip and abort; conflict
  resolution with a three-way merge view; interactive rebase
- File history with annotations
- Console with git output

## Development

```sh
pnpm install
pnpm tauri dev
```

```sh
cargo check --workspace
LC_ALL=C cargo test -p ide-vcs
```

## License

gitfussel is licensed under the GNU Affero General Public License v3.0 or later, see [LICENSE](LICENSE).
The vendored crates in `crates/` keep their original Apache License 2.0, see
[LICENSE-APACHE](LICENSE-APACHE) and [NOTICE](NOTICE).

The colors in `src/catppuccin.css` come from [Catppuccin](https://github.com/catppuccin/palette) and the
file icons in `src/assets/file-icons` from [catppuccin/vscode-icons](https://github.com/catppuccin/vscode-icons)
(commit `b6915da`), both under the MIT License, see [src/assets/file-icons/LICENSE](src/assets/file-icons/LICENSE).
To update the icons, run `node scripts/catppuccin-icons.mjs <path to a vscode-icons checkout>`.
