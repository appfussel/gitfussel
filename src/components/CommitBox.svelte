<script lang="ts" module>
  import { COMMIT_ACTIONS, DEFAULT_ACTION, composeMessage, isCommitAction, parseMessage, type CommitAction, type CommitParts } from "../lib/commitMessage";

  /** What the next commit is: a new one, or one that changes or goes into an earlier commit. */
  const MODES = ["New commit", "Amend", "Fixup", "Squash"] as const;
  type Mode = (typeof MODES)[number];

  type Draft = { action: CommitAction; subject: string; description: string };

  function readDraft(storageKey: string): Draft | null {
    try {
      const stored = JSON.parse(localStorage.getItem(storageKey) ?? "null");
      if (stored) return { action: isCommitAction(stored.action) ? stored.action : DEFAULT_ACTION, subject: stored.subject ?? "", description: stored.description ?? "" };
    } catch {
      // ignore a broken entry
    }
    return null;
  }

  /** The branch's draft, else the last message committed in the repository. */
  function loadDraft(key: string, repo: string): Draft {
    return readDraft(`commitDraft:${key}`) ?? readDraft(`commitLast:${repo}`) ?? { action: DEFAULT_ACTION, subject: "", description: "" };
  }

  function saveDraft(key: string, draft: Draft) {
    if (draft.action !== DEFAULT_ACTION || draft.subject || draft.description) localStorage.setItem(`commitDraft:${key}`, JSON.stringify(draft));
    else localStorage.removeItem(`commitDraft:${key}`);
  }
</script>

