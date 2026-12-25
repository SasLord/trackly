<script lang="ts">
  // Plan 06-04: DiscoveryModal — SNMP discovery с 2-step flow (scan → review → admit).
  // По паттерну OperationModal.svelte (Modal + form state + try/catch + pushToast).
  // size="wide" (960px). Reset на open. handleScan → printers.discover. handleCreate → printers.admit.
  import Modal from '@trackly/kit/components/Modal.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Input from '@trackly/kit/components/Input.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import DiscoveryResultsTable from './DiscoveryResultsTable.svelte';
  import { pushToast } from '@trackly/kit/stores/toast.svelte';
  import { printers } from './api';
  import type { DiscoveredPrinterDto } from '../../bindings-phase6';
  import type { PrinterAdmitReport } from '../../bindings';

  interface Props {
    open: boolean;
    onClose: () => void;
    onSuccess: (_created: number) => void;
    /** Заведена только часть принтеров: обновить список, окно не закрывать. */
    onPartial: (_created: number) => void;
  }

  const { open, onClose, onSuccess, onPartial }: Props = $props();

  let ipStart = $state('');
  let ipEnd = $state('');
  let community = $state('public');
  let scanning = $state(false);
  let creating = $state(false);
  let discovered = $state<DiscoveredPrinterDto[]>([]);
  let selected = $state<Set<number>>(new Set());
  let scanned = $state(false);
  let report = $state<PrinterAdmitReport | null>(null);

  // Reset on open.
  $effect(() => {
    if (open) {
      ipStart = '';
      ipEnd = '';
      community = 'public';
      scanning = false;
      creating = false;
      discovered = [];
      selected = new Set();
      scanned = false;
      report = null;
    }
  });

  function toggleSelect(idx: number) {
    const next = new Set(selected);
    if (next.has(idx)) next.delete(idx);
    else next.add(idx);
    selected = next;
  }

  const selectedCount = $derived(selected.size);
  const selectedIps = $derived(
    Array.from(selected)
      .map((idx) => discovered[idx]?.ip)
      .filter(Boolean) as string[],
  );

  async function handleScan() {
    if (!ipStart.trim() || !ipEnd.trim()) {
      pushToast('error', 'Укажите корректный диапазон IP-адресов');
      return;
    }
    scanning = true;
    scanned = false;
    discovered = [];
    selected = new Set();
    report = null;
    try {
      discovered = await printers.discover(
        ipStart.trim(),
        ipEnd.trim(),
        community.trim() || 'public',
      );
      scanned = true;
    } catch (e: unknown) {
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось завершить поиск. Проверьте сеть и повторите.';
      pushToast('error', msg);
    } finally {
      scanning = false;
    }
  }

  async function handleCreate() {
    if (selectedIps.length === 0) return;
    creating = true;
    try {
      const result = await printers.admit(selectedIps, community.trim() || 'public');
      const count = result.created.length;
      if (result.failed.length === 0) {
        pushToast('success', `Заведено принтеров: ${count}`);
        onSuccess(count);
        return;
      }
      report = result;
      // Заведённые и уже занятые адреса снимаются с выбора и блокируются,
      // чтобы повторное нажатие не отправило их снова.
      const taken = new Set([
        ...result.created.map((p) => p.ipAddress),
        ...result.failed.filter((f) => f.error_code === 'Duplicate').map((f) => f.ip),
      ]);
      selected = new Set([...selected].filter((idx) => !taken.has(discovered[idx]?.ip)));
      discovered = discovered.map((d) => (taken.has(d.ip) ? { ...d, isDuplicate: true } : d));
      if (count > 0) onPartial(count);
    } catch (e: unknown) {
      const msg =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: unknown }).message)
          : 'Не удалось выполнить операцию. Повторите попытку.';
      pushToast('error', msg);
    } finally {
      creating = false;
    }
  }
</script>

<Modal {open} title="Поиск принтеров в сети" size="wide" {onClose}>
  <div class="scan-form">
    <div class="fields">
      <div class="field">
        <label class="field-label" for="ip-start">Диапазон IP-адресов</label>
        <Input
          id="ip-start"
          value={ipStart}
          placeholder="Например: 192.168.1.1"
          oninput={(v) => (ipStart = v)}
        />
      </div>
      <div class="field">
        <label class="field-label" for="ip-end">до</label>
        <Input id="ip-end" value={ipEnd} placeholder="192.168.1.254" oninput={(v) => (ipEnd = v)} />
      </div>
      <div class="field">
        <label class="field-label" for="community">SNMP Community</label>
        <Input
          id="community"
          value={community}
          placeholder="По умолчанию: public"
          oninput={(v) => (community = v)}
        />
      </div>
      <Button variant="primary" loading={scanning} onclick={handleScan}>Начать поиск</Button>
    </div>
  </div>

  {#if report}
    <div class="admit-report" role="status">
      <p class="report-summary">
        Заведено: <strong>{report.created.length}</strong>, не заведено:
        <strong>{report.failed.length}</strong>.
      </p>
      <ul class="error-list">
        {#each report.failed as failure, i (i)}
          <li>
            <span class="error-ip tr-mono">{failure.ip}</span>
            — {failure.error_message}
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if scanning}
    <div class="scanning-state">
      <Spinner size="md" />
      <span>Поиск принтеров… найдено: {discovered.length}</span>
    </div>
  {:else if scanned}
    <div class="results-section">
      <h3 class="results-heading">Найденные принтеры</h3>
      <DiscoveryResultsTable items={discovered} {selected} onToggle={toggleSelect} />
    </div>
  {/if}

  {#snippet footer()}
    <Button variant="secondary" onclick={onClose}>{report ? 'Закрыть' : 'Отмена'}</Button>
    {#if scanned}
      <Button
        variant="primary"
        loading={creating}
        disabled={selectedCount === 0}
        onclick={handleCreate}
      >
        Завести выбранные ({selectedCount})
      </Button>
    {/if}
  {/snippet}
</Modal>

<style lang="scss">
  .scan-form {
    margin-bottom: var(--tr-space-md);
  }

  .fields {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr auto;
    gap: var(--tr-space-md);
    align-items: end;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--tr-space-2xs);
  }

  .field-label {
    font-size: var(--tr-font-size-label);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-secondary);
  }

  .scanning-state {
    display: flex;
    align-items: center;
    gap: var(--tr-space-md);
    padding: var(--tr-space-2xl);
    justify-content: center;
    color: var(--tr-text-secondary);
    font-size: var(--tr-font-size-body);
  }

  .admit-report {
    margin-top: var(--tr-space-md);
  }

  .report-summary {
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);
    margin: 0 0 var(--tr-space-xs);
  }

  .error-list {
    list-style: none;
    padding: 0;
    margin: 0;
    max-height: 200px;
    overflow-y: auto;
    border: 1px solid var(--tr-border);
    border-radius: var(--tr-radius-xs);
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-primary);

    li {
      padding: var(--tr-space-2xs) var(--tr-space-xs);
      border-bottom: 1px solid var(--tr-border);

      &:last-child {
        border-bottom: none;
      }
    }
  }

  .error-ip {
    font-weight: var(--tr-font-weight-semibold);
  }

  .results-section {
    margin-top: var(--tr-space-md);
  }

  .results-heading {
    font-size: var(--tr-font-size-body);
    font-weight: var(--tr-font-weight-semibold);
    color: var(--tr-text-primary);
    margin: 0 0 var(--tr-space-xs);
  }
</style>
