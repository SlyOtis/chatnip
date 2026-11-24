<script lang="ts">
  import { onMount } from 'svelte'
  import type { Snippet } from 'svelte'
  import { putLaunchStep } from '$lib/window'
  import WindowManager from '$lib/components/window/WindowManager.svelte'
  import Tooltip from '$lib/tooltip/Tooltip.svelte'

  interface Props {
    children?: Snippet
  }

  interface Line {
    d: string
    width: number
    opacity: number
    mix: number
    motion?: 'flow' | 'sway'
  }

  let { children }: Props = $props()

  const end: Line[] = [
    { d: 'M 70 400 C 150 330 170 300 240 292 S 340 210 400 104', width: 0.7, opacity: 0.45, mix: 90 },
    { d: 'M 128 400 C 186 322 244 384 292 302 S 362 224 400 186', width: 1.4, opacity: 0.4, mix: 76, motion: 'sway' },
    { d: 'M 196 400 C 214 356 262 372 282 338 S 268 286 306 272 S 372 268 400 232', width: 0.6, opacity: 0.4, mix: 60 },
    { d: 'M 252 400 Q 300 300 400 262', width: 3.2, opacity: 0.22, mix: 48 },
    { d: 'M 300 400 C 298 348 352 338 354 372 S 322 394 318 366 S 344 318 400 312', width: 0.9, opacity: 0.42, mix: 34, motion: 'flow' },
    { d: 'M 340 400 Q 372 352 400 344', width: 1.8, opacity: 0.3, mix: 20 },
    { d: 'M 150 400 q 16 -18 34 -6 t 30 -14 t 32 -4', width: 0.6, opacity: 0.34, mix: 10 }
  ]

  const start: Line[] = [
    { d: 'M 372 0 Q 150 90 0 330', width: 0.7, opacity: 0.3, mix: 100 },
    { d: 'M 300 0 C 250 62 190 40 150 110 S 60 170 0 232', width: 1.9, opacity: 0.32, mix: 84, motion: 'sway' },
    { d: 'M 212 0 C 192 50 122 50 100 100 S 30 122 0 152', width: 0.6, opacity: 0.38, mix: 66, motion: 'flow' },
    { d: 'M 124 0 A 124 98 0 0 1 0 98', width: 2.8, opacity: 0.2, mix: 52 },
    { d: 'M 62 0 C 66 42 20 46 22 18 S 52 6 48 32 S 16 62 0 60', width: 0.9, opacity: 0.4, mix: 36 },
    { d: 'M 0 276 q 22 -16 44 0 t 44 0 t 44 0', width: 0.6, opacity: 0.3, mix: 22, motion: 'flow' },
    { d: 'M 258 0 q -8 26 14 40 t 6 44', width: 1.2, opacity: 0.26, mix: 12 }
  ]

  interface Bubble {
    shape: 'square' | 'round' | 'typing' | 'lines' | 'dot'
    at: number
    scale: number
    opacity: number
    mix: number
    filled?: boolean
  }

  const TRACK = 'M 24 400 Q 120 120 400 22'
  const LAP = 110

  const bubbles: Bubble[] = [
    { shape: 'square', at: 0.04, scale: 1.5, opacity: 0.7, mix: 100 },
    { shape: 'dot', at: 0.15, scale: 0.8, opacity: 0.5, mix: 90, filled: true },
    { shape: 'round', at: 0.24, scale: 2.1, opacity: 0.55, mix: 80 },
    { shape: 'typing', at: 0.4, scale: 1.2, opacity: 0.7, mix: 64, filled: true },
    { shape: 'lines', at: 0.53, scale: 1.9, opacity: 0.45, mix: 50 },
    { shape: 'round', at: 0.66, scale: 0.9, opacity: 0.6, mix: 36, filled: true },
    { shape: 'square', at: 0.76, scale: 1.1, opacity: 0.5, mix: 24 },
    { shape: 'typing', at: 0.9, scale: 1.7, opacity: 0.4, mix: 10 }
  ]

  let still = $state(false)

  function place(at: number): string {
    const rest = 1 - at
    const x = rest * rest * 24 + 2 * rest * at * 120 + at * at * 400
    const y = rest * rest * 400 + 2 * rest * at * 120 + at * at * 22
    return `translate(${x.toFixed(1)} ${y.toFixed(1)})`
  }

  onMount(() => {
    still = matchMedia('(prefers-reduced-motion: reduce)').matches
    putLaunchStep('ready')
  })
