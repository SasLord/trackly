<script lang="ts">
  import AvatarCropper from '@trackly/link-design/AvatarCropper.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkConfirm from '@trackly/link-design/LkConfirm.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import type { AvatarFlow } from '@trackly/chat/avatar/flow.svelte';
  import { AVATAR_TEXTS } from '@trackly/chat/avatar/texts';
  import { avatarPolicy } from '@trackly/chat/stores/avatars.svelte';

  // Окно кадрирования (UI-SPEC §3): оболочка Link вокруг общего AvatarCropper. Порядок действий
  // ведёт поток, все способы закрыть окно идут в requestClose. LkModal выносит окна в остров
  // соседями, поэтому Esc получает только верхнее, «Настройки» под ним остаются.
  const { flow }: { flow: AvatarFlow } = $props();

  const T = AVATAR_TEXTS;
  const saving = $derived(flow.phase === 'saving');
  // «Пусто» - кнопка выбора, загрузка для правки - сам компонент, он переведёт фокус на кружок.
  const INITIAL_FOCUS = '[data-avatar-pick], [data-avatar-cropper]:not(:has([data-avatar-pick]))';
</script>

<LkModal
  open={flow.open}
  title={flow.mode === 'edit' ? T.titles.editFrame : T.titles.newPhoto}
  width={560}
  initialFocus={INITIAL_FOCUS}
  onClose={() => flow.requestClose()}
>
  <AvatarCropper
    phase={flow.phase}
    photo={flow.photo}
    frame={flow.frame}
    error={flow.error}
    notice={flow.notice}
    heicSupported={avatarPolicy.heicSupported}
    maxMb={Math.round(avatarPolicy.maxBytes / 1048576)}
    chrome={264}
    onframe={(f) => flow.setFrame(f)}
    onfile={(file, extra) => flow.pick(file, extra)}
  />
  {#snippet footer()}
    <LkButton disabled={saving} onclick={() => flow.requestClose()}>{T.buttons.cancel}</LkButton>
    <!-- Отключённая кнопка потеряла бы фокус, и Enter после отказа не повторил бы сохранение. -->
    <LkButton
      variant="primary"
      loading={saving}
      keepFocus
      disabled={!saving && !flow.canSave}
      onclick={() => void flow.save()}
    >
      {saving ? T.buttons.saving : T.buttons.save}
    </LkButton>
  {/snippet}
</LkModal>

<LkConfirm
  open={flow.confirmClose}
  title={T.confirmDiscard.title}
  text={T.confirmDiscard.body}
  confirmLabel={T.confirmDiscard.confirm}
  danger
  onconfirm={() => flow.discard()}
  oncancel={() => flow.keep()}
/>
