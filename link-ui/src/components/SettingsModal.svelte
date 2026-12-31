<script lang="ts">
  // ALR-07, D-19..D-21: «Настройки» Link. Кнопки сохранения нет: каждое изменение уходит в
  // linkPrefs.set сразу, при ошибке значение откатывается и показывается строка role=alert.
  import { onDestroy } from 'svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkSelect from '@trackly/link-design/LkSelect.svelte';
  import LkSwitch from '@trackly/link-design/LkSwitch.svelte';
  import LinkMark from '@trackly/link-design/LinkMark.svelte';
  import Icon from '@trackly/link-design/Icon.svelte';
  import {
    DEFAULT_PREFS,
    type Dir,
    type Icon as IconId,
    type LinkPrefs,
    type PrefTheme,
    type SoundSet,
  } from '@trackly/link-design/prefs';
  import { previewSound } from '@trackly/chat/soundPlayer';
  import { linkPrefs, type PrefsState } from '../lib/linkPrefs';
  import NotifyReasons from './NotifyReasons.svelte';
  import ProfilePanel from './ProfilePanel.svelte';

  type Section = 'profile' | 'notify' | 'look';

  interface Props {
    open: boolean;
    /** Нет связи с сервером: настройки изменить нельзя. */
    offline?: boolean;
    /** Платформа из состояния Link (для подсказки «системные уведомления»). */
    platform?: string;
    /** С какого раздела открыть; без него - последний открытый. */
    initialSection?: Section;
    /** Вошедший пользователь; null - имя ещё неизвестно. */
    account?: { id: number; name: string } | null;
    onClose: () => void;
  }

  const {
    open,
    offline = false,
    platform = '',
    initialSection,
    account = null,
    onClose,
  }: Props = $props();

  let section = $state<Section>('notify');
  // До отрисовки: иначе на миг смонтировался бы прежний раздел.
  $effect.pre(() => {
    if (open && initialSection) section = initialSection;
  });
  let prefs = $state<LinkPrefs>(DEFAULT_PREFS);
  let failed = $state(false);

  const unsub = linkPrefs.subscribeState((s: PrefsState) => {
    prefs = s.prefs;
    failed = s.failed;
  });
  onDestroy(unsub);

  const isWindows = $derived(/win/i.test(platform));
  const systemHint = $derived(
    isWindows
      ? 'Используются стандартные уведомления Windows.'
      : 'Используются стандартные уведомления системы.',
  );
  const locked = $derived(offline);
  const subLocked = $derived(offline || !prefs.notifEnabled);

  const THEME_OPTS: { v: PrefTheme; label: string }[] = [
    { v: 'system', label: 'Как в системе' },
    { v: 'light', label: 'Светлая' },
    { v: 'dark', label: 'Тёмная' },
  ];
  const DIR_OPTS: { v: Dir; label: string }[] = [
    { v: 'A', label: 'Сланец' },
    { v: 'B', label: 'Терракота' },
    { v: 'V', label: 'Малина' },
  ];
  const ICON_OPTS: { v: IconId; label: string }[] = [
    { v: 1, label: 'Звено' },
    { v: 2, label: 'Две реплики' },
    { v: 3, label: 'l в облачке' },
  ];

  const SOUND_OPTS: { v: SoundSet; label: string; hint: string }[] = [
    { v: 'bright', label: 'Звонкие', hint: 'Громкие и яркие' },
    { v: 'soft', label: 'Мягкие', hint: 'Спокойные, прежние' },
    { v: 'bell', label: 'Колокольчик', hint: 'Звон с отзвуком' },
  ];

  function set(patch: Partial<LinkPrefs>) {
    void linkPrefs.set(patch);
  }

  function preview(kind: 'normal' | 'call') {
    void previewSound(kind, { enabled: prefs.notifSound, set: prefs.notifSoundSet });
  }

  // Выбранный набор сразу слышно: играет его обычный сигнал.
  function pickSounds(v: SoundSet) {
    set({ notifSoundSet: v });
    void previewSound('normal', { enabled: prefs.notifSound, set: v });
  }
</script>

