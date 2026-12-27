// Приём фото из буфера и перетаскиванием, пока открыто окно кадрирования (AVA-01, D-09).
//
// Под окном может быть открыта карточка с вложениями: её блок тоже слушает `paste` на window.
// Поэтому слушатели стоят в фазе захвата и останавливают событие с файлом совсем: вставленное
// фото не должно уйти ещё и во вложения устройства.

export interface PhotoIntakeOptions {
  target: globalThis.Window;
  /** Окно кадрирования: файл принимается только над ним, не над подложкой. */
  dialog: () => HTMLElement | null;
  /** false во время сохранения: события с файлами гасятся, но файл не принимается. */
  enabled: () => boolean;
  /** `extra` - сколько файлов сверх первого отброшено. */
  onfile: (file: File, extra: number) => void;
  /** Файл держат над окном. */
  ondrag: (over: boolean) => void;
}

const CAPTURE = { capture: true };

function hasFiles(e: globalThis.DragEvent): boolean {
  return Array.from(e.dataTransfer?.types ?? []).includes('Files');
}

function swallow(e: Event): void {
  e.preventDefault();
  e.stopImmediatePropagation();
}

/** Начать приём; возвращает функцию, снимающую все слушатели. */
export function attachPhotoIntake(opts: PhotoIntakeOptions): () => void {
  const { target } = opts;
  let over = false;
  let lastEntered: globalThis.EventTarget | null = null;

  const inDialog = (node: globalThis.EventTarget | null): boolean =>
    node !== null && (opts.dialog()?.contains(node as Node) ?? false);

  function setOver(next: boolean): void {
    if (next === over) return;
    over = next;
    opts.ondrag(next);
  }

  function accept(files: File[]): void {
    const [first] = files;
    if (first && opts.enabled()) opts.onfile(first, files.length - 1);
  }

  function onPaste(e: globalThis.ClipboardEvent): void {
    const items = Array.from(e.clipboardData?.items ?? []).filter((it) => it.kind === 'file');
    if (items.length === 0) return;
    swallow(e);
    accept(items.map((it) => it.getAsFile()).filter((f): f is File => f !== null));
  }

  function onDragOver(e: globalThis.DragEvent): void {
    if (!hasFiles(e)) return;
    swallow(e);
    if (e.type === 'dragenter') lastEntered = e.target;
    const accepts = opts.enabled() && inDialog(e.target);
    if (e.dataTransfer) e.dataTransfer.dropEffect = accepts ? 'copy' : 'none';
    setOver(accepts);
  }

  function onDragLeave(e: globalThis.DragEvent): void {
    if (e.relatedTarget) {
      if (!inDialog(e.relatedTarget)) setOver(false);
      return;
    }
    // WebKit не всегда сообщает relatedTarget. Переход между элементами виден по тому, что
    // dragenter нового элемента уже пришёл; иначе файл унесли из окна или отменили.
    if (e.target === lastEntered) setOver(false);
  }

  function onDrop(e: globalThis.DragEvent): void {
    if (!hasFiles(e)) return;
    swallow(e);
    setOver(false);
    if (inDialog(e.target)) accept(Array.from(e.dataTransfer?.files ?? []));
  }

  target.addEventListener('paste', onPaste, CAPTURE);
  target.addEventListener('dragenter', onDragOver, CAPTURE);
  target.addEventListener('dragover', onDragOver, CAPTURE);
  target.addEventListener('dragleave', onDragLeave, CAPTURE);
  target.addEventListener('drop', onDrop, CAPTURE);

  return () => {
    target.removeEventListener('paste', onPaste, CAPTURE);
    target.removeEventListener('dragenter', onDragOver, CAPTURE);
    target.removeEventListener('dragover', onDragOver, CAPTURE);
    target.removeEventListener('dragleave', onDragLeave, CAPTURE);
    target.removeEventListener('drop', onDrop, CAPTURE);
  };
}
