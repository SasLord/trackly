<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { AVATAR_TEXTS } from '@trackly/chat/avatar/texts';
  import Button from '@trackly/kit/components/Button.svelte';
  import Checkbox from '@trackly/kit/components/Checkbox.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { apiCall } from '@trackly/transport/client';
  import { onWsEvent, onWsResync } from '@trackly/transport/ws';
  import type { AvatarSettingsDto } from '../../bindings';

  // Переключатель D-05 (UI-SPEC §7). Право из стора аватарок сюда не годится: у Администратора
  // оно есть всегда, поэтому значение читается отдельной командой.
  const T = AVATAR_TEXTS.settings;
  const INPUT_ID = 'avatar-user-change';

  /** null - значение не прочитано: переключатель неактивен. */
  let allowed = $state<boolean | null>(null);
  let failed = $state(false);
  let saving = $state(false);
  /** Ответ, который обогнали щелчок или новое чтение, не применяется. */
  let turn = 0;

  async function load(): Promise<void> {
    const mine = ++turn;
    failed = false;
    try {
      const dto = await apiCall<AvatarSettingsDto>('settings_get_avatars');
      if (mine === turn) allowed = dto.userChangeAllowed;
    } catch {
      if (mine !== turn) return;
      allowed = null;
      failed = true;
      pushToast('error', 'Не удалось получить настройку фото.');
    }
  }

  async function save(next: boolean): Promise<void> {
    const before = allowed;
    const mine = ++turn;
    allowed = next;
    saving = true;
    try {
      await apiCall<void>('settings_set_avatars', { allowed: next });
    } catch {
      if (mine === turn) allowed = before;
      pushToast('error', T.saveError);
    } finally {
      saving = false;
      // Неактивный переключатель теряет фокус.
      await tick();
      if (document.activeElement === document.body) document.getElementById(INPUT_ID)?.focus();
    }
  }

  onMount(() => {
    void load();
    const offEvent = onWsEvent((e) => {
      if (e.type === 'avatar_policy_changed') void load();
    });
    const offResync = onWsResync(() => void load());
    return () => {
      turn++;
      offEvent();
      offResync();
    };
  });
</script>

<section class="settings-section" aria-labelledby="avatar-settings-title">
  <h2 id="avatar-settings-title" class="section-title">Фото пользователей</h2>
  <div class="field">
    <Checkbox
      id={INPUT_ID}
      checked={allowed ?? false}
      disabled={allowed === null || saving}
      onchange={(next) => void save(next)}
    >
      {T.allow}
    </Checkbox>
    <p class="helper-text">{T.allowHint}</p>
    {#if failed}
      <div>
        <Button variant="secondary" size="sm" onclick={() => void load()}>
          {AVATAR_TEXTS.buttons.retry}
        </Button>
      </div>
    {/if}
  </div>
</section>

<style lang="scss">
  .settings-section {
    background: var(--tr-surface);
    border: 1px solid var(--tr-border);
    border-radius: var(--tr-radius-md);
    padding: var(--tr-space-xl);
    max-width: 640px;
  }

  .section-title {
    margin: 0 0 var(--tr-space-md);
    font-size: var(--tr-font-size-h3);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-primary);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-xs);
  }

  .helper-text {
    margin: 0;
    font-size: var(--tr-font-size-caption);
    line-height: 16px;
    color: var(--tr-text-secondary);
  }
</style>