<script lang="ts">
  import { tick } from "svelte";
  import PushDialog from "../dialogs/PushDialog.svelte";
  import { usePush } from "../lib/push";
  import { api, logQuery, shortId, type Commit, type PartialCommitFile } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import { popupOpened } from "uifussel/lib/popup";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useFlows } from "../lib/flows";
  import { CheckIcon, ChevronDown, CommitIcon, GearIcon, HistoryIcon, PushIcon, StashIcon } from "../lib/icons";
  import { stored } from "uifussel/lib/stored.svelte";
  import { useRepo } from "../lib/repo.svelte";
  import Dropdown from "uifussel/components/Dropdown.svelte";
  import Icon from "uifussel/components/Icon.svelte";

  let {
    include,
    partial,
    exclude,
    onCommitted,
    onStash,
  }: {
    /** Absolute paths of the files checked for the commit, committed with their working-tree content. */
    include: string[];
    /** Files with only some of their changes picked. */
    partial: PartialCommitFile[];
    /** Absolute paths of staged files left out; they stay staged. */
    exclude: string[];
    onCommitted: (commit: string) => void;
    /** Stashes the checked files with the message the commit would get. */
    onStash: (message: string) => void;
  } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { show } = dialogs;
  // Drafts belong to a branch; the parent remounts this box when the branch changes.
  const draftKey = $derived(`${id}:${repo.info?.head ?? "HEAD"}`);
  const draft = loadDraft(`${id}:${repo.info?.head ?? "HEAD"}`, id);
  let action = $state<CommitAction>(draft.action);
  let subject = $state(draft.subject);
  let description = $state(draft.description);
  let ticket = $state(localStorage.getItem(`commitTicket:${id}`) ?? "");
  const message = $derived(composeMessage({ action, subject, description, ticket }));

  // The ticket usually stays the same for several commits.
  $effect(() => localStorage.setItem(`commitTicket:${id}`, ticket));
  // Keep an unfinished message across tab switches and restarts.
  const known = $derived(repo.info !== undefined && repo.info !== null);
  $effect(() => {
    if (known) saveDraft(draftKey, { action, subject, description });
  });

  const fill = (parts: CommitParts) => {
    // Messages without a known prefix keep the current change type.
    if (isCommitAction(parts.action)) action = parts.action;
    subject = parts.subject;
    description = parts.description;
    ticket = parts.ticket;
  };
  /** Sign-off and hooks stay as set per repository; the author is for the next commit only. */
  const options = stored(`commit.options:${id}`, { signOff: false, runHooks: true });
  let author = $state("");
  let gitUser = $state("");
  let optionsOpen = $state(false);
  let gear = $state<HTMLButtonElement>();
  let optionsPanel = $state<HTMLDivElement>();
  let optionsAt = $state({ left: 0, bottom: 0 });
  const customized = $derived(!!author.trim() || options.value.signOff || !options.value.runHooks);

  const toggleOptions = async () => {
    if (optionsOpen || !gear) {
      optionsOpen = false;
      return;
    }
    const rect = gear.getBoundingClientRect();
    optionsAt = { left: rect.left, bottom: window.innerHeight - rect.top + 4 };
    optionsOpen = true;
    if (!gitUser) {
      const [name, email] = await Promise.all([api.configValue(id, "user.name"), api.configValue(id, "user.email")]).catch(() => [null, null]);
      gitUser = name ? (email ? `${name} <${email}>` : name) : "";
    }
  };

  $effect(() => {
    if (!optionsOpen) return;
    const close = (e: MouseEvent) => gear?.contains(e.target as Node) || optionsPanel?.contains(e.target as Node) || (optionsOpen = false);
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && (optionsOpen = false);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", onKey);
    const release = popupOpened(() => (optionsOpen = false));
    return () => {
      release();
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", onKey);
    };
  });

  let mode = $state<Mode>("New commit");
  /** The commit to amend, fix up or squash into; null amends the last one. */
  let target = $state<Commit | null>(null);
  const amend = $derived(mode === "Amend");
  /** Fixup and squash commits go into their target when the fixup commits are applied (`git rebase --autosquash`). */
  const folds = $derived(mode === "Fixup" || mode === "Squash");
  let targetButton = $state<HTMLButtonElement>();
  /** Protected remote branches the amended commit must not be on. */
  let protectedRemotes: string[] = [];
  /** The message the last amend choice put into the box, replaced when another commit is picked. */
  let filledFrom = "";
  const { isProtected, applyFixups } = useFlows();
  const { pushToAll } = usePush();

  /** Like `git commit --fixup` and `--squash`: the target's subject, a squash also keeps the message from the box. */
  const commitMessage = $derived(
    !folds || !target ? message : mode === "Fixup" || !subject.trim() ? `${mode.toLowerCase()}! ${target.summary}` : `squash! ${target.summary}\n\n${message}`,
  );

  const fillFrom = async (rev: string) => {
    if (message !== filledFrom && (subject.trim() || description.trim())) return;
    const details = await api.logDetails(id, rev).catch(() => null);
    if (!details) return;
    fill(parseMessage(details.message));
    filledFrom = message;
  };

  /** Recent first-parent commits that can be amended: up to the nearest merge or commit on a protected remote branch. */
  const amendTargets = async (): Promise<Commit[]> => {
    const head = repo.info?.headCommit;
    if (!head || repo.info?.operation) return [];
    const [history, branches] = await Promise.all([
      api.log(id, logQuery({ branch: head, limit: 20, order: "topo", firstParent: true })),
      api.branches(id),
    ]);
    protectedRemotes = branches.filter((b) => b.remote && isProtected(b.name)).map((b) => b.name);
    const unpublished = await Promise.all(
      protectedRemotes.map((r) => api.log(id, logQuery({ range: `${r}..${head}`, limit: 21, firstParent: true })).then((l) => new Set(l.map((c) => c.id)))),
    );
    const cutoff = history.findIndex((c, i) => (i > 0 && c.parents.length > 1) || unpublished.some((u) => !u.has(c.id)));
    return history.slice(0, cutoff < 0 ? history.length : cutoff);
  };

  const pickTarget = async () => {
    await tick();
    const rect = (targetButton ?? document.body).getBoundingClientRect();
    const targets = await amendTargets().catch(() => []);
    const short = (s: string) => (s.length > 70 ? `${s.slice(0, 70)}…` : s);
    // Amend keeps null for the last commit; the others need the commit itself for its subject.
    const choose = (c: Commit, last: boolean) => {
      target = amend && last ? null : c;
      if (amend) fillFrom(target?.id ?? "HEAD");
    };
    const isTarget = (c: Commit, last: boolean) => (amend && last ? !target : target?.id === c.id);
    contextMenu.openAt(
      rect.left,
      rect.bottom + 2,
      targets.length
        ? targets.map((c, i) => ({
            label: i === 0 ? `last commit · ${short(c.summary)}` : short(c.summary || c.shortId),
            icon: isTarget(c, i === 0) ? CheckIcon : undefined,
            run: () => choose(c, i === 0),
          }))
        : [{ label: amend ? "No commit to amend" : "No commit to fix up", run: () => {}, disabled: true }],
      { maxHeight: 260 },
    );
  };

  const changeMode = (m: Mode) => {
    const before = mode;
    if (m === before) return;
    mode = m;
    // Fixup and squash share their target; amend starts at the last commit.
    if (!(folds && (before === "Fixup" || before === "Squash"))) target = null;
    if (m === "Amend" && repo.info?.headCommit) fillFrom("HEAD");
    else if (folds && !target) pickTarget();
  };

  // "Create fixup commit" in the log aims the box at its commit.
  $effect(() => {
    const c = repo.fixupFor;
    if (!c) return;
    repo.fixupFor = null;
    mode = "Fixup";
    target = c;
  });

  const showHistory = async (e: MouseEvent) => {
    const messages = await api.commitMessages();
    // Hovering a message shows it in the fields; closing without a pick puts the text back.
    const before = { action, subject, description, ticket };
    contextMenu.open(
      e,
      messages.length
        ? messages.map((m) => ({ label: m.split("\n")[0].slice(0, 80), preview: () => fill(parseMessage(m)), run: () => fill(parseMessage(m)) }))
        : [{ label: "No recent messages", run: () => {}, disabled: true }],
      { maxHeight: 260, onClose: (picked) => picked || fill(before) },
    );
  };

  const fileCount = $derived(include.length + partial.length);
  const canCommit = $derived(folds ? !!target && fileCount > 0 : subject.trim().length > 0 && (amend || fileCount > 0));
  const canStash = $derived(subject.trim().length > 0 && fileCount > 0 && !app.busy);
  /** Why Commit is off: shown in its tooltip. */
  const commitBlocked = $derived(
    folds && !target
      ? "Choose the commit it goes into first"
      : !folds && !subject.trim()
        ? "Write a commit message first"
        : !amend && fileCount === 0
          ? "Check the files to commit first"
          : null,
  );
  const stashBlocked = $derived(app.busy ? `Wait for: ${app.busy}` : !subject.trim() ? "Write a message first" : fileCount === 0 ? "Check the files to stash first" : null);

  type After = "nothing" | "push" | "pushAll";
  const commit = async (after: After) => {
    const into = folds ? target : null;
    const commitId = await run(amend ? "Amend commit" : into ? `${mode} commit` : "Commit", () =>
      api.commit(id, commitMessage, {
        amend,
        signOff: options.value.signOff,
        author: author.trim() || null,
        runHooks: options.value.runHooks,
        amendTarget:
          amend && target && repo.info?.headCommit
            ? { commit: target.id, head: { branch: repo.info.head, commit: repo.info.headCommit }, protectedBranches: protectedRemotes }
            : null,
        authorDate: null,
        partial,
        stage: include,
        exclude,
      }),
    );
    refresh();
    if (!commitId) return;
    if (into) {
      notify("success", `Committed ${shortId(commitId)} for ${into.shortId}`, { label: "Apply now", run: () => void applyFixups(into.parents[0] ?? null) });
      // A squash used the message; a fixup left it for the next commit.
      if (mode === "Squash") {
        subject = "";
        description = "";
      }
    } else {
      notify("success", `Committed ${shortId(commitId)}`);
      // The message stays for the next commit, and prefills the box next time.
      localStorage.setItem(`commitLast:${id}`, JSON.stringify({ action, subject, description }));
    }
    mode = "New commit";
    target = null;
    author = "";
    onCommitted(commitId);
    if (after === "push") show(PushDialog, (close) => ({ onClose: () => close() }));
    else if (after === "pushAll") pushToAll();
  };

  const submitOnCtrlEnter = (e: KeyboardEvent) => {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && canCommit) {
      e.preventDefault();
      commit(willDo);
    }
  };

  /** What the commit button does; picked from its menu and kept for next time. */
  const commitThen = stored<After>("commit.then", "nothing");
  let modeMenu = $state<{ right: number; bottom: number; minWidth: number } | null>(null);
  let split = $state<HTMLDivElement>();
  let menu = $state<HTMLUListElement>();

  $effect(() => {
    if (!modeMenu) return;
    const close = (e: MouseEvent) => split?.contains(e.target as Node) || menu?.contains(e.target as Node) || (modeMenu = null);
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && (modeMenu = null);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", onKey);
    const release = popupOpened(() => (modeMenu = null));
    return () => {
      release();
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", onKey);
    };
  });

  // Fixed and opening upwards, like the dropdowns: the box sits at the bottom of the window. Aligned to the button's right edge.
  const toggleModeMenu = () => {
    if (modeMenu || !split) {
      modeMenu = null;
      return;
    }
    const rect = split.getBoundingClientRect();
    modeMenu = { right: window.innerWidth - rect.right, bottom: window.innerHeight - rect.top + 3, minWidth: rect.width };
  };

  const pickMode = (after: After) => {
    commitThen.value = after;
    modeMenu = null;
  };

  const verb = $derived(amend ? "Amend" : "Commit");
  /** What the button does after committing; pushing needs a checked-out branch. */
  const severalRemotes = $derived(repo.remotes.length > 1);
  const willDo = $derived<After>(!repo.info?.head ? "nothing" : commitThen.value === "pushAll" && !severalRemotes ? "push" : commitThen.value);
  const AFTERS: After[] = ["nothing", "push", "pushAll"];
  const AFTER_LABEL: Record<After, string> = { nothing: "", push: " and Push…", pushAll: " and Push to All Remotes" };
