<script lang="ts">
  // Окно уведомления Link (ALR-01, UI-SPEC §4.2): рисует стопку из события link-notify-state,
  // таймеры карточек держит NotifyStack, действия уходят в Rust (notifyAction). Окно не обращается к
  // серверу и не знает про чат-сторы: только текст из события.
  import { onDestroy, onMount, tick } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { setAvatarSource, type AvatarUrls } from '@trackly/link-design/avatarSource';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import NotifyStack from '@trackly/chat/components/NotifyStack.svelte';
  import type { NotifyItem } from '@trackly/chat/policies/notifyCards';
  import { linkAvatarHost } from '../lib/avatarHost';
  import { notifyAction, notifyReady, notifyResize } from '../lib/linkApi';

  interface NotifyPayload {
    items: NotifyItem[];
    /** id автора -> версия его фото (Фаза 55.3, D-14). */
    avatars: Record<string, string>;
    moreCount: number;
    moreLabel: string;
    mode: 'timed' | 'sticky';
    dir: string;
    theme: 'light' | 'dark';
    icon: 1 | 2 | 3;
  }

  const FIELD = 16;

  let view = $state<NotifyPayload>({
    items: [],
    avatars: {},
    moreCount: 0,
    moreLabel: '',
    mode: 'timed',
    dir: 'A',
    theme: 'light',
    icon: 3,
  });
  // Версии приходят событием, картинки - по схеме trackly-att; сети у окна нет.
  const photos = $derived(
    new Map<number, AvatarUrls>(
      Object.entries(view.avatars).map(([key, version]) => {
        const id = Number(key);
        return [
          id,
          {
            small: linkAvatarHost.url(id, version, 'small'),
            large: linkAvatarHost.url(id, version, 'large'),
          },
        ];
      }),
    ),
  );
  setAvatarSource((id) => photos.get(id) ?? null);

  let content = $state<HTMLElement | null>(null);
  let destroyed = false;
  let unlisten: (() => void) | null = null;
  let observer: ResizeObserver | null = null;

  /** Версия становится частью адреса: всё, кроме числа и 32 hex, отбрасывается (T-55.3-53). */
  function photoVersions(raw: unknown): Record<string, string> {
    const out: Record<string, string> = {};
    if (!raw || typeof raw !== 'object') return out;
    for (const [id, version] of Object.entries(raw)) {
      if (
        Number.isSafeInteger(Number(id)) &&
        typeof version === 'string' &&
        /^[a-f0-9]{32}$/.test(version)
      )
        out[id] = version;
    }
    return out;
  }

  function normalize(p: unknown): NotifyPayload | null {
    if (!p || typeof p !== 'object') return null;
    const o = p as Partial<NotifyPayload>;
    if (!Array.isArray(o.items)) return null;
    return {
      items: o.items,
      avatars: photoVersions(o.avatars),
      moreCount: typeof o.moreCount === 'number' ? o.moreCount : 0,
      moreLabel: typeof o.moreLabel === 'string' ? o.moreLabel : '',
      mode: o.mode === 'sticky' ? 'sticky' : 'timed',
      dir: typeof o.dir === 'string' ? o.dir : 'A',
      theme: o.theme === 'dark' ? 'dark' : 'light',
      icon: o.icon === 1 || o.icon === 2 ? o.icon : 3,
    };
  }

  // Высота содержимого → Rust. Rust показывает окно только после этого сообщения, уже на месте
  // и нужного размера (R-CR-01). getBoundingClientRect считает раскладку и в скрытом окне.
  function report(): void {
    const el = content;
    if (!el) return;
    const h = Math.ceil(el.getBoundingClientRect().height);
    if (h > 0) void notifyResize(h + FIELD * 2).catch(() => {});
  }

  async function apply(p: unknown): Promise<void> {
    const next = normalize(p);
    if (!next) return;
    view = next;
    await tick();
    if (!destroyed) report();
  }

  // Рукопожатие (R-CR-01/U-CR-03): сначала подписка, затем link_notify_ready. Ответ — состояние,
  // пришедшее до подписки. Если событие успело прийти раньше ответа, оно новее — ответ не нужен.
  let gotEvent = false;
  onMount(() => {
    void listen<unknown>('link-notify-state', (e) => {
      gotEvent = true;
      void apply(e.payload);
    })
      .then(async (un) => {
        if (destroyed) {
          un();
          return;
        }
        unlisten = un;
        const initial = await notifyReady();
        if (!gotEvent && !destroyed) await apply(initial);
      })
      .catch(() => {});
  });

  // Высота окна следует за содержимым (таймеры карточек, перенос строк); низ закреплён в Rust.
  $effect(() => {
    const el = content;
    if (!el) return;
    const ro = new ResizeObserver(() => report());
    ro.observe(el);
    observer = ro;
    return () => {
      ro.disconnect();
      observer = null;
    };
  });

  onDestroy(() => {
    destroyed = true;
    unlisten?.();
    observer?.disconnect();
  });

  const act = (kind: 'open' | 'read' | 'close' | 'more', key: string) => {
    void notifyAction(kind, key).catch(() => {});
  };
</script>

<LkRoot dir={view.dir} theme={view.theme}>
  <div class="field">
    <div class="content" bind:this={content}>
      {#if view.items.length > 0}
        <NotifyStack
          view={{
            visible: view.items,
            moreCount: view.moreCount,
            moreLabel: view.moreLabel,
            mode: view.mode,
          }}
          showHeader={true}
          icon={view.icon}
          onOpen={(it) => act('open', it.key)}
          onRead={(it) => act('read', it.key)}
          onClose={(it) => act('close', it.key)}
          onMore={() => act('more', '')}
        />
      {/if}
    </div>
  </div>
</LkRoot>

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    overflow: hidden;
  }

  /* Остров ДС красит свой фон (island.scss: background: var(--lk-bg)); в окне уведомления
     вокруг карточки должно быть прозрачно — иначе на Windows виден тёмный прямоугольник
     (живой UAT 51, раунд 2). Специфичнее правила острова. */
  :global(body .lk-root) {
    background: transparent;
  }

  .field {
    padding: 16px;
    box-sizing: border-box;
    width: 392px;
  }
</style>
