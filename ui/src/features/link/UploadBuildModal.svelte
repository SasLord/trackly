<script lang="ts">
  // Попап «Загрузить сборку» (фаза 45-16, D-11, D-04, UI-SPEC §10). Три файла раскладываются
  // по слотам по расширению. Подпись не проверяется в UI: решает сервер (T-45-60), его текст
  // ошибки выводится интерполяцией (без сырого HTML, T-45-61). Сборка каналу не назначается.
  import Button from '@trackly/kit/components/Button.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
  import { uploadBuild } from './linkBuildsTransport';

  interface Props {
    onClose: () => void;
    onUploaded: (version: string, created: boolean, replaced: boolean) => void;
  }

  const { onClose, onUploaded }: Props = $props();

  type Slot = 'installer' | 'descriptor' | 'signature';

  const SLOTS: { key: Slot; label: string; ext: string }[] = [
    { key: 'installer', label: 'Установщик', ext: '.exe' },
    { key: 'descriptor', label: 'Описание сборки', ext: '.json' },
    { key: 'signature', label: 'Подпись', ext: '.sig' },
  ];

  let files = $state<Record<Slot, globalThis.File | null>>({
    installer: null,
    descriptor: null,
    signature: null,
  });
  let rejected = $state<string | null>(null);
  let dragging = $state(false);
  let submitting = $state(false);
  let errorText = $state<string | null>(null);
  let inputEl = $state<HTMLInputElement | null>(null);

  const complete = $derived(
    files.installer !== null && files.descriptor !== null && files.signature !== null,
  );

  function slotOf(name: string): Slot | null {
    const n = name.toLowerCase();
    for (const s of SLOTS) if (n.endsWith(s.ext)) return s.key;
    return null;
  }

  function addFiles(list: globalThis.File[]) {
    rejected = null;
    errorText = null;
    for (const f of list) {
      const slot = slotOf(f.name);
      if (slot === null) {
        rejected = `Файл ${f.name} не подходит: нужен .exe, .json или .sig.`;
        continue;
      }
      files[slot] = f;
    }
  }

  function onPick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    addFiles(Array.from(input.files ?? []));
    input.value = '';
  }

  function hasFiles(e: globalThis.DragEvent): boolean {
    return Array.from(e.dataTransfer?.types ?? []).includes('Files');
  }

  function onDragOver(e: globalThis.DragEvent) {
    if (submitting || !hasFiles(e)) return;
    e.preventDefault();
    dragging = true;
  }

  function onDragLeave(e: globalThis.DragEvent) {
    const next = e.relatedTarget as Node | null;
    if (next && (e.currentTarget as HTMLElement).contains(next)) return;
    dragging = false;
  }

  function onDrop(e: globalThis.DragEvent) {
    if (!hasFiles(e)) return;
    e.preventDefault();
    dragging = false;
    if (submitting) return;
    addFiles(Array.from(e.dataTransfer?.files ?? []));
  }

  async function submit() {
    const { installer, descriptor, signature } = files;
    if (!installer || !descriptor || !signature) return;
    errorText = null;
    submitting = true;
    try {
      const res = await uploadBuild({ installer, descriptor, signature });
      onUploaded(res.version, res.created, res.replaced);
    } catch (e: unknown) {
      errorText =
        e instanceof Error && e.message ? e.message : 'Не удалось загрузить сборку. Повторите.';
    } finally {
      submitting = false;
    }
  }

  function close() {
    if (!submitting) onClose();
  }
</script>

<Modal open={true} title="Загрузить сборку" size="md" initialFocus=".pick button" onClose={close}>
  <div
    class="drop"
    class:dragging
    role="group"
    aria-label="Файлы сборки"
    ondragenter={onDragOver}
    ondragover={onDragOver}
    ondragleave={onDragLeave}
    ondrop={onDrop}
  >
    <p class="lead">
      Выберите три файла из релиза Link: установщик, описание сборки и подпись. Сборка не
      назначается каналам автоматически.
    </p>
    <div class="pick">
      <Button variant="secondary" disabled={submitting} onclick={() => inputEl?.click()}
        >Выбрать файлы…</Button
      >
      <input
        bind:this={inputEl}
        type="file"
        multiple
        accept=".exe,.json,.sig"
        tabindex="-1"
        aria-hidden="true"
        class="hidden-input"
        onchange={onPick}
      />
    </div>
    {#if dragging}
      <p class="hint">Отпустите, чтобы добавить файлы</p>
    {/if}
    <ul class="slots">
      {#each SLOTS as s (s.key)}
        {@const f = files[s.key]}
        <li class="slot">
          <span class="slot-label">{s.label} ({s.ext})</span>
          {#if f}
            <span class="tr-mono slot-name">{f.name}</span>
            <span class="caption">{formatFileSize(f.size)}</span>
          {:else}
            <span class="caption">Не выбран</span>
          {/if}
        </li>
      {/each}
    </ul>
    {#if rejected}
      <p class="rejected">{rejected}</p>
    {/if}
  </div>
  {#if errorText}
    <div class="callout callout-danger" role="alert">{errorText}</div>
  {/if}
  {#snippet footer()}
    <Button variant="secondary" disabled={submitting} onclick={close}>Отмена</Button>
    <Button variant="primary" loading={submitting} disabled={!complete} onclick={submit}>
      Загрузить
    </Button>
  {/snippet}
</Modal>

<style lang="scss">
  .drop {
    padding: var(--tr-space-sm);
    border: 1px dashed transparent;
    border-radius: var(--tr-radius-md);
    text-align: left;
    white-space: normal;

    &.dragging {
      border-color: var(--tr-accent);
      background: var(--tr-surface-sunken);
    }
  }

  .lead {
    margin: 0 0 var(--tr-space-md);
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
    line-height: 1.5;
  }

  .hidden-input {
    display: none;
  }

  .hint {
    margin: var(--tr-space-sm) 0 0;
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .slots {
    list-style: none;
    margin: var(--tr-space-md) 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-sm);
  }

  .slot {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--tr-space-sm);
  }

  .slot-label {
    min-width: 12rem;
    font-size: var(--tr-font-size-label);
    font-weight: var(--tr-font-weight-label);
    color: var(--tr-text-primary);
  }

  .slot-name {
    overflow-wrap: anywhere;
  }

  .caption {
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .rejected {
    margin: var(--tr-space-sm) 0 0;
    font-size: var(--tr-font-size-caption);
    color: var(--tr-danger-text);
  }

  .callout {
    margin-top: var(--tr-space-sm);
    padding: var(--tr-space-sm) var(--tr-space-md);
    border-radius: var(--tr-radius-md);
    font-size: var(--tr-font-size-body);
  }

  .callout-danger {
    background: var(--tr-danger-soft);
    color: var(--tr-danger-text);
  }
</style>