</script>

<div class="pane commit-box">
  <div class="commit-options">
    <Dropdown value={mode} options={MODES} onChange={changeMode} label="Commit kind" />
    {#if mode !== "New commit"}
      <button
        class="amend-target"
        bind:this={targetButton}
        onclick={pickTarget}
        disabled={!repo.info?.headCommit || !!app.busy}
        title={target ? `${mode} ${target.shortId}: ${target.summary}` : amend ? "Choose the commit to amend" : "Choose the commit it goes into"}
      >
        <span>{target ? target.summary || target.shortId : amend ? "last commit" : "choose a commit"}</span>
        <Icon of={ChevronDown} size={13} />
      </button>
    {/if}
    <span class="spacer"></span>
    <button class="icon" onclick={showHistory} title="Recent messages"><Icon of={HistoryIcon} size={16} /></button>
  </div>
  <div class="commit-subject">
    <Dropdown value={action} options={COMMIT_ACTIONS} onChange={(a) => (action = a)} onKeyDown={submitOnCtrlEnter} label="Change type" disabled={mode === "Fixup"} />
    <input
      title={mode === "Fixup" ? "A fixup commit only carries the subject of the commit it goes into" : undefined}
      disabled={mode === "Fixup"}
      placeholder={mode === "Squash"
        ? "Added to the message of the squashed commit (optional)"
        : fileCount
          ? `Commit message (${fileCount} file${fileCount === 1 ? "" : "s"} selected)`
          : "Commit message"}
      bind:value={subject}
      onkeydown={submitOnCtrlEnter}
    />
  </div>
  <textarea placeholder="Description" disabled={mode === "Fixup"} bind:value={description} onkeydown={submitOnCtrlEnter}></textarea>
  <label class="commit-ticket">
    <span>RE:</span>
    <input placeholder="Ticket (optional)" disabled={mode === "Fixup"} bind:value={ticket} onkeydown={submitOnCtrlEnter} />
  </label>
  <div class="row">
    <button class="icon commit-options-toggle{customized ? ' customized' : ''}" bind:this={gear} title="Commit options" aria-expanded={optionsOpen} onclick={toggleOptions}>
      <Icon of={GearIcon} size={16} />
    </button>
    {#if optionsOpen}
      <div class="commit-options-panel" bind:this={optionsPanel} style:left="{optionsAt.left}px" style:bottom="{optionsAt.bottom}px">
        <h4>Git</h4>
        <label class="commit-options-field">
          <span>Author</span>
          <input placeholder={gitUser || "Name <mail@example.com>"} bind:value={author} />
        </label>
        <p class="commit-options-hint">For the next commit only; empty uses your Git user.</p>
        <label class="check">
          <input type="checkbox" checked={options.value.signOff} onchange={(e) => (options.value = { ...options.value, signOff: e.currentTarget.checked })} />
          Sign-off commit
        </label>
        <label class="check">
          <input type="checkbox" checked={options.value.runHooks} onchange={(e) => (options.value = { ...options.value, runHooks: e.currentTarget.checked })} />
          Run Git hooks
        </label>
        <p class="commit-options-hint">pre-commit and commit-msg</p>
      </div>
    {/if}
    <button class="with-icon" disabled={!canStash} title={stashBlocked ? `Stash the checked files with this message\n${stashBlocked}` : "Stash the checked files with this message"} onclick={() => onStash(message)}>
      <Icon of={StashIcon} /> Stash
    </button>
    <span class="spacer"></span>
    <div class="split-button" bind:this={split}>
      <button class="primary with-icon" disabled={!canCommit} title={commitBlocked ? `${verb} (Ctrl+Enter)\n${commitBlocked}` : `${verb} (Ctrl+Enter)`} onclick={() => commit(willDo)}>
        <Icon of={willDo === "nothing" ? CommitIcon : PushIcon} />
        {verb}{AFTER_LABEL[willDo]}
      </button>
      <button class="primary split-button-more" title="Choose what the button does" aria-haspopup="menu" aria-expanded={!!modeMenu} onclick={toggleModeMenu}>
        <Icon of={ChevronDown} />
      </button>
    </div>
    {#if modeMenu}
      <ul class="popup menu dropdown-list split-menu" role="menu" bind:this={menu} style:right="{modeMenu.right}px" style:bottom="{modeMenu.bottom}px" style:min-width="{modeMenu.minWidth}px">
        {#each AFTERS.filter((a) => a !== "pushAll" || severalRemotes) as after (after)}
          <li>
            <button
              type="button"
              role="menuitemradio"
              aria-checked={willDo === after}
              disabled={after !== "nothing" && !repo.info?.head}
              onclick={() => pickMode(after)}
            >
              <Icon of={after === "nothing" ? CommitIcon : PushIcon} />
              <span>{verb}{AFTER_LABEL[after]}</span>
              {#if willDo === after}<Icon of={CheckIcon} />{/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>
