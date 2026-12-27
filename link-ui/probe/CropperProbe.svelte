<script lang="ts">
  import AvatarCropper, { type CropperPhase } from '@trackly/link-design/AvatarCropper.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import type { Frame } from '@trackly/link-design/cropGeometry';
  import type { DecodedImage } from '@trackly/link-design/imageDecode';

  // Настоящее тело окна кадрирования в настоящем LkModal Link; владельца заменяет эта обёртка.
  let phase = $state<CropperPhase>('empty');
  let photo = $state.raw<DecodedImage | null>(null);
  let frame = $state.raw<Frame | null>(null);

  export const frames: { frame: Frame; live: boolean }[] = [];
  export const files: { file: File; extra: number }[] = [];

  export function show(next: CropperPhase, image: DecodedImage | null, f: Frame | null) {
    phase = next;
    photo = image;
    frame = f;
    frames.length = 0;
  }

  export function current(): Frame | null {
    return frame;
  }
</script>

<LkRoot theme="light">
  <LkModal open title="Новое фото" width={560} initialFocus="[data-avatar-pick]" onClose={() => {}}>
    <AvatarCropper
      {phase}
      {photo}
      {frame}
      error={null}
      heicSupported
      maxMb={20}
      chrome={264}
      onframe={(f, live) => {
        frames.push({ frame: f, live });
        frame = f;
      }}
      onfile={(file, extra) => files.push({ file, extra })}
    />
    {#snippet footer()}
      <LkButton>Отмена</LkButton>
      <LkButton variant="primary" disabled={phase !== 'ready'}>Сохранить фото</LkButton>
    {/snippet}
  </LkModal>
</LkRoot>
