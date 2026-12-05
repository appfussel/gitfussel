<script lang="ts" module>
  const W = 14;
  const H = 24;
</script>

<script lang="ts">
  import { LANE_COLORS, type GraphRow } from "../lib/graph";

  let { row, maxWidth }: { row: GraphRow; maxWidth: number } = $props();

  const x = (lane: number) => lane * W + W / 2;
  const color = (c: number) => LANE_COLORS[c % LANE_COLORS.length];
  const width = $derived(Math.min(row.width, maxWidth) * W);
</script>

<svg class="graph" {width} height={H}>
  {#each row.top as l, i (`t${i}`)}
    <path d="M{x(l.from)} 0 C{x(l.from)} {H / 4} {x(l.to)} {H / 4} {x(l.to)} {H / 2}" style:stroke={color(l.color)} fill="none" stroke-width={1.6} />
  {/each}
  {#each row.bottom as l, i (`b${i}`)}
    <path d="M{x(l.from)} {H / 2} C{x(l.from)} {(3 * H) / 4} {x(l.to)} {(3 * H) / 4} {x(l.to)} {H}" style:stroke={color(l.color)} fill="none" stroke-width={1.6} />
  {/each}
  <circle cx={x(row.lane)} cy={H / 2} r={4} style:fill={color(row.color)} style:stroke="var(--bg)" stroke-width={1.5} />
</svg>
