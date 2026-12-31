<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { showChatToast } from '@trackly/chat/toast.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkCallout from '@trackly/link-design/LkCallout.svelte';
  import LkCombobox from '@trackly/link-design/LkCombobox.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkSegment from '@trackly/link-design/LkSegment.svelte';
  import LkTextarea from '@trackly/link-design/LkTextarea.svelte';
  import { repairs, requests } from '@trackly/requests/api';
  import {
    FORM_TEXTS,
    joinsOpenRepair,
    OTHER_DEVICE_KEY,
    repairOptions,
    submitLabel,
    validateRequestForm,
    type RequestFormErrors,
    type RequestFormField,
    type RequestFormState,
    type RequestFormType,
  } from '@trackly/requests/form/requestForm';
  import { createSubmitter } from '@trackly/requests/form/submitRequest';
  import { requestTypeLabel } from '@trackly/requests/labels';
  import { linkStore } from '../../lib/linkState';
  import { linkUserId } from '../../lib/linkUser.svelte';
  import { currentTab } from '../../lib/requestsNav.svelte';

  // Окно «Новая заявка» (Фаза 57, D-05, D-25, UI-SPEC §4). Живёт, пока открыто: каждое открытие
  // начинается с пустой формы. Поля, проверки и тексты общие с Trackly.
  let {
    shelved = false,
    onclose,
    ondone,
  }: {
    /** Окно убрано с экрана вместе с введённым: человек ушёл в другую заявку из уведомления. */
    shelved?: boolean;
    onclose: () => void;
    /** `late` - ответ пришёл, когда окна на экране уже не было; `shelved` - оно ещё отложено. */
    ondone: (result: { id: number; joined: boolean; late: boolean; shelved: boolean }) => void;
  } = $props();

  const TYPES = (['cartridge_replace', 'repair', 'free_form'] as const).map((value) => ({
    value,
    label: requestTypeLabel(value),
  }));
  const NO_CATEGORY = 0;
  const NO_PLACE = 'Без места';
  const LIST_FAILED = 'Не удалось загрузить список.';
  const NOT_SENT = 'Заявка не отправлена';
  const OFFLINE = 'Нет связи с сервером. Введённое сохранится, пока окно открыто.';
  const IDS: Record<RequestFormField | 'category' | 'submit', string> = {
    printer: 'request-new-printer',
    device: 'request-new-device',
    category: 'request-new-category',
    description: 'request-new-description',
    submit: 'request-new-submit',
  };

  /** Список с сервера: действует ответ только на последний запрос. */
  function remoteList<T>(read: () => Promise<T[]>) {
    const list = $state({ items: [] as T[], asked: false, loading: false, error: false });
    let last = 0;
    async function load(): Promise<void> {
      const mine = ++last;
      Object.assign(list, { items: [], asked: true, loading: true, error: false });
      try {
        const items = await read();
        if (mine !== last) return;
        list.items = items;
      } catch {
        if (mine !== last) return;
        list.error = true;
      }
      list.loading = false;
    }
    return { list, load };
  }

  const printers = remoteList(requests.printerOptions);
  const devices = remoteList(repairs.deviceOptions);
  const categories = remoteList(requests.listCategories);
  const LISTS = { cartridge_replace: printers, repair: devices, free_form: categories };

  let requestType = $state<RequestFormType>('cartridge_replace');
  let printerDeviceId = $state<number | null>(null);
  let repairChoice = $state<string | null>(null);
  let categoryId = $state<number | null>(null);
  let description = $state('');
  let errors = $state<RequestFormErrors>({});
  /** Отправка не удалась, и дело не в поле. */
  let failed = $state('');
  let sending = $state(false);

  const form = $derived<RequestFormState>({
    requestType,
    printerDeviceId,
    repairChoice,
    categoryId,
    description,
  });
  const offline = $derived($linkStore.state.kind === 'offline');
  /** Уведомление над окном может увести на другую вкладку: введённое ждёт возвращения. */
  const visible = $derived(currentTab() === 'requests' && !shelved);
  const joining = $derived(joinsOpenRepair(form, devices.list.items));

  interface Option<T> {
    value: T;
    label: string;
    hint?: string;
    badge?: string;
  }

  function grouped<R, T>(rows: readonly R[], labelOf: (r: R) => string, toOption: (r: R) => T) {
    const groups: { label: string; options: T[] }[] = [];
    for (const r of rows) {
      const label = labelOf(r);
      const known = groups.find((g) => g.label === label);
      if (known) known.options.push(toOption(r));
      else groups.push({ label, options: [toOption(r)] });
    }
    return groups;
  }

  // Порядок мест и принтеров - серверный (DSN-08).
  const printerGroups = $derived.by(() => {
    const all = printers.list.items;
    const option = (p: (typeof all)[number]): Option<number> => ({ value: p.id, label: p.name });
    const placed = grouped(
      all.filter((p) => p.place),
      (p) => p.place ?? '',
      option,
    );
    const rest = all.filter((p) => !p.place).map(option);
    return rest.length > 0 ? [...placed, { label: NO_PLACE, options: rest }] : placed;
  });
  const deviceGroups = $derived(
    grouped(
      repairOptions(devices.list.items).filter((o) => o.id !== OTHER_DEVICE_KEY),
      (o) => o.section ?? '',
      (o): Option<string> => ({
        value: o.id,
        label: o.label,
        hint: o.sub === undefined ? undefined : `инв. № ${o.sub}`,
        badge: o.meta,
      }),
    ),
  );
  const categoryGroups = $derived([
    {
      label: '',
      options: [
        { value: NO_CATEGORY, label: FORM_TEXTS.category.none },
        ...categories.list.items.map((c) => ({ value: c.id, label: c.name })),
      ],
    },
  ]);

  /** Терять нечего: ничего не введено и не отправляется. Выбранный тип не считается. */
  export function isEmpty(): boolean {
    return (
      !sending &&
      printerDeviceId === null &&
      repairChoice === null &&
      categoryId === null &&
      description.trim() === ''
    );
  }

  const byId = (id: string) => document.getElementById(id);

  let alive = true;
  onMount(() => void printers.load());
  onDestroy(() => (alive = false));

  // Отключённая кнопка теряет фокус, и клавиши окна перестали бы работать.
  $effect(() => {
    if (!visible || !offline) return;
    void tick().then(() => {
      const at = document.activeElement;
      if (at === null || at === document.body || at === byId(IDS.submit))
        byId(IDS.description)?.closest<HTMLElement>('[role="dialog"]')?.focus();
    });
  });

  function pickType(next: RequestFormType): void {
    requestType = next;
    errors = {};
    failed = '';
    const { list, load } = LISTS[next];
    if (!list.asked) void load();
  }

  function clearError(field: RequestFormField): void {
    if (errors[field] !== undefined) errors = { ...errors, [field]: undefined };
  }

  /** Кнопка «Повторить» исчезает: фокус переходит на само поле. */
  function reload(field: string): void {
    byId(field)?.focus();
    void LISTS[requestType].load();
  }

  async function showErrors(next: RequestFormErrors): Promise<void> {
    errors = next;
    // Поле снова доступно только после обновления экрана.
    await tick();
    const first = (['printer', 'device', 'description'] as const).find((f) => next[f]);
    if (first) byId(IDS[first])?.focus();
  }

  async function submit(): Promise<void> {
    if (sending || offline) return;
    const state = form;
    const wrong = validateRequestForm(state);
    failed = '';
    if (Object.keys(wrong).length > 0) return showErrors(wrong);
    errors = {};
    // Поля сейчас отключатся: фокус должен остаться в окне.
    byId(IDS.submit)?.focus();
    sending = true;
    const me = linkUserId();
    const result = await submitter.submit(state);
    if (!alive || shelved) {
      // Окна уже нет, а сказать, чем кончилось, надо, но только тому, кто подавал.
      if (me !== linkUserId()) return;
      if (result.ok)
        return ondone({ id: result.id, joined: result.joined, late: true, shelved: alive });
      // Текст у поля без самого поля непонятен.
      showChatToast('error', result.field ? NOT_SENT : result.text);
      if (!alive) return;
    }
    sending = false;
    if (result.ok)
      return ondone({ id: result.id, joined: result.joined, late: false, shelved: false });
    if (result.reason === 'printer_forbidden') {
      printerDeviceId = null;
      void printers.load();
    }
    if (result.field) return showErrors({ [result.field]: result.text });
    failed = result.text;
  }
  const submitter = createSubmitter();

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Enter' || !(e.ctrlKey || e.metaKey) || e.isComposing || !visible) return;
    if (!(e.target as HTMLElement).closest?.('[role="dialog"]')) return;
    // Иначе сработала бы и кнопка, на которой стоит фокус.
    e.preventDefault();
    if (!e.repeat) void submit();
  }
