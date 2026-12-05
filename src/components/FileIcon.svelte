<script lang="ts" module>
  import table from "../lib/fileIcons.json";

  // Inline SVGs, so their colors follow the --ctp-* variables of the active flavor. They are bundled
  // rather than loaded on demand: a failed lazy import would leave every icon of that type empty.
  const sources = import.meta.glob<string>("../assets/file-icons/*.svg", { query: "?raw", import: "default", eager: true });

  const names: Record<string, string> = table.names;
  const extensions: Record<string, string> = table.extensions;

  /** Icon name for a file: exact file name first, then the longest matching extension (`d.ts` before `ts`). */
  export function iconFor(path: string): string {
    const name = (path.split(/[\\/]/).pop() ?? path).toLowerCase();
    if (names[name]) return names[name];
    for (let dot = name.indexOf("."); dot >= 0; dot = name.indexOf(".", dot + 1)) {
      const icon = extensions[name.slice(dot + 1)];
      if (icon) return icon;
    }
    return "_file";
  }

  /** The SVG markup of an icon by name. */
  export function iconSvg(icon: string): string {
    return sources[`../assets/file-icons/${icon}.svg`] ?? sources["../assets/file-icons/_file.svg"];
  }
</script>

<script lang="ts">
  let { path }: { path: string } = $props();

  const svg = $derived(iconSvg(iconFor(path)));
</script>

<span class="file-icon" aria-hidden="true">{@html svg}</span>
