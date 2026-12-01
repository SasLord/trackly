<script lang="ts">
  import { onMount } from 'svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Input from '@trackly/kit/components/Input.svelte';
  // Plan 28-12 (GAP-1): Select (нативный <select>) заменён на кастомный Dropdown
  // (flat + variant="select") — implicit-label pattern, как в CartridgeFormBody.svelte
  // (Phase 27-G1 precedent).
  import Dropdown from '@trackly/kit/components/Dropdown.svelte';
  import Checkbox from '@trackly/kit/components/Checkbox.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { apiCall } from '@trackly/transport/client';
  import type { ServerStatusDto } from '../../bindings';

  // NetworkSettingsDto — local type matching the backend DTO.
  // Not yet in bindings.ts (specta export pending regeneration).
  interface NetworkSettingsDto {
    enabled: boolean;
    host: string;
    port: number;
    cert_path: string;
    server_url: string | null;
    fingerprint: string | null;
    spki_fingerprint: string | null;
    desktop_lock_enabled: boolean;
    server_error: string | null;
  }

  // Settings state (loaded from backend).
  let settings = $state<NetworkSettingsDto>({
    enabled: false,
    host: '0.0.0.0',
    port: 8443,
    cert_path: '',
    server_url: null,
    fingerprint: null,
    spki_fingerprint: null,
    desktop_lock_enabled: false,
    server_error: null,
  });

  // GAP-1: опции для Dropdown (flat + variant="select") — «Bind-адрес».
  const HOST_OPTIONS = [
    { id: '0.0.0.0', label: '0.0.0.0 (все интерфейсы)' },
    { id: '127.0.0.1', label: '127.0.0.1 (только localhost)' },
  ];
  const hostLabel = $derived(HOST_OPTIONS.find((o) => o.id === settings.host)?.label ?? '');
  // Плоские опции без drill-in — onExpandGroup никогда реально не вызывается
  // (isGroupExpandable всегда false), но Dropdown требует типизированную
  // функцию, чтобы вывести TMember (иначе `() => []` выводит `never[]`).
  function noExpandHost(): { id: string; label: string }[] {
    return [];
  }

  let saving = $state(false);
  let toggling = $state(false);
  let lockToggling = $state(false);
  let serverRunning = $state(false);
  let serverUrl = $state<string | null>(null);
  let serverFingerprint = $state<string | null>(null);
  let serverSpki = $state<string | null>(null);
  let spkiCopied = $state(false);

  async function loadSettings() {
    try {
      const s = await apiCall<NetworkSettingsDto>('settings_get_network', {});
      settings = s;
      // If server is currently running, populate the running state.
      if (s.server_url) {
        serverRunning = true;
        serverUrl = s.server_url;
        serverFingerprint = s.fingerprint ?? null;
        serverSpki = s.spki_fingerprint ?? null;
      }
    } catch (e: unknown) {
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось загрузить настройки';
      pushToast('error', msg);
    }
  }

  onMount(() => {
    loadSettings();
  });

  async function saveSettings() {
    saving = true;
    try {
      await apiCall<void>('settings_set_network', {
        patch: {
          host: settings.host,
          port: settings.port,
          cert_path: settings.cert_path,
        },
      });
      pushToast('success', 'Настройки сохранены');
    } catch (e: unknown) {
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось сохранить настройки';
      pushToast('error', msg);
    } finally {
      saving = false;
    }
  }

  async function toggleServer(enable: boolean) {
    toggling = true;
    try {
      const status = await apiCall<ServerStatusDto>('server_toggle', { enable });
      serverRunning = status.running;
      serverUrl = status.url ?? null;
      serverFingerprint = status.fingerprint ?? null;
      serverSpki = status.spki_fingerprint ?? null;
      settings.server_error = null;
      if (enable && status.running) {
        pushToast('success', 'Сервер запущен');
      } else if (!enable) {
        pushToast('success', 'Сервер остановлен');
      }
    } catch (e: unknown) {
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : enable
            ? 'Не удалось запустить сервер'
            : 'Не удалось остановить сервер';
      pushToast('error', msg);
      // Причина неудачного старта сохранена на сервере — показать в блоке ниже.
      await loadSettings();
    } finally {
      toggling = false;
    }
  }

  // D-Desktop-02: toggle desktop lock setting.
  async function toggleDesktopLock(enabled: boolean) {
    lockToggling = true;
    try {
      await apiCall<void>('desktop_set_lock', { enabled });
      settings.desktop_lock_enabled = enabled;
      pushToast('success', enabled ? 'Вход в десктопе включён' : 'Вход в десктопе отключён');
    } catch (e: unknown) {
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось изменить настройку';
      pushToast('error', msg);
    } finally {
      lockToggling = false;
    }
  }

  // Format fingerprint with colons for readability.
  const formattedFingerprint = $derived(
    serverFingerprint ? serverFingerprint.replace(/(.{2})(?=.)/g, '$1:').toUpperCase() : null,
  );

  // SPKI-отпечаток для Link (D-06): пары через двоеточие, верхний регистр;
  // если значение уже с двоеточиями — не дублируем.
  const formattedSpki = $derived(
    serverSpki
      ? serverSpki.includes(':')
        ? serverSpki.toUpperCase()
        : serverSpki.replace(/(.{2})(?=.)/g, '$1:').toUpperCase()
      : null,
  );

  async function copySpki() {
    if (!formattedSpki) return;
    try {
      await navigator.clipboard.writeText(formattedSpki);
      spkiCopied = true;
      setTimeout(() => (spkiCopied = false), 2000);
    } catch {
      pushToast('error', 'Не удалось скопировать отпечаток');
    }
  }
