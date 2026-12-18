<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import { onMount } from "svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RepoAvatar from "../components/RepoAvatar.svelte";
  import SettingsCard from "uifussel/components/SettingsCard.svelte";
  import ShortcutEditor from "../components/ShortcutEditor.svelte";
  import { api, baseName, errorMessage, type Settings } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { BranchIcon, CheckIcon, CloseIcon, DownloadIcon, ConsoleIcon, GearIcon, KeyboardIcon, ThemeIcon, TrustIcon, WarnIcon } from "../lib/icons";
  import { shortcuts } from "../lib/shortcuts.svelte";
  import { revealInFileManager } from "../lib/open";
  import { shell } from "uifussel/lib/shell.svelte";
  import { FLAVORS, setTheme, storedTheme, type Theme } from "uifussel/lib/theme";
  import { canInstall, checkForUpdates } from "../lib/updates";

  const { saveSettings, notify } = app;
  let draft = $state<Settings>(app.settings);
  /** Result of the last git check: its version, or why it failed. */
  let git = $state<{ ok: boolean; text: string } | null>(null);
  let theme = $state<Theme>(storedTheme());
  let newBranch = $state("");
  let version = $state("");
  let checking = $state(false);

  const checkNow = async () => {
    checking = true;
    await checkForUpdates(true);
    checking = false;
  };

  $effect(() => {
    draft = app.settings;
  });

  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(app.settings));
  const protectedBranches = $derived(draft.protectedBranches ?? []);
  const trusted = $derived(draft.trustedRepos ?? []);

  const pickTheme = (next: Theme) => {
    theme = next;
    setTheme(next);
  };

  const checkGit = () =>
    api.gitVersion().then(
      (v) => (git = { ok: true, text: `git ${v}` }),
      (e) => (git = { ok: false, text: errorMessage(e) }),
    );

  const test = async () => {
    git = null;
    try {
      await saveSettings(draft);
    } catch (e) {
      git = { ok: false, text: errorMessage(e) };
      return;
    }
    checkGit();
  };

  onMount(() => {
    checkGit();
    getVersion().then((v) => (version = v));
  });

  const save = async () => {
    await saveSettings(draft);
    notify("success", "Settings saved");
  };

  const addBranches = () => {
    const names = newBranch
      .split(",")
      .map((s) => s.trim())
      .filter((s) => s && !protectedBranches.includes(s));
    if (names.length) draft = { ...draft, protectedBranches: [...protectedBranches, ...names] };
    newBranch = "";
  };

  const onBranchKey = (e: KeyboardEvent) => {
    if (e.key === "Enter" || e.key === ",") {
      e.preventDefault();
      addBranches();
    } else if (e.key === "Backspace" && !newBranch && protectedBranches.length) {
      draft = { ...draft, protectedBranches: protectedBranches.slice(0, -1) };
    }
  };

  const swatches = ["red", "peach", "yellow", "green", "blue", "mauve"];
</script>