</script>

{#snippet bubble(item: Bubble)}
  <g class="ambient-bubble {item.filled ? 'ambient-bubble-filled' : ''}" style:--line-mix="{item.mix}%" style:--line-opacity={item.opacity} transform={still ? place(item.at) : undefined}>
    {#if !still}<animateMotion path={TRACK} dur="{LAP}s" begin="{-(item.at * LAP).toFixed(1)}s" repeatCount="indefinite" />{/if}
    <g transform="scale({item.scale})">
      {#if item.shape === 'square'}
        <path d="M -12 -9 h 24 a 4 4 0 0 1 4 4 v 9 a 4 4 0 0 1 -4 4 h -15 l -6 6 v -6 h -3 a 4 4 0 0 1 -4 -4 v -9 a 4 4 0 0 1 4 -4 z" />
      {:else if item.shape === 'round'}
        <path d="M -6 8.2 A 12 9.5 0 1 0 -9.2 6.1 L -12.5 13.5 Z" />
      {:else if item.shape === 'typing'}
        <path d="M -13 -8 h 26 a 5 5 0 0 1 5 5 v 6 a 5 5 0 0 1 -5 5 h 0 v 6 l -7 -6 h -19 a 5 5 0 0 1 -5 -5 v -6 a 5 5 0 0 1 5 -5 z" />
        <circle class="ambient-bubble-mark" cx="-7" cy="0" r="1.4" /><circle class="ambient-bubble-mark" cx="0" cy="0" r="1.4" /><circle class="ambient-bubble-mark" cx="7" cy="0" r="1.4" />
      {:else if item.shape === 'lines'}
        <path d="M -15 -11 h 30 a 3 3 0 0 1 3 3 v 16 a 3 3 0 0 1 -3 3 h -22 l -8 7 v -7 a 3 3 0 0 1 -3 -3 v -16 a 3 3 0 0 1 3 -3 z" />
        <path d="M -9 -4 h 18 M -9 2 h 11" />
      {:else}
        <path d="M -5 -5 h 10 a 3 3 0 0 1 3 3 v 4 a 3 3 0 0 1 -3 3 h -6 l -4 4 v -4 a 3 3 0 0 1 -3 -3 v -4 a 3 3 0 0 1 3 -3 z" />
      {/if}
    </g>
  </g>
{/snippet}

{#snippet art(corner: string, lines: Line[], riders: Bubble[] = [])}
  <svg class="ambient-lines {corner}" viewBox="0 0 400 400" fill="none" aria-hidden="true">
    {#each lines as line, index (line.d)}
      <path class="ambient-line {line.motion ? `ambient-line-${line.motion}` : ''}" style:--line-index={index} style:--line-width="{line.width}px" style:--line-opacity={line.opacity} style:--line-mix="{line.mix}%" d={line.d} />
    {/each}
    {#each riders as rider (rider.at)}{@render bubble(rider)}{/each}
  </svg>
{/snippet}

<WindowManager /><Tooltip />
<div class="relative z-[1] grid h-full bg-paper grid-rows-[2.5rem_minmax(0,1fr)]">
  {@render art('ambient-lines-end', end, bubbles)}
  {@render art('ambient-lines-start', start)}
  <img src="/favicon.svg" alt="" class="ambient-mark" />
  <div class="relative"></div>
  <div class="relative overflow-y-auto">
    {@render children?.()}
  </div>
</div>
