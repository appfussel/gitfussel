# Changelog

## 1.4.0

- new look, shared with pkgfussel: theme, window frame and components now come from
  [uifussel](https://github.com/appfussel/uifussel), so both apps look and behave the same
- the window controls have a title bar of their own above the tabs, so the window can always be dragged
- tabs look like a browser's: separate rounded buttons, dragged to change their order, and with "Show Icon Only" a
  tab shrinks to its icon; one menu on right click has everything for a tab
- the views are an icon bar at the left edge, with the number of changes as a badge and, switchable in the settings,
  their names below the icons
- the Console opens from the status bar at the bottom, and so do the Project Settings
- the project's color fades from the top left corner over the toolbar and the left icon bar
- Info page next to Settings: version, license, credits and every shipped package with its license
- light theme: darker icons in the icon bar and lighter buttons

## 1.3.2

- after a git action the app doesn't get slow anymore: the shown repository reloaded over and over, which held up
  the next actions and the window
- errors in the log file show their message, not only where they happened

## 1.3.1

- Changes view with thousands of files: the window doesn't freeze anymore, the list fills in bit by bit with a
  progress bar, and it shows that the changes are still being read instead of "No local changes"
- staging, unstaging and rolling back many files shows how far it is and can be cancelled
- a tab shown again reloads and fetches right away when it is due, instead of a few seconds later, and only then
- the Refresh buttons turn while they reload, so a click that changes nothing still shows that it worked
- no more macOS builds and releases: the macOS runners on GitHub kept failing after waiting in the queue forever
- builds run once per push, pull requests reuse that result and main doesn't build again after a merge

## 1.3.0

- updates: on Linux and macOS gitfussel installs a new release by itself at start and offers to restart, on Windows
  it shows a link to the download. Can be turned off, and checked by hand in the settings
- force push for tags, to replace a tag on the remote that points at another commit
- your own version of a changed or new file can be edited right in the Changes view, it is saved while you type
- three-way merge: the result in the middle can be edited, typed changes count as resolved, and the arrows add a side
  instead of replacing what you typed
- three-way merge: all three columns grow with the window and can be resized
- horizontal scrolling is in sync in the diff and in the three-way merge
- minimize, maximize and close stay clickable while a dialog is open
- log files: errors and crashes go to one file per day, kept for a week. Settings → Logs opens the folder
- `--trace` or `GITFUSSEL_TRACE=1` writes what the UI and the backend do to the log, to find hangs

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