</script>

<div class="network-settings">
  <!-- Section 1: Server mode -->
  <section class="settings-section">
    <h2 class="section-title">Серверный режим</h2>

    <div class="server-toggle-row">
      <span class="toggle-label">Сервер:</span>
      <div class="toggle-actions">
        {#if serverRunning}
          <span class="status-badge status-badge--running">Запущен</span>
          <Button variant="secondary" loading={toggling} onclick={() => toggleServer(false)}>
            Остановить сервер
          </Button>
        {:else}
          <span class="status-badge status-badge--stopped">Остановлен</span>
          <Button variant="primary" loading={toggling} onclick={() => toggleServer(true)}>
            Запустить сервер
          </Button>
        {/if}
      </div>
    </div>

    {#if !serverRunning && settings.server_error}
      <div class="server-error-block" role="alert">
        <span class="server-error-title">Сервер не запущен</span>
        <span class="server-error-text">{settings.server_error}</span>
      </div>
    {/if}

    {#if serverRunning && serverUrl}
      <div class="server-info-block">
        <div class="info-row">
          <span class="info-label">Адрес сервера:</span>
          <a href={serverUrl} target="_blank" rel="noopener noreferrer" class="server-link">
            {serverUrl}
          </a>
        </div>
        {#if formattedFingerprint}
          <div class="info-row">
            <span class="info-label">Отпечаток сертификата:</span>
            <code class="fingerprint">{formattedFingerprint}</code>
          </div>
        {/if}
        {#if formattedSpki}
          <div class="info-row">
            <span class="info-label">Отпечаток для Link (SPKI):</span>
            <code class="fingerprint">{formattedSpki}</code>
            <Button variant="secondary" size="sm" onclick={copySpki}>
              {spkiCopied ? 'Скопировано' : 'Скопировать отпечаток'}
            </Button>
          </div>
          <div class="spki-caption">
            Link сверяет этот отпечаток. Он не меняется при продлении сертификата — только при смене
            ключа.
          </div>
        {/if}
        <div class="info-instruction">
          Инструкция: откройте браузер → Дополнительно → Перейти на сайт (небезопасно)
        </div>
      </div>
    {/if}

    <div class="params-section">
      <h3 class="params-title">Параметры</h3>

      <div class="form-grid">
        <div class="form-field">
          <label class="form-label" for="net-port">Порт</label>
          <Input
            id="net-port"
            type="number"
            value={String(settings.port)}
            disabled={saving || serverRunning}
            oninput={(v) => (settings.port = Number(v) || 0)}
          />
        </div>

        <div class="form-field">
          <label class="form-label dropdown-label">
            <span class="label-text">Bind-адрес</span>
            <Dropdown
              variant="select"
              flat={true}
              value={hostLabel}
              placeholder="Выберите адрес"
              searchPlaceholder="Поиск"
              disabled={saving || serverRunning}
              loading={false}
              groups={HOST_OPTIONS}
              getGroupId={(o) => o.id}
              getGroupName={(o) => o.label}
              getGroupCount={() => 0}
              isGroupExpandable={() => false}
              isGroupSelected={(o) => o.id === settings.host}
              onExpandGroup={noExpandHost}
              getMemberId={(o) => o.id}
              getMemberName={(o) => o.label}
              onSearch={() => {}}
              onPickGroup={(o) => (settings.host = o.id)}
              onPickMember={() => {}}
            />
          </label>
        </div>

        <div class="form-field form-field--full">
          <label class="form-label" for="net-cert">Путь к сертификату (пусто = авто)</label>
          <Input
            id="net-cert"
            type="text"
            value={settings.cert_path}
            disabled={saving || serverRunning}
            placeholder="Оставьте пустым для самоподписанного сертификата"
            oninput={(v) => (settings.cert_path = v)}
          />
        </div>
      </div>

      <div class="save-row">
        <Button variant="primary" loading={saving} onclick={saveSettings} disabled={serverRunning}>
          Сохранить настройки
        </Button>
        {#if serverRunning}
          <span class="save-hint">Остановите сервер перед изменением настроек</span>
        {/if}
      </div>
    </div>
  </section>

  <!-- Section 2: Desktop security (D-Desktop-02 — mandatory) -->
  <section class="settings-section">
    <h2 class="section-title">Безопасность рабочего стола</h2>

    <div class="form-field">
      <Checkbox
        id="desktop-lock"
        checked={settings.desktop_lock_enabled}
        disabled={lockToggling}
        onchange={(checked) => toggleDesktopLock(checked)}
      >
        Требовать вход в десктопе
      </Checkbox>
      <p class="helper-text">
        Когда включено, при запуске приложения требуется ввод логина и пароля. Без этой настройки
        рабочее место всегда работает в режиме администратора.
      </p>
    </div>
  </section>
</div>

<style lang="scss">
  .network-settings {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xl);
    max-width: 640px;
  }

  .settings-section {
    background: var(--tr-surface);
    border: 1px solid var(--tr-border);
    border-radius: var(--tr-radius-md);
    padding: var(--tr-space-xl);
  }

  .section-title {
    margin: 0 0 var(--tr-space-md);
    font-size: var(--tr-font-size-h3);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-primary);
  }

  .server-toggle-row {
    display: flex;
    align-items: center;
    gap: var(--tr-space-md);
    margin-bottom: var(--tr-space-md);
    flex-wrap: wrap;
  }

  .toggle-label {
    font-size: var(--tr-font-size-body);
    font-weight: var(--tr-font-weight-medium);
    color: var(--tr-text-secondary);
  }

  .toggle-actions {
    display: flex;
    align-items: center;
    gap: var(--tr-space-xs);
  }

  .status-badge {
    display: inline-block;
    padding: 2px var(--tr-space-xs);
    border-radius: var(--tr-radius-xs);
    font-size: var(--tr-font-size-label);
    font-weight: var(--tr-font-weight-medium);

    &--running {
      background: color-mix(in srgb, var(--tr-success) 15%, transparent);
      color: var(--tr-success-text);
    }

    &--stopped {
      background: color-mix(in srgb, var(--tr-text-tertiary) 15%, transparent);
      color: var(--tr-text-tertiary);
    }
  }

  .server-error-block {
    background: color-mix(in srgb, var(--tr-danger) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--tr-danger) 30%, transparent);
    border-radius: var(--tr-radius-xs);
    padding: var(--tr-space-md);
    margin-bottom: var(--tr-space-md);
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
  }

  .server-error-title {
    font-size: var(--tr-font-size-label);
    font-weight: var(--tr-font-weight-medium);
    color: var(--tr-danger-text);
  }

  .server-error-text {
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
    word-break: break-word;
  }

  .server-info-block {
    background: color-mix(in srgb, var(--tr-accent) 6%, transparent);
    border: 1px solid color-mix(in srgb, var(--tr-accent) 25%, transparent);
    border-radius: var(--tr-radius-xs);
    padding: var(--tr-space-md);
    margin-bottom: var(--tr-space-md);
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
  }

  .info-row {
    display: flex;
    align-items: flex-start;
    gap: var(--tr-space-xs);
    flex-wrap: wrap;
  }

  .info-label {
    font-size: var(--tr-font-size-label);
    font-weight: var(--tr-font-weight-medium);
    color: var(--tr-text-secondary);
    white-space: nowrap;
  }

  .server-link {
    font-size: var(--tr-font-size-body);
    color: var(--tr-accent);
    text-decoration: none;

    &:hover {
      text-decoration: underline;
    }
  }

  .fingerprint {
    font-family: monospace;
    font-size: var(--tr-font-size-label);
    color: var(--tr-text-primary);
    word-break: break-all;
  }

  .spki-caption {
    font-size: var(--tr-font-size-label);
    color: var(--tr-text-secondary);
  }

  .info-instruction {
    font-size: var(--tr-font-size-label);
    color: var(--tr-text-secondary);
    font-style: italic;
  }

  .params-section {
    border-top: 1px solid var(--tr-border);
    padding-top: var(--tr-space-md);
    margin-top: var(--tr-space-md);
  }

  .params-title {
    margin: 0 0 var(--tr-space-md);
    font-size: var(--tr-font-size-body);
    font-weight: var(--tr-font-weight-medium);
    color: var(--tr-text-secondary);
  }

  .form-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--tr-space-md);
    margin-bottom: var(--tr-space-md);
  }

  .form-field {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);

    &--full {
      grid-column: 1 / -1;
    }
  }

  .form-label {
    font-size: var(--tr-font-size-label);
    font-weight: var(--tr-font-weight-medium);
    color: var(--tr-text-secondary);
  }

  // Plan 28-12 (GAP-1): Dropdown не принимает `id`, поэтому подпись оборачивает
  // поле (implicit label) вместо `for`/`id` association.
  .dropdown-label {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
  }

  .save-row {
    display: flex;
    align-items: center;
    gap: var(--tr-space-xs);
    flex-wrap: wrap;
  }

  .save-hint {
    font-size: var(--tr-font-size-label);
    color: var(--tr-text-tertiary);
  }

  .helper-text {
    margin: var(--tr-space-2xs) 0 0;
    font-size: var(--tr-font-size-label);
    color: var(--tr-text-tertiary);
    line-height: 1.5;
  }
</style>
