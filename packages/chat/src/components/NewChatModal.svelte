<script lang="ts">
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkInput from '@trackly/link-design/LkInput.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import { getChatHost } from '../host';
  import { newChatState } from '../policies/newChat';
  import { upsertConversation } from '../stores/conversations.svelte';
  import { showChatToast } from '../toast.svelte';
  import type { ImConversation, ImPerson } from '../types';
  import PeoplePicker from './PeoplePicker.svelte';

  // Диалог «Написать» (UI-SPEC §6.3): один человек — диалог (идемпотентно), несколько — комната.
  let {
    open,
    meId,
    conversations,
    onClose,
    onopen,
  }: {
    open: boolean;
    meId: number | null;
    conversations: ImConversation[];
    onClose: () => void;
    onopen: (c: ImConversation) => void;
  } = $props();

  let selected = $state<ImPerson[]>([]);
  let title = $state('');
  let busy = $state(false);

  const ids = $derived(selected.map((p) => p.userId).filter((id) => id !== meId));
  const st = $derived(newChatState({ selected: ids, title, conversations, meId }));

  function reset(): void {
    selected = [];
    title = '';
  }

  function close(): void {
    reset();
    onClose();
  }

  function isConv(v: unknown): v is ImConversation {
    return !!v && typeof v === 'object' && typeof (v as ImConversation).id === 'number';
  }

  async function submit(): Promise<void> {
    if (busy || st.disabled) return;
    busy = true;
    try {
      const host = getChatHost();
      const dto =
        st.mode === 'dialog'
          ? await host.call('im_open_dialog', { peerUserId: ids[0] })
          : await host.call('im_room_create', { title: title.trim(), memberUserIds: ids });
      if (!isConv(dto)) throw new Error('bad im response');
      upsertConversation(dto);
      reset();
      onClose();
      onopen(dto);
    } catch {
      // Введённое сохраняется: человек может повторить.
      showChatToast('error', 'Не удалось создать беседу');
    } finally {
      busy = false;
    }
  }
</script>

<LkModal {open} title="Новая беседа" width={560} onClose={close}>
  <div class="body">
    <PeoplePicker {selected} onchange={(next) => (selected = next)} {meId}>
      {#snippet between()}
        {#if st.mode === 'room'}
          <div class="name">
            <span class="lbl">Название комнаты</span>
            <LkInput
              bind:value={title}
              label="Название комнаты"
              placeholder="Название комнаты"
              maxlength={80}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  void submit();
                }
              }}
            />
            {#if st.hint}<p class="hint">{st.hint}</p>{/if}
          </div>
        {/if}
      {/snippet}
    </PeoplePicker>
  </div>
  {#snippet footer()}
    <LkButton variant="secondary" onclick={close}>Отмена</LkButton>
    <LkButton variant="primary" disabled={st.disabled} loading={busy} onclick={submit}>
      {st.label}
    </LkButton>
  {/snippet}
</LkModal>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-2);
  }

  .name {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .lbl {
    font-size: var(--lk-fs-caption);
    font-weight: 600;
    color: var(--lk-text-2);
  }

  .hint {
    margin: 0;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-2);
  }
</style>
