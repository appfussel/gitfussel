![gitfussel](docs/banner.png)
![screenshot](docs/screenshot.png)

## Download

Get the latest build from [Releases](../../releases):

- **Linux:** `gitfussel-<version>-linux-x86_64.AppImage`, make it executable and run it
- **Windows:** `gitfussel-<version>-windows-x64-portable.zip`, unpack and start `gitfussel.exe`

Git has to be installed. Windows also needs the WebView2 runtime, which comes with Windows 10 and 11.

There are no macOS builds anymore. I removed them again because the macOS runners on GitHub kept failing after waiting
in the queue forever.

## Features

- **Changes:** stage single lines or hunks, commit, amend, fixup and squash commits
- **Log:** graph, filters, search by message or changed content, bisect
- **Branches:** smart checkout, merge, rebase, interactive rebase, cherry-pick
- **Remotes:** fetch in the background, pull, push with preview
- **Conflicts:** three-way merge view
- **More:** reflog, stashes, tags, worktrees, submodules, Git LFS, patches, file history
- **Command palette:** every action by name, Ctrl+Shift+A or double Shift

## Development

The shared look and window frame come from [uifussel](https://github.com/appfussel/uifussel), installed from a tag
like any other package. To work on both at once, check it out next to this repository and run
`pnpm add uifussel@link:../uifussel`; point it back at a tag before committing here.

```sh
pnpm install
pnpm tauri dev
```

Tests: `LC_ALL=C cargo test -p ide-vcs`

After changing dependencies, run `pnpm licenses` to update `src/licenses.json`, the package list on the Info page.

New release: add the version to [CHANGELOG.md](CHANGELOG.md), then push a tag like `v1.3.0`. The GitHub action builds
it and creates the release with the text from the changelog.

## Support

If you want to support my work, you can do that on [Steady](https://steady.page/de/appfussel)
or [Patreon](https://www.patreon.com/cw/appfussel).

## License

[AGPL-3.0-or-later](LICENSE).

The Git backend in `crates/` is vendored from [OpenIDEA](https://github.com/l0ng-ai/openidea)
under the Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE), [NOTICE](NOTICE), [UPSTREAM.md](UPSTREAM.md)).
Colors and file icons are from [Catppuccin](https://github.com/catppuccin) under the MIT License
([src/assets/file-icons/LICENSE](src/assets/file-icons/LICENSE)).

## AI Disclosure

👤 Human only · 🤝 AI-assisted (reviewed and adjusted by a human) · 🤖 AI-generated

### Design & Planning
- 👤 Concept & feature planning
- 👤 Interface and Usability
- 👤 Architecture decisions

### Development
- 🤝 Writing application code
- 🤝 Refactoring
- 🤝 Debugging
- 👤 Bug fixing
- 👤 Code review

### Testing
- 🤝 Writing automated tests
- 👤 Manual testing

### Build & Deployment
- 🤝 CI/CD pipeline
- 👤 Release management & publishing

### Documentation & Assets
- 👤 README
- 🤝 JSdoc / rustdoc

> All AI-assisted work was done with the Enterprise Plan of Claude Code, which means none of the given input is allowed for AI training.
