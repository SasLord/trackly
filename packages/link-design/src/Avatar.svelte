<script lang="ts">
  import Icon from './Icon.svelte';
  import { initials, roomLetter, avatarColorIndex } from './avatar';
  import { getPresenceSource } from './presence';
  import { getAvatarSource, type AvatarUrls } from './avatarSource';

  // Аватар ДС Link. Человек: фото или инициалы на --lk-avatar-N, круг во всех направлениях
  // (D-12 Фазы 55.3). Комната: буква названия в скруглённом квадрате (--lk-avatar-radius, у Б и В
  // --lk-radius-md); значок «группа» 12px в правом нижнем углу у всех (D-13/D-20 Фазы 46).
  // Комната «для всех»: белый глиф вместо буквы, форма как у комнаты, углового значка нет
  // (D-14 Фазы 55.1, UI-SPEC §1.2). Мелким аватарам — упрощённый глиф со штрихом 2.
  // Присутствие (Фаза 55.2): кружок только у человека с числовым id и записью в источнике
  // (presence.ts). Вырез в плитке сделан маской: фон вокруг аватара бывает разный (DSN-02).
  // Фото (Фаза 55.3): берётся из источника (avatarSource.ts) по id человека. До загрузки и при
  // сбое видны инициалы; новая версия грузится невидимо поверх прежней и сменяет её целиком.
  let {
    kind = 'person',
    name,
    id,
    size = 32,
    presence = true,
    photo = true,
    announce = true,
  }: {
    kind?: 'person' | 'room' | 'everyone';
    name: string;
    id: number | string;
    /** 64 и 96 - только люди («Профиль», карточка пользователя), кружка присутствия там нет. */
    size?: 20 | 24 | 28 | 32 | 40 | 64 | 96;
    /** false выключает кружок там, где он не нужен или id не является пользователем. */
    presence?: boolean;
    /** false обязателен там, где id может быть номером беседы или сообщения: иначе чужое фото. */
    photo?: boolean;
    /** false: состояние уже озвучивает родитель (строка беседы) - аватар скрыт от читалки. */
    announce?: boolean;
  } = $props();

  const lookup = getPresenceSource();
  const DOT = { 20: 6, 24: 8, 28: 8, 32: 10, 40: 12, 64: 0, 96: 0 } as const;
  const dot = $derived(DOT[size]);
  const presenceState = $derived(
    dot && presence && kind === 'person' && typeof id === 'number' && lookup ? lookup(id) : null,
  );
  const PRESENCE_LABEL = { online: 'В сети', away: 'Отошёл', offline: 'Не в сети' } as const;
  const label = $derived(presenceState ? PRESENCE_LABEL[presenceState] : undefined);
  // IN-06 ревью 55.2: читалка называет человека, а не одно «В сети».
  const spoken = $derived(label && announce ? (name ? `${name}: ${label}` : label) : undefined);

  const photoOf = getAvatarSource();
  const urls = $derived(
    photo && kind === 'person' && typeof id === 'number' && photoOf ? photoOf(id) : null,
  );
  const want = $derived(urls ? (size <= 40 ? urls.small : urls.large) : null);
  let loaded = $state.raw<{ id: number | string; src: string } | null>(null);
  let failed = $state.raw<{ urls: AvatarUrls | null; src: string } | null>(null);
  // Прежнее фото годится, только пока у ТОГО ЖЕ человека фото есть: в переиспользованной строке
  // чужое лицо не мелькает ни на кадр (T-55.3-09).
  const shown = $derived(urls && loaded && loaded.id === id ? loaded.src : null);
  // Повтор после сбоя - при новом адресе или новом объекте от источника (после ресинка).
  const broken = $derived(failed !== null && failed.urls === urls && failed.src === want);
  const pending = $derived(want !== shown && !broken ? want : null);
  const layers = $derived([shown, pending].filter((s) => s !== null));

  // Удалённое или чужое фото забывается: вернувшись, оно не покажется до загрузки нового.
  $effect(() => {
    if (loaded && !shown) loaded = null;
  });

  function onPhotoLoad(src: string) {
    if (src === pending) loaded = { id, src };
  }

  function onPhotoError(src: string) {
    if (src !== pending) return;
    failed = { urls, src };
    loaded = null;
  }

  const text = $derived(kind === 'room' ? roomLetter(name) : initials(name));
  const idx = $derived(avatarColorIndex(id));
  const EVERYONE_GLYPH = { 20: 12, 24: 14, 28: 16, 32: 18, 40: 22, 64: 36, 96: 54 } as const;
  const small = $derived(size <= 24);
</script>

<span
  class="lk-avatar"
  class:room={kind === 'room'}
  class:everyone={kind === 'everyone'}
  style:--lk-av-size="{size}px"
  style:--lk-av-dot="{dot}px"
  role={spoken ? 'img' : undefined}
  title={label}
  aria-label={spoken}
  aria-hidden={spoken ? undefined : 'true'}
>
  <span
    class="face"
    class:cut={presenceState}
    class:has-photo={shown}
    style:background={shown ? 'transparent' : `var(--lk-avatar-${idx})`}
  >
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
    {#each layers as src (src)}
      <img
        class="photo"
        class:pending={src === pending}
        {src}
        alt=""
        draggable="false"
        decoding="async"
        onload={() => onPhotoLoad(src)}
        onerror={() => onPhotoError(src)}
      />
    {/each}
  </span>
  {#if kind === 'room'}
    <span class="badge"><Icon name="group" size={10} /></span>
  {/if}
  {#if presenceState}
    <span class="dot {presenceState}"></span>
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
    position: relative;
    overflow: hidden;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    border-radius: 50%;
    /* Инициалы белые в обеих темах (UI-SPEC §7.2): палитра аватаров от темы не зависит. */
    color: white;
    font-weight: 600;
    font-size: calc(var(--lk-av-size) * 0.4);
    line-height: 1;
    user-select: none;
  }

  .lk-avatar.room .face,
  .lk-avatar.everyone .face {
    border-radius: var(--lk-avatar-radius);
  }

  :global(.lk-root[data-dir='B']) .lk-avatar.room .face,
  :global(.lk-root[data-dir='V']) .lk-avatar.room .face,
  :global(.lk-root[data-dir='B']) .lk-avatar.everyone .face,
  :global(.lk-root[data-dir='V']) .lk-avatar.everyone .face {
    border-radius: var(--lk-radius-md);
  }

  .photo {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .photo.pending {
    opacity: 0;
  }

  .has-photo .glyph {
    visibility: hidden;
  }

  /* Кольцо внутрь: фото на белом фоне не сливается с окном (DSN-05). */
  .face.has-photo::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px var(--lk-avatar-ring);
    pointer-events: none;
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
