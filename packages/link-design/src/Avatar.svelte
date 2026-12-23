<script lang="ts">
  import Icon from './Icon.svelte';
  import { initials, roomLetter, avatarColorIndex } from './avatar';

  // Аватар ДС Link. Человек: инициалы на --lk-avatar-N, форма по --lk-avatar-radius.
  // Комната: буква названия; у направлений Б и В в скруглённом квадрате, у А форма общая;
  // значок «группа» 12px в правом нижнем углу у всех (D-13/D-20 Фазы 46).
  let {
    kind = 'person',
    name,
    id,
    size = 32,
  }: {
    kind?: 'person' | 'room';
    name: string;
    id: number | string;
    size?: 20 | 24 | 32 | 40;
  } = $props();

  const text = $derived(kind === 'room' ? roomLetter(name) : initials(name));
  const idx = $derived(avatarColorIndex(id));
</script>

<span
  class="lk-avatar"
  class:room={kind === 'room'}
  style:--lk-av-size="{size}px"
  style:background="var(--lk-avatar-{idx})"
  aria-hidden="true"
>
  <span class="glyph">{text}</span>
  {#if kind === 'room'}
    <span class="badge"><Icon name="group" size={10} /></span>
  {/if}
</span>

<style>
  .lk-avatar {
    position: relative;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--lk-av-size);
    height: var(--lk-av-size);
    border-radius: var(--lk-avatar-radius);
    /* Инициалы белые в обеих темах (UI-SPEC §7.2): палитра аватаров от темы не зависит. */
    color: white;
    font-weight: 600;
    font-size: calc(var(--lk-av-size) * 0.4);
    line-height: 1;
    user-select: none;
  }

  :global(.lk-root[data-dir='B']) .lk-avatar.room,
  :global(.lk-root[data-dir='V']) .lk-avatar.room {
    border-radius: var(--lk-radius-md);
  }

  .badge {
    position: absolute;
    right: -3px;
    bottom: -3px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--lk-surface);
    color: var(--lk-text-2);
    box-shadow: 0 0 0 1px var(--lk-border);
  }
</style>
