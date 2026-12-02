<script lang="ts">
  // Попап «Назначить сборку» (фаза 45-16, D-12, UI-SPEC §8). Любая загруженная сборка;
  // более старая, чем назначена, подсвечивается как откат. Вызов API делает владелец
  // (LinkPage) через onAssign: он же показывает тост успеха один раз.
  import Button from '@trackly/kit/components/Button.svelte';
  import Dropdown from '@trackly/kit/components/Dropdown.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';
  import { formatDateTimeShort } from '@trackly/kit/utils/date';
  import type { LinkBuildDto } from '../../bindings';

  interface Props {
    channel: 'stable' | 'test';
    builds: LinkBuildDto[];
    currentBuildId: number | null;
    preselectBuildId: number | null;
    onClose: () => void;
    /** Назначить сборку; бросает при ошибке (попап остаётся открытым). */
    onAssign: (buildId: number) => Promise<void>;
  }

  const { channel, builds, currentBuildId, preselectBuildId, onClose, onAssign }: Props = $props();

  function compareVersions(a: string, b: string): number {
    const pa = a.split('.').map((p) => Number.parseInt(p, 10) || 0);
    const pb = b.split('.').map((p) => Number.parseInt(p, 10) || 0);
    for (let i = 0; i < Math.max(pa.length, pb.length, 3); i++) {
      const d = (pa[i] ?? 0) - (pb[i] ?? 0);
      if (d !== 0) return d;
    }
    return 0;
  }

  const sorted = $derived([...builds].sort((a, b) => compareVersions(b.version, a.version)));
  const current = $derived(builds.find((b) => b.id === currentBuildId) ?? null);

  // svelte-ignore state_referenced_locally
  let selectedId = $state<number | null>(preselectBuildId);
  let submitting = $state(false);
  let query = $state('');

  const selected = $derived(builds.find((b) => b.id === selectedId) ?? null);
  const isCurrent = $derived(selected !== null && selected.id === currentBuildId);
  const isRollback = $derived(
    selected !== null && current !== null && compareVersions(selected.version, current.version) < 0,
  );
  const visible = $derived(
    query.trim() === '' ? sorted : sorted.filter((b) => b.version.includes(query.trim())),
  );
  const channelLabel = $derived(channel === 'stable' ? 'Стабильный канал' : 'Тестовый канал');

  function dateOnly(ts: number): string {
    return formatDateTimeShort(ts).split(' ')[0];
  }

  function noExpand(): { id: number; version: string }[] {
    return [];
  }

  async function submit() {
    if (!selected || isCurrent) return;
    submitting = true;
    try {
      await onAssign(selected.id);
    } catch {
      // Тост ошибки показывает владелец; попап остаётся открытым.
    } finally {
      submitting = false;
    }
  }

  function close() {
    if (!submitting) onClose();
  }
</script>

<Modal
  open={true}
  title={`Назначить сборку — ${channelLabel}`}
  size="md"
  initialFocus=".assign-cancel button"
  onClose={close}
>
  <div class="body">
    <div class="now">
      <span class="now-label">Сейчас назначена</span>
      {#if current}
        <span class="tr-mono">{current.version}</span>
      {:else}
        <span class="muted">нет</span>
      {/if}
    </div>
    <div class="field">
      <span class="field-label">Сборка</span>
      <Dropdown
        variant="select"
        flat={true}
        searchable={true}
        value={selected?.version ?? ''}
        placeholder="Выберите сборку"
        disabled={submitting}
        loading={false}
        groups={visible}
        getGroupId={(b) => String(b.id)}
        getGroupName={(b) => b.version}
        getGroupMeta={(b) =>
          b.id === currentBuildId
            ? `${dateOnly(b.uploadedAt)} · назначена сейчас`
            : dateOnly(b.uploadedAt)}
        getGroupCount={() => 0}
        isGroupExpandable={() => false}
        isGroupSelected={(b) => b.id === selectedId}
        onExpandGroup={noExpand}
        getMemberId={(b) => String(b.id)}
        getMemberName={(b) => b.version}
        onSearch={(q) => (query = q)}
        onPickGroup={(b) => (selectedId = b.id)}
        onPickMember={() => {}}
      />
    </div>
    {#if selected && !isCurrent}
      {#if isRollback}
        <div class="callout callout-warning" role="status">
          Это более старая версия, чем назначенная сейчас. Клиенты канала вернутся на {selected.version}
          — это откат.
        </div>
      {:else}
        <p class="caption">
          Клиенты канала установят {selected.version} автоматически, когда Link у сотрудника будет свёрнут
          и свободен.
        </p>
      {/if}
    {/if}
    {#if channel === 'test'}
      <p class="caption">Затронет только участников тестового канала.</p>
    {/if}
  </div>
  {#snippet footer()}
    <span class="assign-cancel">
      <Button variant="secondary" disabled={submitting} onclick={close}>Отмена</Button>
    </span>
    <Button
      variant="primary"
      loading={submitting}
      disabled={selected === null || isCurrent}
      onclick={submit}
    >
      Назначить
    </Button>
  {/snippet}
</Modal>

<style lang="scss">
  .body {
    text-align: left;
    white-space: normal;
  }

  .now {
    display: flex;
    gap: var(--tr-space-sm);
    align-items: baseline;
    padding: var(--tr-space-sm) var(--tr-space-md);
    background: var(--tr-surface-sunken);
    border-radius: var(--tr-radius-md);
  }

  .now-label,
  .field-label {
    font-size: var(--tr-font-size-label);
    font-weight: var(--tr-font-weight-label);
    color: var(--tr-text-primary);
  }

  .muted {
    color: var(--tr-text-secondary);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
    margin-top: var(--tr-space-md);
  }

  .caption {
    margin: var(--tr-space-sm) 0 0;
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-secondary);
  }

  .callout {
    margin-top: var(--tr-space-sm);
    padding: var(--tr-space-sm) var(--tr-space-md);
    border-radius: var(--tr-radius-md);
    font-size: var(--tr-font-size-body);
  }

  .callout-warning {
    background: var(--tr-warning-soft);
    color: var(--tr-warning-text);
  }
</style>