{#snippet preview(flavor: string)}
  <span class="theme-preview" data-theme={flavor}>
    {#each swatches as c (c)}
      <i style:background="var(--ctp-{c})"></i>
    {/each}
  </span>
{/snippet}

{#snippet themeCard(id: Theme, name: string, active: boolean, onPick: (theme: Theme) => void)}
  <button class="theme-card{active ? ' active' : ''}" onclick={() => onPick(id)} aria-pressed={active}>
    {#if id === "system"}
      <span class="theme-split">
        {@render preview("latte")}
        {@render preview("mocha")}
      </span>
    {:else}
      {@render preview(id)}
    {/if}
    <span>{name}</span>
  </button>
{/snippet}

<div class="pane settings-host">
  <div class="page settings">
    <div class="settings-column">
      <SettingsCard id="appearance" title="Appearance" icon={ThemeIcon}>
        <div class="settings-item stacked">
          <div class="settings-label">
            <span>Theme</span>
            <span class="settings-hint">System uses Latte or Mocha, following the desktop's light or dark mode. Applies right away.</span>
          </div>
          <div class="theme-cards">
            {#each [...FLAVORS, { id: "system" as const, name: "System" }] as f (f.id)}
              {@render themeCard(f.id, f.name, theme === f.id, pickTheme)}
            {/each}
          </div>
        </div>
        <div class="settings-item">
          <label class="settings-label" for="settings-bar-labels">
            <span>Names under the bar icons</span>
            <span class="settings-hint">Shows the name of each view below its icon in the bars at the sides; without them the bars are narrower.</span>
          </label>
          <div class="settings-control end">
            <input id="settings-bar-labels" type="checkbox" bind:checked={shell.barLabels} />
          </div>
        </div>
      </SettingsCard>

      <SettingsCard id="git" title="Git" icon={GearIcon}>
        <div class="settings-item">
          <label class="settings-label" for="settings-git">
            <span>Path to git</span>
            <span class="settings-hint">Leave empty to use git from PATH.</span>
          </label>
          <div class="settings-control">
            <div class="settings-inline">
              <input id="settings-git" placeholder="git from PATH" value={draft.gitPath ?? ""} oninput={(e) => (draft = { ...draft, gitPath: e.currentTarget.value })} />
              <button onclick={test}>Test</button>
            </div>
            {#if git}
              <span class="settings-status{git.ok ? ' ok' : ' failed'}">
                <Icon of={git.ok ? CheckIcon : WarnIcon} size={13} />
                {git.text}
              </span>
            {/if}
          </div>
        </div>
        <div class="settings-item">
          <label class="settings-label" for="settings-fetch">
            <span>Background fetch</span>
            <span class="settings-hint">Fetches all remotes of the shown repository and tells you about new commits on your branch. 0 turns it off.</span>
          </label>
          <div class="settings-control">
            <div class="settings-inline settings-number">
              <input
                id="settings-fetch"
                type="number"
                min={0}
                value={draft.fetchIntervalMinutes ?? 0}
                oninput={(e) => (draft = { ...draft, fetchIntervalMinutes: Math.max(0, Number(e.currentTarget.value) || 0) })}
              />
              <span class="muted">{(draft.fetchIntervalMinutes ?? 0) > 0 ? "minutes" : "off"}</span>
            </div>
          </div>
        </div>
        <div class="settings-item">
          <label class="settings-label" for="settings-editor">
            <span>Editor</span>
            <span class="settings-hint">Command for "Open in Editor", e.g. <code>code</code> or <code>idea</code>. Leave empty to use the system's default app.</span>
          </label>
          <div class="settings-control">
            <input id="settings-editor" placeholder="System default" value={draft.editor ?? ""} oninput={(e) => (draft = { ...draft, editor: e.currentTarget.value })} />
          </div>
        </div>
      </SettingsCard>

      <SettingsCard id="shortcuts" title="Keyboard shortcuts" icon={KeyboardIcon} collapsed>
        {#snippet actions()}
          <button class="small" onclick={() => shortcuts.resetAll()}>Reset all</button>
        {/snippet}
        <div class="settings-item stacked">
          <span class="settings-hint">Click a shortcut and press the new keys. Changes apply right away.</span>
          <ShortcutEditor />
        </div>
      </SettingsCard>

      <SettingsCard id="updates" title="Updates" icon={DownloadIcon}>
        <div class="settings-item">
          <label class="settings-label" for="settings-updates">
            <span>{canInstall ? "Update automatically" : "Check for updates at start"}</span>
            <span class="settings-hint">
              {canInstall
                ? "Installs a new release at start and offers to restart; otherwise it is used the next time gitfussel starts."
                : "Asks GitHub for the newest release and shows a link to download it."}
            </span>
          </label>
          <div class="settings-control end">
            <input
              id="settings-updates"
              type="checkbox"
              checked={draft.checkForUpdates !== false}
              onchange={(e) => (draft = { ...draft, checkForUpdates: e.currentTarget.checked })}
            />
          </div>
        </div>
        <div class="settings-item">
          <div class="settings-label">
            <span>Version</span>
            <span class="settings-hint">gitfussel {version}</span>
          </div>
          <div class="settings-control end">
            <button disabled={checking} onclick={checkNow}>{checking ? "Checking…" : "Check now"}</button>
          </div>
        </div>
      </SettingsCard>

      <SettingsCard id="protected" title="Protected branches" icon={BranchIcon}>
        <div class="settings-item stacked">
          <span class="settings-hint">No force push and no history rewriting on these branches. A repository can lift or add branches in its Project Settings.</span>
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="chip-input" onclick={(e) => (e.currentTarget.querySelector("input") as HTMLInputElement).focus()}>
            {#each protectedBranches as b (b)}
              <span class="chip">
                {b}
                <button
                  class="chip-remove"
                  title="Remove {b}"
                  onclick={() => (draft = { ...draft, protectedBranches: protectedBranches.filter((x) => x !== b) })}
                >
                  <Icon of={CloseIcon} />
                </button>
              </span>
            {/each}
            <input placeholder={protectedBranches.length ? "" : "main, release/*"} bind:value={newBranch} onkeydown={onBranchKey} onblur={addBranches} />
          </div>
        </div>
      </SettingsCard>

      <SettingsCard id="logs" title="Logs" icon={ConsoleIcon}>
        <div class="settings-item">
          <div class="settings-label">
            <span>Log files</span>
            <span class="settings-hint">Errors and crashes are written to one file per day, kept for a week. Attach the latest one to a bug report.</span>
          </div>
          <div class="settings-control end">
            <button onclick={() => api.logFolder().then(revealInFileManager, (e) => notify("error", errorMessage(e)))}>Show Log Folder</button>
          </div>
        </div>
      </SettingsCard>

      <SettingsCard id="trusted" title="Trusted repositories" icon={TrustIcon}>
        <div class="settings-item stacked">
          <span class="settings-hint">Git runs in these without asking. A forgotten one asks again the next time it is opened.</span>
          {#if trusted.length === 0}
            <p class="settings-empty">No trusted repositories yet</p>
          {:else}
            <ul class="settings-repos">
              {#each trusted as r (r)}
                <li>
                  <RepoAvatar name={baseName(r)} path={r} size={22} />
                  <span class="settings-repo-text">
                    <span class="settings-repo-name">{baseName(r)}</span>
                    <span class="ellipsis settings-repo-path" title={r}>{r}</span>
                  </span>
                  <button class="small" onclick={() => (draft = { ...draft, trustedRepos: trusted.filter((x) => x !== r) })}>Forget</button>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      </SettingsCard>
    </div>
  </div>
  {#if dirty}
    <div class="settings-savebar">
      <span>Unsaved changes</span>
      <span class="spacer"></span>
      <button onclick={() => (draft = app.settings)}>Discard</button>
      <button class="primary" onclick={save}>Save</button>
    </div>
  {/if}
</div>
