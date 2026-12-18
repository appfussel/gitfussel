<script lang="ts" module>
  const IDENTITY_KEYS = ["user.name", "user.email", "user.signingkey", "commit.gpgsign", "gpg.format"] as const;
  const SIGN = ["Like global", "Yes", "No"] as const;
  const FORMATS = ["Like global", "openpgp", "ssh", "x509"] as const;

  type Identity = { name: string; email: string; key: string; sign: (typeof SIGN)[number]; format: (typeof FORMATS)[number] };

  function identityOf(values: (string | null)[]): Identity {
    const [name, email, key, sign, format] = values;
    return {
      name: name ?? "",
      email: email ?? "",
      key: key ?? "",
      sign: sign === null ? "Like global" : sign === "true" ? "Yes" : "No",
      format: (FORMATS as readonly string[]).includes(format ?? "") ? (format as Identity["format"]) : "Like global",
    };
  }

  function formatSize(kib: number): string {
    if (kib < 1024) return `${kib} KB`;
    if (kib < 1024 * 1024) return `${(kib / 1024).toFixed(1)} MB`;
    return `${(kib / 1024 / 1024).toFixed(2)} GB`;
  }
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import Dropdown from "uifussel/components/Dropdown.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RepoStyleEditor from "../components/RepoStyleEditor.svelte";
  import SettingsCard from "uifussel/components/SettingsCard.svelte";
  import { api, errorMessage, type ObjectStats } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { BranchIcon, CloseIcon, MaintenanceIcon, TabsIcon, ThemeIcon, TrustIcon, UserIcon } from "../lib/icons";
  import { useRepo } from "../lib/repo.svelte";
  import { keysOf, shortcuts } from "../lib/shortcuts.svelte";
  import { tabs } from "../lib/tabs.svelte";
  import { shortcutOf, VIEW_ICONS, VIEWS, type View } from "../lib/views";

  /** Settings that apply to the open repository only. */
  let { hidden }: { hidden: { value: View[] } } = $props();

  const repo = useRepo();
  const { id } = repo;
  const { root, name } = repo.repo;
  const shown = $derived(VIEWS.filter((v) => !hidden.value.includes(v)));

  const toggle = (v: View, on: boolean) => {
    hidden.value = on ? hidden.value.filter((h) => h !== v) : [...hidden.value, v];
  };

  // Git identity: the repository's own values, with the global ones as placeholders.
  let saved = $state<Identity | null>(null);
  let identity = $state<Identity | null>(null);
  let global = $state<Identity | null>(null);
  let identityError = $state<string | null>(null);
  const identityDirty = $derived(JSON.stringify(identity) !== JSON.stringify(saved));

  const loadIdentity = async () => {
    try {
      const [local, user] = await Promise.all([api.configValuesIn(id, [...IDENTITY_KEYS], "local"), api.configValuesIn(id, [...IDENTITY_KEYS], "global")]);
      saved = identityOf(local);
      identity = { ...saved };
      global = identityOf(user);
      identityError = null;
    } catch (e) {
      identityError = errorMessage(e);
    }
  };

  const saveIdentity = async () => {
    if (!identity) return;
    const next = identity;
    const values = [next.name, next.email, next.key, next.sign === "Like global" ? "" : next.sign === "Yes" ? "true" : "false", next.format === "Like global" ? "" : next.format];
    const done = await app.run("Save Git identity", async () => {
      for (const [i, key] of IDENTITY_KEYS.entries()) await api.setLocalConfig(id, key, values[i]);
      return true;
    });
    await loadIdentity();
    if (done) app.notify("success", "Git identity saved for this repository");
  };

  const globalSign = $derived(global?.sign === "Yes" ? "signed" : "not signed");

  // Protected branches: the global ones, each of which can be lifted here, and the repository's own.
  const protection = $derived(app.settings.projectProtection?.[root] ?? {});
  const added = $derived(protection.added ?? []);
  const lifted = $derived(protection.lifted ?? []);
  const everywhere = $derived(app.settings.protectedBranches ?? []);
  let newBranch = $state("");

  const setProtection = (next: { added: string[]; lifted: string[] }) =>
    app.updateSettings((s) => {
      const { [root]: _, ...rest } = s.projectProtection ?? {};
      const empty = !next.added.length && !next.lifted.length;
      return { ...s, projectProtection: empty ? rest : { ...rest, [root]: next } };
    });

  const setLifted = (branch: string, lift: boolean) =>
    setProtection({ added, lifted: lift ? [...lifted, branch] : lifted.filter((b) => b !== branch) });

  const addBranches = () => {
    const names = newBranch
      .split(",")
      .map((s) => s.trim())
      .filter((s) => s && !added.includes(s));
    newBranch = "";
    if (!names.length) return;
    // A global branch is protected again instead of added twice.
    const global = names.filter((n) => everywhere.includes(n));
    setProtection({ added: [...added, ...names.filter((n) => !everywhere.includes(n))], lifted: lifted.filter((b) => !global.includes(b)) });
  };

  const onBranchKey = (e: KeyboardEvent) => {
    if (e.key === "Enter" || e.key === ",") {
      e.preventDefault();
      addBranches();
    }
  };

  // Appearance applies right away, like the tabs.
  const style = $derived({ image: "", background: "", color: "", ...app.styleOf(root) });

  // Maintenance.
  let stats = $state<ObjectStats | null>(null);
  let scheduled = $state<boolean | null>(null);
  let working = $state<string | null>(null);

  const loadMaintenance = async () => {
    [stats, scheduled] = await Promise.all([api.objectStats(id).catch(() => null), api.backgroundMaintenance(id).catch(() => null)]);
  };

  const housekeep = async (label: string, action: () => Promise<unknown>) => {
    working = label;
    await app.run(label, action);
    working = null;
    await loadMaintenance();
  };

  /** Git itself packs automatically from about 6700 single files; earlier is already noticeable. */
  const untidy = $derived(!!stats && (stats.looseObjects >= 1000 || stats.packs >= 20));

  const prune = async () => {
    const go = await dialogs.confirm(
      "Delete leftovers?",
      "Commits and files that no branch, tag, stash or reflog entry needs any more are deleted right away. You cannot get them back afterwards.",
      "Delete",
      true,
    );
    if (go) await housekeep("Delete leftovers", () => api.prune(id));
  };

  const setScheduled = (on: boolean) => housekeep(on ? "Keep tidy automatically" : "Stop tidying up automatically", () => api.setBackgroundMaintenance(id, on));

  // Trust.
  const revoke = async () => {
    const go = await dialogs.confirm(
      "Revoke trust?",
      `Git stops running in ${name} until you trust it again. The repository asks again right away and every time it is opened.`,
      "Revoke",
      true,
    );
    if (!go) return;
    const done = await app.run("Revoke trust", async () => {
      await api.untrustRepo(id);
      return true;
    });
    if (!done) return;
    await app.saveSettings(await api.getSettings());
    tabs.untrust(root);
  };

  onMount(() => {
    loadIdentity();
    loadMaintenance();
  });
