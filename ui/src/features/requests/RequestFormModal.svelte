<script lang="ts">
  // Plan 06-05: модалка создания заявки.
  // Тип-переключатель: «Замена картриджа» | «Свободная форма».
  // По паттерну CartridgeFormModal.svelte.
  // D-Req-Form-01: сотрудник не выбирает модель картриджа (только принтер).
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  // Plan 28-11 (GAP-1): Select (нативный select) заменён на кастомный
  // Dropdown (flat + variant="select") — см. CartridgeFormBody.svelte
  // (Phase 27-G1) для канонического паттерна. GroupedPrinterSelect (принтер)
  // остаётся нетронутым — вне области GAP-1's 7-site list.
  import Dropdown from '@trackly/kit/components/Dropdown.svelte';
  import GroupedPrinterSelect from '$lib/components/GroupedPrinterSelect.svelte';
  import Textarea from '@trackly/kit/components/Textarea.svelte';
  import Badge from '@trackly/kit/components/Badge.svelte';
  import { tick } from 'svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { parseAppError } from '@trackly/transport/errors';
  import { newClientId, sendWithRetry } from '@trackly/transport/sendWithRetry';
  import { requests, repairs } from '@trackly/requests/api';
  import { createRequestIdIssuer, requestSignature } from '@trackly/requests/requestIdPolicy';
  import type { RequestCategoryDto, RequestPrinterOptionDto } from '../../bindings-phase6';
  import type { RepairDeviceOptionDto } from '../../bindings';

  interface Props {
    open: boolean;
    onClose: () => void;
    // Минимум, нужный странице: id и статус созданной заявки (repairs.create и
    // requests.create возвращают разные генерированные RequestDto).
    // joined: ремонт присоединил к уже открытой заявке (D-11/D-13).
    onSuccess: (request: { id: number; status: string; joined?: boolean }) => void;
    // D-12: предзаполнение из строки списка «Устройства». Тип и устройство остаются изменяемыми.
    prefill?: { type: 'repair' | 'cartridge_replace'; deviceId: number };
  }

  const { open, onClose, onSuccess, prefill }: Props = $props();

  type RequestType = 'cartridge_replace' | 'repair' | 'free_form';

  // Form state
  let requestType = $state<RequestType>('cartridge_replace');
  let printerDeviceId = $state<number | null>(null);
  let description = $state('');
  let categoryId = $state<number | null>(null);
  let submitting = $state(false);

  // Validation errors
  let printerError = $state('');
  let descError = $state('');

  // Раздел «Ремонт» (REP-01, D-20): устройство из repairs.deviceOptions().
  // OTHER_DEVICE_KEY — вариант «Другое» (заявка без устройства, D-24).
  const OTHER_DEVICE_KEY = 'other';
  let repairDevices = $state<RepairDeviceOptionDto[]>([]);
  let repairDevicesLoading = $state(false);
  // null — ничего не выбрано; OTHER_DEVICE_KEY — «Другое»; иначе id устройства строкой.
  let repairChoice = $state<string | null>(null);
  let repairQuery = $state('');
  let repairDeviceError = $state('');
  let repairDescError = $state('');

  interface RepairPickOption {
    id: string;
    label: string;
    sub?: string;
    meta?: string;
    section?: string;
  }

  const repairOptions = $derived.by<RepairPickOption[]>(() => {
    const q = repairQuery.trim().toLowerCase();
    const matched = repairDevices.filter(
      (d) =>
        !q ||
        d.name.toLowerCase().includes(q) ||
        (d.inventoryNo ?? '').toLowerCase().includes(q) ||
        d.typeName.toLowerCase().includes(q),
    );
    const sorted = [...matched].sort(
      (a, b) => a.typeName.localeCompare(b.typeName, 'ru') || a.name.localeCompare(b.name, 'ru'),
    );
    return [
      ...sorted.map((d) => ({
        id: String(d.id),
        label: d.name,
        sub: d.inventoryNo ?? undefined,
        meta: d.inRepair ? 'уже в ремонте' : undefined,
        section: d.typeName,
      })),
      { id: OTHER_DEVICE_KEY, label: 'Другое' },
    ];
  });
  const selectedRepairDevice = $derived(
    repairChoice !== null && repairChoice !== OTHER_DEVICE_KEY
      ? (repairDevices.find((d) => String(d.id) === repairChoice) ?? null)
      : null,
  );
  const selectedRepairLabel = $derived(
    repairChoice === OTHER_DEVICE_KEY ? 'Другое' : (selectedRepairDevice?.name ?? ''),
  );
  // D-20: выбранное устройство уже в ремонте → отправка присоединяет к общей заявке.
  const joining = $derived(selectedRepairDevice?.inRepair === true);
  function noExpandRepair(): RepairPickOption[] {
    return [];
  }

  // Available printers list — minimal {id,name,location} DTO from the
  // CreateRequest-gated request_printer_options endpoint (D-PRN-01). This
  // replaced the closed devices listing call for printers (Phase 10 BFLA fix
  // emptied this list for Employee since ReadData/ReadPrinters got gated).
  let availablePrinters = $state<RequestPrinterOptionDto[]>([]);
  let printersLoading = $state(false);
  let printersLoaded = $state(false);

  // Category list — loaded from the server {id, name} endpoint (D-CAT-01).
  // No more hardcoded array — request_categories rows can change without a
  // frontend redeploy.
  let categories = $state<RequestCategoryDto[]>([]);
  let categoriesLoading = $state(false);

  // Plan 28-11 (GAP-1): опции для Dropdown (flat + variant="select") — «Категория».
  // NONE_CATEGORY_ID — строковый sentinel для "Без категории" (getGroupId
  // возвращает string | number, null нельзя закодировать напрямую).
  const NONE_CATEGORY_ID = 'none';
  const categoryOptions = $derived([
    { id: NONE_CATEGORY_ID, label: 'Без категории' },
    ...categories.map((c) => ({ id: String(c.id), label: c.name })),
  ]);
  const selectedCategoryKey = $derived(categoryId !== null ? String(categoryId) : NONE_CATEGORY_ID);
  const selectedCategoryLabel = $derived(
    categoryOptions.find((o) => o.id === selectedCategoryKey)?.label ?? '',
  );
  // Плоские опции без drill-in — onExpandGroup никогда реально не вызывается
  // (isGroupExpandable всегда false), но Dropdown требует типизированную
  // функцию, чтобы вывести TMember (иначе `() => []` выводит `never[]`).
  function noExpandCategory(): { id: string; label: string }[] {
    return [];
  }

  // Form instance counter — resets form on each open.
  let openInstanceCounter = $state(0);
  let _wasOpen = $state(false);
  // Поколение загрузки списка устройств ремонта: ответ прошлого открытия формы
  // не должен перезаписать свежий список (R2-3). Не $state: в разметке не участвует.
  let repairLoadGen = 0;
  // D-11/D-12 (уточнение WR-02): id держится, пока тело заявки не менялось (повтор после
  // потери ответа не создаёт дубль); правка формы после сбоя выпускает новый id. Передаётся
  // ссылка на newClientId, а не вызов; в handleSubmit id не генерируется.
  const idIssuer = createRequestIdIssuer(newClientId);

  $effect(() => {
    const isOpen = open;
    if (isOpen && !_wasOpen) {
      openInstanceCounter += 1;
      // Reset form state on open.
      idIssuer.reset();
      requestType = 'cartridge_replace';
      printerDeviceId = null;
      description = '';
      categoryId = null;
      printerError = '';
      printersLoaded = false;
      descError = '';
      repairChoice = null;
      // R2-3: список устройств ремонта перечитывается при каждом открытии.
      repairDevices = [];
      repairDevicesLoading = false;
      repairLoadGen += 1;
      repairQuery = '';
      repairDeviceError = '';
      repairDescError = '';
      // Load printers + categories list.
      const printersDone = loadPrinters();
      loadCategories();
      // D-12: предзаполнение СТРОГО после сброса (иначе сброс его затрёт).
      const pf = prefill;
      if (pf) {
        const instance = openInstanceCounter;
        requestType = pf.type;
        if (pf.type === 'repair') {
          void applyRepairPrefill(pf.deviceId, instance);
        } else {
          void applyPrinterPrefill(pf.deviceId, printersDone, instance);
        }
        void focusDescription(pf.type);
      }
    }
    _wasOpen = isOpen;
  });

  // Подстановка выбранного устройства — только если оно есть в списке, который отдал
  // сервер (область сотрудника); иначе поле пустое и действует штатная ошибка формы.
  async function applyRepairPrefill(deviceId: number, instance: number) {
    const fresh = await loadRepairDevices();
    if (!fresh || instance !== openInstanceCounter || repairChoice !== null) return;
    if (repairDevices.some((d) => d.id === deviceId)) repairChoice = String(deviceId);
  }

  async function applyPrinterPrefill(
    deviceId: number,
    printersDone: Promise<void>,
    instance: number,
  ) {
    await printersDone;
    if (instance !== openInstanceCounter || printerDeviceId !== null) return;
    if (availablePrinters.some((p) => p.id === deviceId)) printerDeviceId = deviceId;
  }

  // В режиме prefill фокус — в поле описания.
  async function focusDescription(type: 'repair' | 'cartridge_replace') {
    await tick();
    document.getElementById(type === 'repair' ? 'req-repair-desc' : 'req-comment')?.focus();
  }

  async function loadPrinters() {
    // D-PRN-01: minimal {id,name,location} list from the CreateRequest-gated
    // endpoint — every role (incl. Employee) can call this, unlike the
    // closed devices listing call which needs ReadData/ReadPrinters.
    printersLoading = true;
    try {
      availablePrinters = await requests.printerOptions();
      printersLoaded = true;
    } catch {
      // Non-fatal — printers list stays empty.
    } finally {
      printersLoading = false;
    }
  }

  // true — ответ актуален (не вытеснен более новой загрузкой) и список записан.
  async function loadRepairDevices(): Promise<boolean> {
    const gen = ++repairLoadGen;
    repairDevicesLoading = true;
    try {
      const list = await repairs.deviceOptions();
      if (gen === repairLoadGen) repairDevices = list;
    } catch {
      // Non-fatal — список устройств остаётся пустым, доступно «Другое».
    } finally {
      if (gen === repairLoadGen) repairDevicesLoading = false;
    }
    return gen === repairLoadGen;
  }

  async function loadCategories() {
    // D-CAT-01: server-driven {id, name} list — no hardcoded array.
    categoriesLoading = true;
    try {
      categories = await requests.listCategories();
    } catch {
      // Non-fatal — categories list stays empty.
    } finally {
      categoriesLoading = false;
    }
  }

  function validate(): boolean {
    let valid = true;
    printerError = '';
    descError = '';
    repairDeviceError = '';
    repairDescError = '';

    if (requestType === 'repair') {
      if (repairChoice === null) {
        repairDeviceError = 'Выберите устройство.';
        valid = false;
      }
      if (!description.trim()) {
        repairDescError = 'Опишите неисправность.';
        valid = false;
      }
      return valid;
    }

    if (requestType === 'cartridge_replace') {
      if (printerDeviceId === null) {
        printerError = 'Выберите принтер';
        valid = false;
      }
    } else {
      if (!description.trim()) {
        descError = 'Опишите вашу заявку';
        valid = false;
      }
    }
    return valid;
  }

  // D-WS-01 / Pitfall 4: ask for Notification permission only off the back of
  // a genuine user gesture (submitting a request) — never on page load/mount.
  // 'default' = user has neither granted nor denied yet; asking again after
  // 'denied' would be a no-op browsers ignore, and asking when already
  // 'granted' is pointless — so this only fires once, the first time.
  function maybeRequestNotifyPermission() {
    if (
      'Notification' in window &&
      window.isSecureContext &&
      Notification.permission === 'default'
    ) {
      void Notification.requestPermission();
    }
  }

  function selectType(t: RequestType) {
    requestType = t;
    printerError = '';
    descError = '';
    repairDeviceError = '';
    repairDescError = '';
    if (t === 'repair' && repairDevices.length === 0 && !repairDevicesLoading) {
      void loadRepairDevices();
    }
  }

  async function handleSubmit() {
    if (submitting) return;
    if (!validate()) return;

    submitting = true;
    try {
      if (requestType === 'repair') {
        const res = await repairs.create({
          deviceId: selectedRepairDevice ? selectedRepairDevice.id : null,
          description: description.trim(),
        });
        // D-13: в режиме prefill единственный тост показывает страница (со ссылкой).
        if (!prefill) {
          pushToast(
            'success',
            res.joined ? 'Вы присоединились к заявке на ремонт' : 'Заявка отправлена',
          );
        }
        maybeRequestNotifyPermission();
        onSuccess({ ...res.request, joined: res.joined });
        onClose();
        return;
      }
      const attemptId = idIssuer.idFor(
        requestSignature(requestType, printerDeviceId, categoryId, description),
      );
      const created = await sendWithRetry(() =>
        requests.create({
          requestType,
          printerDeviceId: requestType === 'cartridge_replace' ? printerDeviceId : null,
          cartridgeModelId: null,
          categoryId: requestType === 'free_form' ? categoryId : null,
          description: description.trim() || null,
          clientRequestId: attemptId,
        }),
      );
      if (!prefill) pushToast('success', 'Заявка отправлена');
      maybeRequestNotifyPermission();
      onSuccess(created);
      onClose();
    } catch (e: unknown) {
      // D-41: принтер вне области сотрудника (устаревший список, гонка) —
      // понятное пояснение у поля; список обновляем. Общий тост 403 даёт client.ts.
      if (
        requestType === 'cartridge_replace' &&
        ['FORBIDDEN', 'Forbidden'].includes(parseAppError(e).code)
      ) {
        printerError = 'Этот принтер недоступен: он не связан с вашей группой. Выберите другой.';
        printerDeviceId = null;
        void loadPrinters();
        return;
      }
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось создать заявку. Повторите попытку.';
      pushToast('error', msg);
    } finally {
      submitting = false;
    }
  }
