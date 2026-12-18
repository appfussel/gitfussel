<script lang="ts">
  import Icon from "uifussel/components/Icon.svelte";
  import { SearchIcon } from "../../lib/icons";

  /** The log's text filter with its regex (`.*`), match case (`Cc`) and search in changes (`±`) toggles. */
  let {
    value,
    onChange,
    regex,
    onRegex,
    matchCase,
    onMatchCase,
    inChanges,
    onInChanges,
  }: {
    value: string;
    onChange: (v: string) => void;
    regex: boolean;
    onRegex: (on: boolean) => void;
    matchCase: boolean;
    onMatchCase: (on: boolean) => void;
    /** Look for the text in what the commits changed instead of in their messages. */
    inChanges: boolean;
    onInChanges: (on: boolean) => void;
  } = $props();
</script>

{#snippet toggle(on: boolean, onClick: () => void, title: string, text: string)}
  <button
    class="text-toggle{on ? ' on' : ''}"
    {title}
    aria-pressed={on}
    onclick={(e) => {
      e.preventDefault();
      onClick();
    }}
  >
    {text}
  </button>
{/snippet}

<label class="search-box text-filter">
  <Icon of={SearchIcon} />
  <input placeholder={inChanges ? "Text in the changes" : "Text or hash"} {value} oninput={(e) => onChange(e.currentTarget.value)} onkeydown={(e) => e.key === "Escape" && onChange("")} />
  {@render toggle(regex, () => onRegex(!regex), "Regex", ".*")}
  {@render toggle(matchCase, () => onMatchCase(!matchCase), "Match Case", "Cc")}
  {@render toggle(
    inChanges,
    () => onInChanges(!inChanges),
    "Search in Changes\nCommits that add or remove the text; with .* those that change lines matching it (POSIX regex)",
    "±",
  )}
</label>