</script>

<div class="pane settings-host">
  <div class="page settings">
    <div class="settings-column">
      <div class="project-settings-header">
        <span class="project-settings-name">{name}</span>
        <span class="ellipsis settings-repo-path" title={root}>{root}</span>
      </div>

      <SettingsCard id="project-views" title="Tabs" icon={TabsIcon}>
        <div class="settings-item stacked">
          <span class="settings-hint">Turned off tabs are gone from this repository's window, together with their shortcuts. At least one stays on.</span>
          <ul class="project-views">
            {#each VIEWS as v (v)}
              {@const on = shown.includes(v)}
              {@const combo = shortcuts.get(shortcutOf(v))}
              <li>
                <label class:off={!on}>
                  <input type="checkbox" checked={on} disabled={on && shown.length === 1} onchange={(e) => toggle(v, e.currentTarget.checked)} />
                  <Icon of={VIEW_ICONS[v]} size={14} />
                  <span class="project-view-name">{v}</span>
                  {#if combo}
                    <span class="project-view-keys">
                      {#each keysOf(combo) as k, i (i)}<kbd>{k}</kbd>{/each}
                    </span>
                  {/if}
                </label>
              </li>
            {/each}
          </ul>
        </div>
      </SettingsCard>

      <SettingsCard id="project-identity" title="Git identity" icon={UserIcon}>
        {#snippet actions()}
          {#if identityDirty}
            <button class="small" onclick={() => (identity = saved && { ...saved })}>Discard</button>
            <button class="small primary" onclick={saveIdentity}>Save</button>
          {/if}
        {/snippet}
        {#if identityError}
          <p class="settings-empty">Cannot read the config: {identityError}</p>
        {:else if identity && global}
          <div class="settings-item stacked">
            <span class="settings-hint">Written to this repository's <code>.git/config</code>. Empty fields use your global Git config.</span>
          </div>
          <div class="settings-item">
            <label class="settings-label" for="project-name"><span>Name</span></label>
            <input id="project-name" placeholder={global.name || "Not set"} bind:value={identity.name} />
          </div>
          <div class="settings-item">
            <label class="settings-label" for="project-email"><span>Email</span></label>
            <input id="project-email" placeholder={global.email || "Not set"} bind:value={identity.email} />
          </div>
          <div class="settings-item">
            <label class="settings-label" for="project-key">
              <span>Signing key</span>
              <span class="settings-hint">A GPG key ID, or the path to an SSH key.</span>
            </label>
            <input id="project-key" placeholder={global.key || "Not set"} bind:value={identity.key} />
          </div>
          <div class="settings-item">
            <div class="settings-label">
              <span>Sign commits</span>
              <span class="settings-hint">Globally, commits are {globalSign}.</span>
            </div>
            <div class="settings-control">
              <Dropdown value={identity.sign} options={SIGN} onChange={(v) => identity && (identity.sign = v)} label="Sign commits" />
            </div>
          </div>
          <div class="settings-item">
            <div class="settings-label">
              <span>Signature format</span>
              <span class="settings-hint">Globally {global.format === "Like global" ? "openpgp (Git's default)" : global.format}.</span>
            </div>
            <div class="settings-control">
              <Dropdown value={identity.format} options={FORMATS} onChange={(v) => identity && (identity.format = v)} label="Signature format" />
            </div>
          </div>
        {/if}
      </SettingsCard>

      <SettingsCard id="project-protected" title="Protected branches" icon={BranchIcon}>
        <div class="settings-item stacked">
          <span class="settings-hint">
            No force push and no history rewriting on these branches. Global ones come from the Settings; untick one to lift its protection in this repository
            only.
          </span>
          <ul class="project-protected">
            {#each everywhere as b (b)}
              {@const on = !lifted.includes(b)}
              <li class:off={!on}>
                <label>
                  <input type="checkbox" checked={on} onchange={(e) => setLifted(b, !e.currentTarget.checked)} />
                  <span class="project-protected-name">{b}</span>
                  <span class="project-protected-source">{on ? "Global" : "Global, lifted here"}</span>
                </label>
              </li>
            {/each}
            {#each added as b (b)}
              <li>
                <label>
                  <input type="checkbox" checked disabled />
                  <span class="project-protected-name">{b}</span>
                  <span class="project-protected-source own">This project</span>
                </label>
                <button class="icon" title="Remove {b}" onclick={() => setProtection({ added: added.filter((x) => x !== b), lifted })}>
                  <Icon of={CloseIcon} />
                </button>
              </li>
            {/each}
          </ul>
          <div class="settings-inline">
            <input placeholder="Protect another branch here, e.g. develop" bind:value={newBranch} onkeydown={onBranchKey} />
            <button disabled={!newBranch.trim()} onclick={addBranches}>Add</button>
          </div>
        </div>
      </SettingsCard>

      <SettingsCard id="project-appearance" title="Appearance" icon={ThemeIcon}>
        <div class="settings-item stacked">
          <RepoStyleEditor {root} {name} {style} onChange={(s) => app.setStyle(root, s)} />
        </div>
      </SettingsCard>

      <SettingsCard id="project-maintenance" title="Maintenance" icon={MaintenanceIcon}>
        <div class="settings-item stacked">
          <div class="maintenance-summary">
            <span class="maintenance-size">{stats ? formatSize(stats.packKib + stats.looseKib + stats.garbageKib) : "–"}</span>
            <span class="maintenance-detail">
              {#if stats}
                <span>Size of the history in <code>.git</code></span>
                <span class="settings-hint">
                  {stats.looseObjects.toLocaleString()} single {stats.looseObjects === 1 ? "file" : "files"}, {stats.packedObjects.toLocaleString()} packed together
                </span>
              {:else}
                <span class="settings-hint">Cannot read the size</span>
              {/if}
            </span>
            {#if untidy}<span class="maintenance-badge">Worth tidying up</span>{/if}
          </div>
        </div>
        <div class="settings-item">
          <div class="settings-label">
            <span>Tidy up</span>
            <span class="settings-hint">Packs the single files together, so the repository gets smaller and faster. Safe, nothing you can still reach gets lost.</span>
          </div>
          <div class="settings-control end">
            <button title="Runs git gc" disabled={!!working} onclick={() => housekeep("Tidy up", () => api.gc(id))}>
              {working === "Tidy up" ? "Tidying up…" : "Tidy up"}
            </button>
          </div>
        </div>
        <div class="settings-item">
          <div class="settings-label">
            <span>Delete leftovers</span>
            <span class="settings-hint">
              Throws away what no branch, tag or reflog needs any more, e.g. after deleting a branch, now instead of after two weeks. It cannot be restored.
            </span>
          </div>
          <div class="settings-control end">
            <button class="danger" title="Runs git prune" disabled={!!working} onclick={prune}>{working === "Delete leftovers" ? "Deleting…" : "Delete…"}</button>
          </div>
        </div>
        <div class="settings-item">
          <label class="settings-label" for="project-scheduled">
            <span>Keep tidy automatically</span>
            <span class="settings-hint">Your system tidies this repository up in the background and fetches from its remotes ahead of time, so pulls are quicker.</span>
          </label>
          <div class="settings-control end">
            <input
              id="project-scheduled"
              type="checkbox"
              title="Runs git maintenance start"
              checked={!!scheduled}
              disabled={scheduled === null || !!working}
              onchange={(e) => setScheduled(e.currentTarget.checked)}
            />
          </div>
        </div>
      </SettingsCard>

      <SettingsCard id="project-trust" title="Trust" icon={TrustIcon}>
        <div class="settings-item">
          <div class="settings-label">
            <span>Trusted</span>
            <span class="settings-hint">Git runs in this repository, with its hooks and config, without asking.</span>
          </div>
          <div class="settings-control">
            <button class="danger" onclick={revoke}>Revoke trust…</button>
          </div>
        </div>
      </SettingsCard>
    </div>
  </div>
</div>
