<script module lang="ts">
  /** Тримит и удаляет пробелы и переводы строк внутри (UI-SPEC §6.3 п.3). */
  export function normalizeCode(raw: string): string {
    return raw.replace(/\s+/g, '');
  }
</script>

<script lang="ts">
  // UI-SPEC §6.3 (D-03): первая настройка по коду приглашения.
  // Кнопки принятия отпечатка и ручного ввода отпечатка нет: пин берётся только из кода.
  import ServiceCard from './ServiceCard.svelte';
  import Field from './Field.svelte';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import AdminPinBlock from './AdminPinBlock.svelte';
  import { submitInvite, quit } from '../lib/linkApi';

  interface PinDetails {
    server: string;
    expected: string;
    got: string;
  }

  interface Props {
    showQuit?: boolean;
    /** Сведения для администратора, если ядро их передало при несовпадении отпечатка. */
    pinDetails?: PinDetails | null;
  }

  const { showQuit = false, pinDetails = null }: Props = $props();

  let code = $state('');
  let loading = $state(false);
  let fieldError = $state<string | null>(null);
  let pinFailed = $state(false);

  async function submit() {
    fieldError = null;
    pinFailed = false;
    const value = normalizeCode(code);
    if (!value) {
      fieldError = 'Введите код приглашения';
      return;
    }
    loading = true;
    try {
      await submitInvite(value);
      // успех без тоста: ядро переведёт состояние по автомату
    } catch (e) {
      const err = e as { code: string; message: string };
      if (err.code === 'pin_mismatch') {
        pinFailed = true;
      } else {
        fieldError = err.message;
      }
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    document.getElementById('invite-code')?.focus();
  });
</script>

<ServiceCard>
  <h1 class="title" tabindex="-1">Подключение к Trackly</h1>
  <p class="lead">
    Введите код приглашения. Его выдаёт администратор Trackly. Код нужен один раз — для подключения
    этого компьютера.
  </p>
  <form
    class="form"
    onsubmit={(e) => {
      e.preventDefault();
      submit();
    }}
  >
    <Field
      id="invite-code"
      label="Код приглашения"
      error={fieldError}
      hint="Вставьте код целиком — так, как его прислал администратор."
      bind:value={code}
      disabled={loading}
      mono
      autocomplete="off"
      spellcheck={false}
    />

    {#if pinFailed}
      <LkCallout tone="danger">
        Сервер не прошёл проверку подлинности. Ничего не сохранено. Обратитесь к администратору.
      </LkCallout>
      {#if pinDetails}
        <AdminPinBlock {...pinDetails} />
      {/if}
    {/if}

    <LkButton type="submit" variant="primary" {loading}>Подключить</LkButton>
  </form>
  {#if showQuit}
    <div class="quit">
      <LkButton variant="link" onclick={() => quit().catch(() => {})}>Закрыть Link</LkButton>
    </div>
  {/if}
</ServiceCard>

<style lang="scss">
  .title {
    margin: 0 0 var(--lk-space-5);
    font-size: var(--lk-fs-heading);
    font-weight: 600;
    color: var(--lk-text);
    text-align: center;
  }

  .lead {
    margin: 0 0 var(--lk-space-4);
    font-size: var(--lk-fs-body);
    color: var(--lk-text-2);
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-4);
  }

  .quit {
    display: flex;
    justify-content: center;
    margin-top: var(--lk-space-4);
  }
</style>