{#snippet alertRow()}
  {#if offline}
    <p class="offline">Нет связи с сервером — настройки изменить нельзя.</p>
  {/if}
  {#if failed}
    <p class="alert" role="alert">
      <Icon name="warning" size={16} />
      <span>Не удалось сохранить настройку. Проверьте связь с сервером и повторите.</span>
    </p>
  {/if}
{/snippet}

<LkModal {open} title="Настройки" width={560} pinFooter {onClose}>
  <div class="settings">
    <nav class="sections" aria-label="Разделы настроек">
      <button
        type="button"
        class:current={section === 'profile'}
        aria-current={section === 'profile' ? 'page' : undefined}
        onclick={() => (section = 'profile')}>Профиль</button
      >
      <button
        type="button"
        class:current={section === 'notify'}
        aria-current={section === 'notify' ? 'page' : undefined}
        onclick={() => (section = 'notify')}>Уведомления</button
      >
      <button
        type="button"
        class:current={section === 'look'}
        aria-current={section === 'look' ? 'page' : undefined}
        onclick={() => (section = 'look')}>Оформление</button
      >
    </nav>
    <div class="panel">
      {#if section === 'profile'}
        <ProfilePanel {account} {offline} />
      {:else if section === 'notify'}
        <h3>Уведомления</h3>
        {@render alertRow()}
        <LkSwitch
          label="Показывать уведомления"
          hint="Если выключено, уведомления не появляются, а счётчики непрочитанного остаются."
          checked={prefs.notifEnabled}
          disabled={locked}
          onchange={(v) => set({ notifEnabled: v })}
        />
        <fieldset disabled={subLocked} class:dim={subLocked}>
          <legend>Вид уведомлений</legend>
          <label class="opt">
            <input
              type="radio"
              name="notif-kind"
              checked={prefs.notifKind === 'own'}
              onchange={() => set({ notifKind: 'own' })}
            />
            <span class="opt-text">
              <span>Уведомления Link</span>
              <span class="hint"
                >Появляются над треем, даже если уведомления системы отключены.</span
              >
            </span>
          </label>
          <label class="opt">
            <input
              type="radio"
              name="notif-kind"
              checked={prefs.notifKind === 'system'}
              onchange={() => set({ notifKind: 'system' })}
            />
            <span class="opt-text">
              <span>Уведомления системы</span>
              <span class="hint">{systemHint}</span>
            </span>
          </label>
        </fieldset>
        {#if prefs.notifKind !== 'system'}
          <fieldset disabled={subLocked} class:dim={subLocked}>
            <legend>Сколько показывать</legend>
            <label class="opt">
              <input
                type="radio"
                name="notif-mode"
                checked={prefs.notifMode === 'timed'}
                onchange={() => set({ notifMode: 'timed' })}
              />
              <span class="opt-text">
                <span>Скрывать через 6 секунд</span>
                <span class="hint"
                  >Упоминания и ответы на ваши сообщения остаются, пока вы их не закроете.</span
                >
              </span>
            </label>
            <label class="opt">
              <input
                type="radio"
                name="notif-mode"
                checked={prefs.notifMode === 'sticky'}
                onchange={() => set({ notifMode: 'sticky' })}
              />
              <span class="opt-text"><span>Оставлять до закрытия</span></span>
            </label>
          </fieldset>
        {/if}
        <LkSwitch
          label="Звук"
          hint="Короткий сигнал при новом сообщении; у упоминания и ответа он другой."
          checked={prefs.notifSound}
          disabled={subLocked}
          onchange={(v) => set({ notifSound: v })}
        />
        <div class="sounds">
          <span class="legend" id="sound-set-label">Набор звуков</span>
          <LkSelect
            value={prefs.notifSoundSet}
            options={SOUND_OPTS}
            labelledby="sound-set-label"
            icon="bell"
            disabled={subLocked || !prefs.notifSound}
            onchange={pickSounds}
          />
        </div>
        <div class="links">
          <button
            type="button"
            class="linkbtn"
            disabled={subLocked || !prefs.notifSound}
            onclick={() => preview('normal')}>Прослушать</button
          >
          <button
            type="button"
            class="linkbtn"
            disabled={subLocked || !prefs.notifSound}
            onclick={() => preview('call')}>Прослушать сигнал упоминания</button
          >
        </div>
        <NotifyReasons {prefs} disabled={subLocked} onset={set} />
        <p class="note">
          Отключить уведомления отдельной беседы можно в её меню (⋯ → «Отключить уведомления»),
          отдельной заявки — колокольчиком в её карточке.
        </p>
      {:else if section === 'look'}
        <h3>Оформление</h3>
        {@render alertRow()}
        <fieldset disabled={locked} class:dim={locked}>
          <legend>Тема</legend>
          {#each THEME_OPTS as o (o.v)}
            <label class="opt">
              <input
                type="radio"
                name="look-theme"
                checked={prefs.theme === o.v}
                onchange={() => set({ theme: o.v })}
              />
              <span class="opt-text"><span>{o.label}</span></span>
            </label>
          {/each}
        </fieldset>
        <div class="cards-group" role="group" aria-label="Цветовое оформление">
          <span class="legend">Цветовое оформление</span>
          <div class="cards">
            {#each DIR_OPTS as o (o.v)}
              <button
                type="button"
                class="card"
                aria-pressed={prefs.direction === o.v}
                disabled={locked}
                onclick={() => set({ direction: o.v })}>{o.label}</button
              >
            {/each}
          </div>
        </div>
        <div class="cards-group" role="group" aria-label="Значок">
          <span class="legend">Значок</span>
          <div class="cards">
            {#each ICON_OPTS as o (o.v)}
              <button
                type="button"
                class="card"
                aria-pressed={prefs.icon === o.v}
                disabled={locked}
                onclick={() => set({ icon: o.v })}
              >
                <span class="mark"><LinkMark variant={o.v} size={24} /></span>
                <span>{o.label}</span>
              </button>
            {/each}
          </div>
          <p class="note">
            {platform === 'macos'
              ? 'Так значок выглядит в строке меню и в Dock.'
              : 'Так значок выглядит в трее, на панели задач и на ярлыках.'}
          </p>
        </div>
      {/if}
    </div>
  </div>
  {#snippet footer()}
    <LkButton variant="secondary" onclick={onClose}>Закрыть</LkButton>
  {/snippet}
</LkModal>

<style>
  .settings {
    display: flex;
    gap: var(--lk-space-4);
    min-height: 320px;
  }

  .sections {
    flex: none;
    width: 160px;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
    padding: var(--lk-space-2);
    background: var(--lk-side);
    border-radius: var(--lk-radius-md);
    align-self: flex-start;
  }

  .sections button {
    height: 32px;
    padding: 0 var(--lk-space-2);
    border: 0;
    border-radius: var(--lk-radius-sm);
    background: transparent;
    color: var(--lk-side-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .sections button:hover {
    background: var(--lk-side-hover);
  }

  .sections button.current {
    background: var(--lk-side-selected);
    font-weight: 600;
  }

  .sections button:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus-side);
  }

  .panel {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-4);
  }

  h3 {
    margin: 0;
    font-size: var(--lk-fs-heading);
    font-weight: 600;
  }

  p {
    margin: 0;
  }

  .offline {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  /* Поводы ниже прокрутки: отказ виден и у нижнего переключателя. */
  .alert {
    position: sticky;
    /* Поле прокрутки LkModal: без сдвига над строкой видна полоска содержимого. */
    top: -4px;
    z-index: 1;
    padding: var(--lk-space-1) 0;
    background: var(--lk-surface);
    display: flex;
    align-items: center;
    gap: var(--lk-space-2);
    font-size: var(--lk-fs-caption);
    color: var(--lk-danger-text);
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
  }

  fieldset.dim {
    opacity: 0.45;
  }

  legend,
  .legend {
    padding: 0;
    margin-bottom: var(--lk-space-2);
    font-size: var(--lk-fs-body);
    font-weight: 600;
    color: var(--lk-text);
  }

  .legend {
    display: block;
  }

  .opt {
    display: flex;
    align-items: flex-start;
    gap: var(--lk-space-2);
    font-size: var(--lk-fs-body);
    cursor: pointer;
  }

  .opt input {
    margin: 3px 0 0;
    accent-color: var(--lk-accent);
  }

  .opt input:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 2px;
  }

  .opt-text {
    display: flex;
    flex-direction: column;
  }

  .hint,
  .note {
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }

  .note {
    color: var(--lk-text-3);
  }

  .sounds {
    max-width: 280px;
  }

  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--lk-space-4);
  }

  .linkbtn {
    height: 32px;
    padding: 0;
    white-space: nowrap;
    border: 0;
    background: transparent;
    color: var(--lk-accent-text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }

  .linkbtn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .linkbtn:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
    border-radius: var(--lk-radius-sm);
  }

  .cards {
    display: flex;
    gap: var(--lk-space-2);
    flex-wrap: wrap;
  }

  .card {
    display: inline-flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--lk-space-1);
    min-width: 96px;
    min-height: 48px;
    padding: var(--lk-space-2) var(--lk-space-3);
    border: 1px solid var(--lk-border);
    border-radius: var(--lk-radius-md);
    background: var(--lk-surface);
    color: var(--lk-text);
    font: inherit;
    cursor: pointer;
  }

  .card[aria-pressed='true'] {
    border-color: var(--lk-accent);
    box-shadow: 0 0 0 1px var(--lk-accent);
    font-weight: 600;
  }

  .card:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .card:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px var(--lk-focus);
  }

  .mark {
    display: inline-flex;
    color: var(--lk-accent);
  }
</style>