</script>

<svelte:window {onkeydown} />

{#snippet listFailed(field: string)}
  <div class="failed" role="alert">
    <span>{LIST_FAILED}</span>
    <LkButton variant="link" disabled={sending} onclick={() => reload(field)}>Повторить</LkButton>
  </div>
{/snippet}

{#snippet text(copy: { label: string; placeholder: string })}
  <div class="field">
    <label class="label" for={IDS.description}>{copy.label}</label>
    <LkTextarea
      id={IDS.description}
      value={description}
      placeholder={copy.placeholder}
      error={errors.description}
      disabled={sending}
      oninput={(value) => {
        description = value;
        clearError('description');
      }}
    />
  </div>
{/snippet}

<LkModal
  open={visible}
  title="Новая заявка"
  width={560}
  initialFocus={'[aria-pressed="true"]'}
  pinFooter
  onClose={onclose}
>
  <div class="form">
    <div class="field">
      <span class="label">Тип заявки</span>
      <LkSegment
        tone="surface"
        ariaLabel="Тип заявки"
        options={TYPES}
        value={requestType}
        disabled={sending}
        onchange={pickType}
      />
    </div>

    {#if requestType === 'cartridge_replace'}
      <div class="field">
        <span class="label" id="{IDS.printer}-label">{FORM_TEXTS.printer.label}</span>
        <LkCombobox
          id={IDS.printer}
          labelledby="{IDS.printer}-label"
          value={printerDeviceId}
          groups={printerGroups}
          placeholder={FORM_TEXTS.printer.placeholder}
          searchPlaceholder="Название или место"
          loading={printers.list.loading}
          loadingText={FORM_TEXTS.printer.loading}
          emptyText={printers.list.error ? LIST_FAILED : FORM_TEXTS.printer.empty}
          error={errors.printer}
          disabled={sending}
          onchange={(value) => {
            printerDeviceId = value;
            clearError('printer');
          }}
        />
        {#if printers.list.error}{@render listFailed(IDS.printer)}{/if}
      </div>
      {@render text(FORM_TEXTS.comment)}
    {:else if requestType === 'repair'}
      <div class="field">
        <span class="label" id="{IDS.device}-label">{FORM_TEXTS.device.label}</span>
        <LkCombobox
          id={IDS.device}
          labelledby="{IDS.device}-label"
          value={repairChoice}
          groups={deviceGroups}
          pinned={{ value: OTHER_DEVICE_KEY, label: FORM_TEXTS.device.other }}
          placeholder={FORM_TEXTS.device.placeholder}
          searchPlaceholder={FORM_TEXTS.device.search}
          loading={devices.list.loading}
          emptyText={devices.list.error ? LIST_FAILED : ''}
          error={errors.device}
          disabled={sending}
          onchange={(value) => {
            repairChoice = value;
            clearError('device');
          }}
        />
        {#if devices.list.error}{@render listFailed(IDS.device)}{/if}
        {#if joining}<LkCallout tone="warning">{FORM_TEXTS.device.joinHint}</LkCallout>{/if}
      </div>
      {@render text(FORM_TEXTS.fault)}
    {:else}
      <div class="field">
        <span class="label" id="{IDS.category}-label">{FORM_TEXTS.category.label}</span>
        <LkCombobox
          id={IDS.category}
          labelledby="{IDS.category}-label"
          value={categoryId ?? NO_CATEGORY}
          groups={categoryGroups}
          placeholder={FORM_TEXTS.category.none}
          searchPlaceholder={FORM_TEXTS.category.search}
          loading={categories.list.loading}
          loadingText={FORM_TEXTS.category.loading}
          emptyText=""
          disabled={sending}
          onchange={(value) => (categoryId = value === NO_CATEGORY ? null : value)}
        />
        {#if categories.list.error}{@render listFailed(IDS.category)}{/if}
      </div>
      {@render text(FORM_TEXTS.description)}
    {/if}

    {#if offline || failed}
      <div class="notice">
        <LkCallout tone={offline ? 'warning' : 'danger'}>{offline ? OFFLINE : failed}</LkCallout>
      </div>
    {/if}
  </div>

  {#snippet footer()}
    <LkButton onclick={onclose}>Отмена</LkButton>
    <LkButton
      id={IDS.submit}
      variant="primary"
      disabled={offline}
      loading={sending}
      keepFocus
      onclick={submit}>{submitLabel(form, devices.list.items)}</LkButton
    >
  {/snippet}
</LkModal>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-4);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-1);
    min-width: 0;
  }

  .label {
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    line-height: 16px;
    color: var(--lk-text-2);
  }

  .failed {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--lk-space-1);
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-danger-text);
  }

  /* Плашка видна и тогда, когда поля прокручиваются. */
  .notice {
    position: sticky;
    bottom: -4px;
    background: var(--lk-surface);
  }
</style>
