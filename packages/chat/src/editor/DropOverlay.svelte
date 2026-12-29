<script lang="ts" module>
  import { screenshotName } from '../stores/draftFiles.svelte';

  /** Файлы из буфера обмена (вставка скриншота); безымянные картинки получают осмысленное имя. */
  export function filesFromClipboard(e: globalThis.ClipboardEvent): globalThis.File[] {
    const out: globalThis.File[] = [];
    for (const f of Array.from(e.clipboardData?.files ?? [])) {
      if (f.type.startsWith('image/') && (f.name === '' || /^image\.\w+$/i.test(f.name))) {
        const ext = f.type.split('/')[1]?.replace('jpeg', 'jpg') || 'png';
        out.push(new globalThis.File([f], screenshotName(ext), { type: f.type }));
      } else {
        out.push(f);
      }
    }
    return out;
  }
</script>

<script lang="ts">
  // Фаза 49, план 12 (UI-SPEC §9.7): подложка перетаскивания файлов. Читаем File из HTML5 DnD,
  // пути не используются (в Tauri dragDropEnabled=false). Подложка есть только во время перетаскивания.
  import { addFiles } from '../stores/draftFiles.svelte';
  import { isInternalDrag, shouldAcceptDroppedFiles, splitDropped } from '../policies/fileTransfer';
  import { showChatToast } from '../toast.svelte';

  interface Props {
    /** Контейнер ленты и редактора, на котором слушаем перетаскивание. */
    target: HTMLElement | null;
    conversationId: number;
    /** Фаза 50: приёмник файлов вместо черновика (режим правки). */
    onFiles?: ((files: globalThis.File[]) => void) | null;
  }
  const { target, conversationId, onFiles = null }: Props = $props();

  let active = $state(false);
  let depth = 0;

  // G-9: dragstart внутри редактора = перемещение узла; на Windows картинка тогда выглядит как файл.
  let internalDrag = false;

  function hasFiles(e: globalThis.DragEvent): boolean {
    return shouldAcceptDroppedFiles({
      types: Array.from(e.dataTransfer?.types ?? []),
      internalDrag,
    });
  }

  $effect(() => {
    const el = target;
    if (!el) return;
    const start = (e: globalThis.DragEvent) => {
      internalDrag = isInternalDrag(e.target as globalThis.Element | null);
    };
    const end = () => {
      internalDrag = false;
    };
    const enter = (e: globalThis.DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth += 1;
      active = true;
    };
    const over = (e: globalThis.DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
    };
    const leave = (e: globalThis.DragEvent) => {
      if (!hasFiles(e)) return;
      depth = Math.max(0, depth - 1);
      if (depth === 0) active = false;
    };
    const drop = (e: globalThis.DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth = 0;
      active = false;
      internalDrag = false;
      if (!e.dataTransfer) return;
      const { files, folders } = splitDropped(e.dataTransfer);
      for (const name of folders)
        showChatToast('error', `«${name}» — это папка. Приложите файлы из неё.`);
      if (files.length === 0) return;
      if (onFiles) onFiles(files);
      else void addFiles(conversationId, files);
    };
    el.addEventListener('dragstart', start, true);
    el.addEventListener('dragend', end, true);
    el.addEventListener('dragenter', enter);
    el.addEventListener('dragover', over);
    el.addEventListener('dragleave', leave);
    el.addEventListener('drop', drop);
    return () => {
      el.removeEventListener('dragstart', start, true);
      el.removeEventListener('dragend', end, true);
      internalDrag = false;
      el.removeEventListener('dragenter', enter);
      el.removeEventListener('dragover', over);
      el.removeEventListener('dragleave', leave);
      el.removeEventListener('drop', drop);
      depth = 0;
      active = false;
    };
  });
</script>

{#if active}
  <div class="overlay" aria-hidden="true">
    <span class="text">Отпустите, чтобы прикрепить файлы</span>
  </div>
{/if}

<style>
  .overlay {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    background: var(--lk-overlay);
    border: 2px dashed var(--lk-accent);
    border-radius: var(--lk-radius-md);
    pointer-events: none;
  }
  .text {
    font-size: 16px;
    font-weight: 600;
    color: var(--lk-text);
    background: var(--lk-surface);
    padding: var(--lk-space-3) var(--lk-space-5);
    border-radius: var(--lk-radius-md);
  }
</style>
