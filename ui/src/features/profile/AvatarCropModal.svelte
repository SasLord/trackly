<script lang="ts">
  import AvatarCropper from '@trackly/link-design/AvatarCropper.svelte';
  import type { AvatarFlow } from '@trackly/chat/avatar/flow.svelte';
  import { AVATAR_TEXTS } from '@trackly/chat/avatar/texts';
  import { avatarPolicy } from '@trackly/chat/stores/avatars.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import Modal from '@trackly/kit/components/Modal.svelte';

  // Окно кадрирования (UI-SPEC §3): оболочка Trackly вокруг общего AvatarCropper. Порядок действий
  // ведёт поток, все способы закрыть окно идут в requestClose.
  const { flow }: { flow: AvatarFlow } = $props();

  const T = AVATAR_TEXTS;
  const saving = $derived(flow.phase === 'saving');
  // «Пусто» - кнопка выбора, загрузка для правки - сам компонент, он переведёт фокус на кружок.
  // Строка постоянная: при её смене Modal заново расставил бы фокус в открытом окне.
  const INITIAL_FOCUS = '[data-avatar-pick], [data-avatar-cropper]:not(:has([data-avatar-pick]))';
</script>

<Modal
  open={flow.open}
  title={flow.mode === 'edit' ? T.titles.editFrame : T.titles.newPhoto}
  size="md"
  initialFocus={INITIAL_FOCUS}
  onClose={() => flow.requestClose()}
>
  <div class="lk-bridge">
    <AvatarCropper
      phase={flow.phase}
      photo={flow.photo}
      frame={flow.frame}
      error={flow.error}
      notice={flow.notice}
      heicSupported={avatarPolicy.heicSupported}
      maxMb={Math.round(avatarPolicy.maxBytes / 1048576)}
      chrome={332}
      onframe={(f) => flow.setFrame(f)}
      onfile={(file, extra) => flow.pick(file, extra)}
    />
  </div>
  {#snippet footer()}
    <Button variant="secondary" disabled={saving} onclick={() => flow.requestClose()}>
      {T.buttons.cancel}
    </Button>
    <!-- Отключённая кнопка потеряла бы фокус, и Enter после отказа не повторил бы сохранение. -->
    <Button
      loading={saving}
      keepFocus
      disabled={!saving && !flow.canSave}
      onclick={() => void flow.save()}
    >
      {saving ? T.buttons.saving : T.buttons.save}
    </Button>
  {/snippet}
</Modal>

<Modal
  open={flow.confirmClose}
  title={T.confirmDiscard.title}
  size="md"
  initialFocus="[data-avatar-keep] button"
  onClose={() => flow.keep()}
>
  {T.confirmDiscard.body}
  {#snippet footer()}
    <span data-avatar-keep>
      <Button variant="secondary" onclick={() => flow.keep()}>{T.buttons.cancel}</Button>
    </span>
    <Button variant="destructive" onclick={() => flow.discard()}>{T.confirmDiscard.confirm}</Button>
  {/snippet}
</Modal>
