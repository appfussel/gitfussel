# Changelog

## 1.2.1

- own window frame instead of the one from the system, with round corners
- pushing tags has its own dialog like the normal push: several remotes at once, and per remote you see which
  tags are new there or point at another commit
- one color per kind of thing everywhere: green is to push, blue is to pull, and branches, remotes, tags, stashes,
  worktrees, submodules and LFS have their own color in icons and chips
- branch details show one card per remote with what there is to push and to pull, in plain words
- the branch list of a remote is built like the one in Branches: folders, favorites and a search
- the tags view remembers which tags are on the remotes, so a pushed tag shows up right away and nothing jumps
  around while the remotes are checked
- only one menu or popup is open at a time
- what is running right now shows up in the toasts
- pull dialog: the button says "Pull from `<remote>`" and the buttons don't overflow anymore
- better readable `stale` chip, reflog entries colored by what they did

## 1.2.0

- own dropdowns and form fields instead of the native ones
- reworked push and pull dialog
- the same empty state everywhere where there is nothing to show
- long repository paths are cut at the start, so the end of the path stays visible
- better overview and actions to resolve conflicts

## 1.1.0

- macOS build (universal dmg for Apple Silicon and Intel, not signed by Apple)

## 1.0.1

- new logo

## 1.0.0

First version. Linux and Windows.

- changes: stage single lines or hunks, commit, amend, fixup and squash commits
- log: graph, filters, search by message or changed content, bisect
- branches: smart checkout, merge, rebase, interactive rebase, cherry-pick
- remotes: fetch in the background, pull, push with preview
- conflicts: three-way merge view
- reflog, stashes, tags, worktrees, submodules, Git LFS, patches, file history
- command palette with every action by name
