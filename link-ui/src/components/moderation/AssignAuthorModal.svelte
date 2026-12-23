<script lang="ts">
  // Окно выбора Автора: каркас (фаза 52, план 48, задача 1); список-выбор §13.7 — задача 2.
  import LkModal from '@trackly/link-design/LkModal.svelte';
  import type { ModRoomRowDto } from '@trackly/chatmod/modApi';
  import { ASSIGN_LABEL, UNARCHIVE_LABEL, type PickerMode } from '@trackly/chatmod/roomsView';

  interface Props {
    mode: PickerMode;
    room: ModRoomRowDto;
    onClose: () => void;
    onDone: () => void;
  }

  const { mode, onClose }: Props = $props();
</script>

<LkModal open title={mode === 'unarchive' ? UNARCHIVE_LABEL : ASSIGN_LABEL} {onClose} />
