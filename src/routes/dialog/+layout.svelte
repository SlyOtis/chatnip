<script lang="ts">
  import { onMount, setContext, type Snippet } from 'svelte'
  import { beforeNavigate } from '$app/navigation'
  import { navigable } from '$lib/popover'
  import { closeDialog, dialogPayload, fitDialog, navigateMain, showDialog } from '$lib/dialog'
  import Tooltip from '$lib/tooltip/Tooltip.svelte'

  interface Props {
    children?: Snippet
  }

  let { children }: Props = $props()

  setContext('dialog', true)

  const STRIP_PX = 20
  const SHARE = 0.85
  const GLIDE_MS = 200
  const name = dialogPayload().name
  const perch = [...name].reduce((sum, letter) => sum + letter.charCodeAt(0), 0) % 3
  let panel = $state<HTMLDivElement | null>(null)
  let shown = false
  let base = 0
  let goal = 0
  let glide = 0

  beforeNavigate((navigation) => {
    const to = navigation.to?.url
    if (!to || to.pathname.startsWith('/dialog')) return
    navigation.cancel()
    navigateMain({ kind: 'goto', path: `${to.pathname}${to.search}${to.hash}` })
    closeDialog()
  })

  function wanted(): number | null {
    const content = panel?.querySelector<HTMLElement>('[data-sheet-content]')
    if (!content) return null
    const footer = panel?.querySelector<HTMLElement>('[data-sheet-footer]')
    const head = panel?.querySelector<HTMLElement>('[data-sheet-head]')
    const last = content.lastElementChild
    const natural = last ? last.getBoundingClientRect().bottom - content.getBoundingClientRect().top + content.scrollTop : content.scrollHeight
    return Math.ceil(natural) + (head?.offsetHeight ?? 0) + (footer?.offsetHeight ?? 0) + STRIP_PX + 2
  }

  function fit() {
    const height = wanted()
    if (height === null) return
    const limit = Math.round(screen.availHeight * SHARE)
    const target = Math.min(Math.max(height, base), limit)
    if (target === goal || Math.abs(target - window.innerHeight) < 3) return
    goal = target
    cancelAnimationFrame(glide)
    if (!shown || matchMedia('(prefers-reduced-motion: reduce)').matches) {
      fitDialog(window.innerWidth, target, limit)
      return
    }
    const from = window.innerHeight
    const started = performance.now()
    const step = (now: number) => {
      const progress = Math.min(1, (now - started) / GLIDE_MS)
      const eased = 1 - Math.pow(1 - progress, 3)
      fitDialog(window.innerWidth, from + (target - from) * eased, limit)
      if (progress < 1) glide = requestAnimationFrame(step)
    }
    glide = requestAnimationFrame(step)
  }

  onMount(() => {
    base = window.innerHeight
    const observer = new MutationObserver(() => requestAnimationFrame(fit))
    if (panel) observer.observe(panel, { childList: true, subtree: true, characterData: true, attributes: true })
    const frame = requestAnimationFrame(() => {
      fit()
      requestAnimationFrame(() => {
        if (shown) return
        shown = true
        showDialog()
      })
    })
    return () => {
      cancelAnimationFrame(frame)
      cancelAnimationFrame(glide)
      observer.disconnect()
    }
  })

  function keydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented) return
    e.preventDefault()
    closeDialog()
  }
</script>

<Tooltip />
<div data-testid="dialog-window" data-dialog={name} role="dialog" aria-label={name} tabindex="-1" class="dialog-window rise relative flex h-full flex-col overflow-hidden rounded-[var(--radius-sheet)] glass shadow-[0_32px_80px_rgb(0_0_0/0.45),0_0_0_1px_rgb(255_255_255/0.06)]" use:navigable onkeydown={keydown}>
  <div class="dialog-ambient" aria-hidden="true">
    <span class="dialog-ambient-spot"></span><span class="dialog-ambient-spot"></span><span class="dialog-ambient-spot"></span>
    <img src="/favicon.svg" alt="" class="dialog-cat" data-perch={perch} />
  </div>
  <div class="relative z-[1] h-5 shrink-0" data-tauri-drag-region></div>
  <div class="relative z-[1] flex min-h-0 flex-1 flex-col" bind:this={panel}>
    {@render children?.()}
  </div>
</div>
