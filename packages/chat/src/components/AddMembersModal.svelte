<script lang="ts">
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import { parseAppError } from '@trackly/transport/errors';
  import { getChatHost } from '../host';
  import { isUnauthorized } from '../policies/sendPolicy';
  import { showChatToast } from '../toast.svelte';
  import type { ImPerson } from '../types';
  import PeoplePicker from './PeoplePicker.svelte';

  // «Добавить участников» (UI-SPEC §6.4.2, D-14): тот же выбор людей, что в «Написать»,
  // без поля названия; уже состоящие в комнате скрыты. Права проверяет сервер (im_members_add).
  let {
    open,
    conversationId,
    meId,
    excludeUserIds,
    onClose,
    onadded,
  }: {
    open: boolean;
    conversationId: number;
    meId: number | null;
    excludeUserIds: number[];
    onClose: () => void;
    onadded: () => void | Promise<void>;
  } = $props();

  let selected = $state<ImPerson[]>([]);
  let busy = $state(false);

  function close(): void {
    selected = [];
    onClose();
  }

  async function submit(): Promise<void> {
    if (busy || selected.length === 0) return;
    busy = true;
    try {
      await getChatHost().call('im_members_add', {
        conversationId,
        userIds: selected.map((p) => p.userId),
      });
      selected = [];
      onClose();
      await onadded();
    } catch (e) {
      if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
      // Выбор сохраняется: можно повторить.
      showChatToast('error', parseAppError(e).message || 'Не удалось добавить участников');
    } finally {
      busy = false;
    }
  }
</script>

<LkModal {open} title="Добавить участников" width={560} onClose={close}>
  <PeoplePicker
    {selected}
    onchange={(next) => (selected = next)}
    {meId}
    {excludeUserIds}
    label="Кого добавить"
    inputId="chat-members-add-input"
  />
  {#snippet footer()}
    <LkButton variant="secondary" onclick={close}>Отмена</LkButton>
    <LkButton variant="primary" disabled={selected.length === 0} loading={busy} onclick={submit}>
      Добавить в комнату
    </LkButton>
  {/snippet}
</LkModal>