</script>

<Modal {open} title="Новая заявка" size="md" {onClose}>
  {#key openInstanceCounter}
    <form
      class="form"
      onsubmit={(e) => {
        e.preventDefault();
        handleSubmit();
      }}
    >
      <!-- Тип-переключатель -->
      <div class="field">
        <span class="label" id="req-type-label">Тип заявки</span>
        <div class="type-toggle" role="group" aria-labelledby="req-type-label">
          <button
            type="button"
            class="type-btn"
            class:active={requestType === 'cartridge_replace'}
            onclick={() => selectType('cartridge_replace')}
            aria-pressed={requestType === 'cartridge_replace'}
          >
            Замена картриджа
          </button>
          <button
            type="button"
            class="type-btn"
            class:active={requestType === 'repair'}
            onclick={() => selectType('repair')}
            aria-pressed={requestType === 'repair'}
          >
            Ремонт
          </button>
          <button
            type="button"
            class="type-btn"
            class:active={requestType === 'free_form'}
            onclick={() => selectType('free_form')}
            aria-pressed={requestType === 'free_form'}
          >
            Свободная форма
          </button>
        </div>
      </div>

      {#if requestType === 'cartridge_replace'}
        <!-- Принтер (обязательно) -->
        <div class="field">
          <label class="label" for="req-printer">Принтер</label>
          <GroupedPrinterSelect
            options={availablePrinters}
            value={printerDeviceId !== null ? String(printerDeviceId) : ''}
            id="req-printer"
            invalid={!!printerError}
            onchange={(v) => {
              printerDeviceId = v ? parseInt(v, 10) : null;
              printerError = '';
            }}
          />
          {#if printerError}
            <span class="field-error">{printerError}</span>
          {/if}
          {#if printersLoading && availablePrinters.length === 0}
            <span class="field-hint">Загрузка принтеров…</span>
          {/if}
          {#if printersLoaded && availablePrinters.length === 0}
            <span class="field-hint"
              >Нет доступных принтеров: принтер должен быть связан с вашей группой. Обратитесь к
              Специалисту.</span
            >
          {/if}
        </div>

        <!-- Комментарий (опционально) -->
        <div class="field">
          <label class="label" for="req-comment">Комментарий</label>
          <Textarea
            value={description}
            placeholder="Опишите проблему (необязательно)"
            id="req-comment"
            oninput={(v) => (description = v)}
          />
        </div>
      {:else if requestType === 'repair'}
        <!-- Устройство (обязательно; «Другое» — допустимый выбор) -->
        <div class="field">
          <label class="label dropdown-label">
            <span class="label-text">Устройство</span>
            <Dropdown
              variant="select"
              flat={true}
              value={selectedRepairLabel}
              placeholder="Выберите устройство"
              searchPlaceholder="Название или инв. номер"
              invalid={!!repairDeviceError}
              loading={repairDevicesLoading}
              groups={repairOptions}
              getGroupId={(o) => o.id}
              getGroupName={(o) => o.label}
              getGroupSub={(o) => o.sub}
              getGroupMeta={(o) => o.meta}
              getGroupSection={(o) => o.section}
              getGroupCount={() => 0}
              isGroupExpandable={() => false}
              isGroupSelected={(o) => o.id === repairChoice}
              onExpandGroup={noExpandRepair}
              getMemberId={(o) => o.id}
              getMemberName={(o) => o.label}
              onSearch={(q) => (repairQuery = q)}
              onPickGroup={(o) => {
                repairChoice = o.id;
                repairDeviceError = '';
                repairQuery = '';
              }}
              onPickMember={() => {}}
            />
          </label>
          {#if repairDeviceError}
            <span class="field-error" role="alert">{repairDeviceError}</span>
          {/if}
          {#if joining}
            <span class="field-hint join-hint">
              <Badge variant="warning" size="sm">уже в ремонте</Badge>
              По этому устройству уже есть заявка на ремонт. Ваше описание добавится в неё, и вы будете
              видеть её у себя.
            </span>
          {/if}
        </div>

        <!-- Описание неисправности (обязательно) -->
        <div class="field">
          <label class="label" for="req-repair-desc">Описание неисправности</label>
          <Textarea
            value={description}
            placeholder="Что случилось с устройством"
            id="req-repair-desc"
            rows={4}
            invalid={!!repairDescError}
            oninput={(v) => {
              description = v;
              repairDescError = '';
            }}
          />
          {#if repairDescError}
            <span class="field-error" role="alert">{repairDescError}</span>
          {/if}
        </div>
      {:else}
        <!-- Категория (опционально) -->
        <div class="field">
          <label class="label dropdown-label">
            <span class="label-text">Категория</span>
            <Dropdown
              variant="select"
              flat={true}
              value={selectedCategoryLabel}
              placeholder="Без категории"
              searchPlaceholder="Поиск категории"
              loading={false}
              groups={categoryOptions}
              getGroupId={(o) => o.id}
              getGroupName={(o) => o.label}
              getGroupCount={() => 0}
              isGroupExpandable={() => false}
              isGroupSelected={(o) => o.id === selectedCategoryKey}
              onExpandGroup={noExpandCategory}
              getMemberId={(o) => o.id}
              getMemberName={(o) => o.label}
              onSearch={() => {}}
              onPickGroup={(o) => {
                categoryId = o.id === NONE_CATEGORY_ID ? null : parseInt(o.id, 10);
              }}
              onPickMember={() => {}}
            />
          </label>
          {#if categoriesLoading && categories.length === 0}
            <span class="field-hint">Загрузка категорий…</span>
          {/if}
        </div>

        <!-- Описание (обязательно) -->
        <div class="field">
          <label class="label" for="req-desc">Описание</label>
          <Textarea
            value={description}
            placeholder="Опишите вашу заявку"
            id="req-desc"
            invalid={!!descError}
            oninput={(v) => {
              description = v;
              descError = '';
            }}
          />
          {#if descError}
            <span class="field-error">{descError}</span>
          {/if}
        </div>
      {/if}
    </form>
  {/key}

  {#snippet footer()}
    <Button variant="secondary" onclick={onClose}>Отмена</Button>
    <Button variant="primary" loading={submitting} onclick={handleSubmit}>
      {requestType === 'repair'
        ? joining
          ? 'Присоединиться к заявке'
          : 'Создать заявку'
        : 'Отправить заявку'}
    </Button>
  {/snippet}
</Modal>

<style lang="scss">
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-md);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
  }

  .label {
    font-size: var(--tr-font-size-label);
    color: var(--tr-text-secondary);
    font-weight: var(--tr-font-weight-regular);
  }

  // Plan 28-11 (GAP-1): Dropdown не принимает `id`, поэтому подпись оборачивает
  // поле (implicit label) вместо `for`/`id` association — сохраняет вертикальный
  // макет «подпись сверху, поле снизу», как у остальных .field (CartridgeFormBody
  // precedent, Phase 27-G1).
  .dropdown-label {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
  }

  .type-toggle {
    display: flex;
    gap: 0;
    border: 1px solid var(--tr-border);
    border-radius: var(--tr-radius-xs);
    overflow: hidden;
  }

  .type-btn {
    flex: 1;
    padding: var(--tr-space-2xs) var(--tr-space-md);
    background: transparent;
    color: var(--tr-text-primary);
    border: none;
    font-family: var(--tr-font-family);
    font-size: var(--tr-font-size-body);
    font-weight: var(--tr-font-weight-regular);
    cursor: pointer;
    height: 36px;
    transition: background 0.1s;

    &:not(:last-child) {
      border-right: 1px solid var(--tr-border);
    }

    &:hover {
      background: var(--tr-surface-sunken);
    }

    &:focus-visible {
      outline: none;
      box-shadow: inset 0 0 0 2px var(--tr-accent);
    }

    &.active {
      background: color-mix(in srgb, var(--tr-accent) 12%, transparent);
      color: var(--tr-text-primary);
      font-weight: var(--tr-font-weight-semibold);
    }
  }

  .field-hint {
    font-size: var(--tr-font-size-label);
    color: var(--tr-text-tertiary);
  }

  .field-error {
    font-size: var(--tr-font-size-label);
    color: var(--tr-danger-text);
  }

  .join-hint {
    color: var(--tr-text-secondary);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--tr-space-2xs);
  }
</style>
