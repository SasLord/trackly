<script lang="ts">
  import type { Editor } from '@tiptap/core';
  import Icon from '@trackly/link-design/Icon.svelte';
  import type { IconName } from '@trackly/link-design/icons';
  import { mountInIsland } from '@trackly/link-design/portal';
  import { FLOATING_IDS, toolbarGroups } from '../policies/toolbarModel';
  import { PRESSABLE, readToolbarState, runToolbarCommand } from './toolbarCommands';

  // Плавающее меню по выделению (UI-SPEC §9.3): Жирный, Курсив, Ссылка, Код. Появляется над
  // выделением независимо от панели «Aa»; исчезает при снятии выделения, Esc, потере фокуса
  // и в блоке кода. Положение считается по координатам ProseMirror, узел живёт в острове Link.
  let {
    editor,
    rev,
    isMac,
    onLink,
  }: { editor: Editor | null; rev: number; isMac: boolean; onLink: () => void } = $props();

  const MENU_H = 32;
  const GAP = 6;
  let focused = $state(false);
  let dismissed: string | null = $state(null);

  const buttons = $derived(
    FLOATING_IDS.map((id) =>
      toolbarGroups(isMac)
        .flatMap((g) => g.buttons)
        .find((b) => b.id === id),
    ).filter((b) => b !== undefined),
  );
  const st = $derived.by(() => {
    void rev;
    return readToolbarState(editor);
  });

  $effect(() => {
    const ed = editor;
    if (!ed) return;
    focused = ed.isFocused;
    const onFocus = (): void => {
      focused = true;
    };
    // Не сразу: фокус теряет и поле, убираемое посреди перерисовки, состояние там менять нельзя.
    const onBlur = (): void => {
      queueMicrotask(() => (focused = ed.isFocused));
    };
    ed.on('focus', onFocus);
    ed.on('blur', onBlur);
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') {
        const { from, to } = ed.state.selection;
        dismissed = `${from}-${to}`;
      }
    };
    const dom = ed.view.dom;
    dom.addEventListener('keydown', onKey);
    return () => {
      ed.off('focus', onFocus);
      ed.off('blur', onBlur);
      dom.removeEventListener('keydown', onKey);
    };
  });

  const pos = $derived.by(() => {
    void rev;
    const ed = editor;
    if (!ed || ed.isDestroyed || !focused || !ed.isEditable) return null;
    const { from, to, empty } = ed.state.selection;
    if (empty || dismissed === `${from}-${to}`) return null;
    if (ed.state.selection.$from.parent.type.name === 'codeBlock') return null;
    const a = ed.view.coordsAtPos(from);
    const b = ed.view.coordsAtPos(to);
    const w = 4 * 32 + 3 * 4 + 8;
    let top = a.top - MENU_H - GAP - 8;
    if (top < 8) top = b.bottom + GAP;
    const left = Math.max(8, Math.min(a.left, window.innerWidth - w - 8));
    return { top, left };
  });

  function keep(e: MouseEvent): void {
    e.preventDefault();
  }
</script>

{#if pos}
  <div
    class="float"
    role="toolbar"
    aria-label="Форматирование выделения"
    use:mountInIsland
    style:top="{pos.top}px"
    style:left="{pos.left}px"
  >
    {#each buttons as b (b.id)}
      <button
        type="button"
        class="tb"
        class:on={PRESSABLE.has(b.id) && st.active[b.id] === true}
        aria-pressed={PRESSABLE.has(b.id) ? st.active[b.id] === true : undefined}
        title={b.title}
        aria-label={b.label}
        onmousedown={keep}
        onclick={() => runToolbarCommand(editor, b.id, onLink)}
      >
        {#if b.icon}
          <Icon name={b.icon as IconName} size={18} />
        {:else}
          <span class={b.id === 'bold' ? 'g-bold' : 'g-italic'}>{b.glyph}</span>
        {/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .float {
    position: fixed;
    z-index: 55;
    display: flex;
    gap: var(--lk-space-1);
    padding: var(--lk-space-1);
    background: var(--lk-surface);
    color: var(--lk-text);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    box-shadow: var(--lk-shadow-1);
  }

  .tb {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-text-2);
    font: inherit;
    cursor: pointer;
  }

  .tb:hover,
  .tb.on {
    background: var(--lk-sunken);
    color: var(--lk-text);
  }

  .tb:focus-visible {
    outline: none;
    box-shadow: inset 0 0 0 2px var(--lk-focus);
  }

  .g-bold {
    font-weight: 700;
  }

  .g-italic {
    font-style: italic;
  }
</style>
