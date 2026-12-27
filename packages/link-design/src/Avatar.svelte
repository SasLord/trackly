<script lang="ts">
  import Icon from './Icon.svelte';
  import { initials, roomLetter, avatarColorIndex } from './avatar';
  import { getPresenceSource } from './presence';

  // Аватар ДС Link. Человек: инициалы на --lk-avatar-N, форма по --lk-avatar-radius.
  // Комната: буква названия; у направлений Б и В в скруглённом квадрате, у А форма общая;
  // значок «группа» 12px в правом нижнем углу у всех (D-13/D-20 Фазы 46).
  // Комната «для всех»: белый глиф вместо буквы, форма как у комнаты, углового значка нет
  // (D-14 Фазы 55.1, UI-SPEC §1.2). Мелким аватарам — упрощённый глиф со штрихом 2.
  // Присутствие (Фаза 55.2): кружок только у человека с числовым id и записью в источнике
  // (presence.ts). Вырез в плитке сделан маской: фон вокруг аватара бывает разный (DSN-02).
  let {
    kind = 'person',
    name,
    id,
    size = 32,
    presence = true,
    announce = true,
  }: {
    kind?: 'person' | 'room' | 'everyone';
    name: string;
    id: number | string;
    size?: 20 | 24 | 32 | 40;
    /** false выключает кружок там, где он не нужен или id не является пользователем. */
    presence?: boolean;
    /** false: состояние уже озвучивает родитель (строка беседы) - аватар скрыт от читалки. */
    announce?: boolean;
  } = $props();

  const lookup = getPresenceSource();
  const state = $derived(
    presence && kind === 'person' && typeof id === 'number' && lookup ? lookup(id) : null,
  );
  const PRESENCE_LABEL = { online: 'В сети', away: 'Отошёл', offline: 'Не в сети' } as const;
  const label = $derived(state ? PRESENCE_LABEL[state] : undefined);
  // IN-06 ревью 55.2: читалка называет человека, а не одно «В сети».
  const spoken = $derived(label && announce ? (name ? `${name}: ${label}` : label) : undefined);
  const DOT = { 20: 6, 24: 8, 32: 10, 40: 12 } as const;

  const text = $derived(kind === 'room' ? roomLetter(name) : initials(name));
  const idx = $derived(avatarColorIndex(id));
  const EVERYONE_GLYPH = { 20: 12, 24: 14, 32: 18, 40: 22 } as const;
  const small = $derived(size <= 24);
</script>

<span
  class="lk-avatar"
  class:room={kind === 'room'}
  class:everyone={kind === 'everyone'}
  style:--lk-av-size="{size}px"
  style:--lk-av-dot="{DOT[size]}px"
  role={spoken ? 'img' : undefined}
  title={label}
  aria-label={spoken}
  aria-hidden={spoken ? undefined : 'true'}
>
  <span class="face" class:cut={state} style:background="var(--lk-avatar-{idx})">
    <span class="glyph">
      {#if kind === 'everyone'}
        <Icon
          name={small ? 'everyone-sm' : 'everyone'}
          size={EVERYONE_GLYPH[size]}
          strokeWidth={small ? 2 : undefined}
        />
      {:else}
        {text}
      {/if}
    </span>
  </span>
  {#if kind === 'room'}
    <span class="badge"><Icon name="group" size={10} /></span>
  {/if}
  {#if state}
    <span class="dot {state}"></span>
  {/if}
</span>

<style>
  .lk-avatar {
    position: relative;
    flex: none;
    display: inline-flex;
    width: var(--lk-av-size);
    height: var(--lk-av-size);
  }

  .face {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    border-radius: var(--lk-avatar-radius);
    /* Инициалы белые в обеих темах (UI-SPEC §7.2): палитра аватаров от темы не зависит. */
    color: white;
    font-weight: 600;
    font-size: calc(var(--lk-av-size) * 0.4);
    line-height: 1;
    user-select: none;
  }

  :global(.lk-root[data-dir='B']) .lk-avatar.room .face,
  :global(.lk-root[data-dir='V']) .lk-avatar.room .face,
  :global(.lk-root[data-dir='B']) .lk-avatar.everyone .face,
  :global(.lk-root[data-dir='V']) .lk-avatar.everyone .face {
    border-radius: var(--lk-radius-md);
  }

  /* Вырез под кружком: центр совпадает с центром кружка, радиус D/2 + 2px. */
  .face.cut {
    -webkit-mask: radial-gradient(
      circle at calc(100% - var(--lk-av-dot) / 2) calc(100% - var(--lk-av-dot) / 2),
      transparent calc(var(--lk-av-dot) / 2 + 2px),
      black calc(var(--lk-av-dot) / 2 + 2.5px)
    );
    mask: radial-gradient(
      circle at calc(100% - var(--lk-av-dot) / 2) calc(100% - var(--lk-av-dot) / 2),
      transparent calc(var(--lk-av-dot) / 2 + 2px),
      black calc(var(--lk-av-dot) / 2 + 2.5px)
    );
  }

  .dot {
    position: absolute;
    right: 0;
    bottom: 0;
    box-sizing: border-box;
    width: var(--lk-av-dot);
    height: var(--lk-av-dot);
    border-radius: 50%;
  }

  .dot.online {
    background: var(--lk-presence-online);
  }

  .dot.away {
    background: var(--lk-presence-away);
  }

  /* Полое кольцо: форма - второй носитель смысла помимо цвета (DSN-01). */
  .dot.offline {
    border: 2px solid var(--lk-presence-offline);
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
