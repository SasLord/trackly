<script lang="ts">
  // Страница спайка окна «поверх всех» (фаза 53, SC-53-4): только технические значения и кнопка
  // закрытия. Поведения объявлений и обращений к серверу здесь нет.
  import { onMount, tick } from 'svelte';
  import LkRoot from '@trackly/link-design/LkRoot.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
  import { announceClose, announceReady } from '../lib/linkApi';

  const opaque = new URLSearchParams(window.location.search).get('bg') === 'opaque';
  const theme = document.documentElement.getAttribute('data-theme') === 'dark' ? 'dark' : 'light';

  // Запас на случай, если кадры в скрытом окне не выдаются: без ready окно не покажут.
  const FRAME_FALLBACK_MS = 200;

  let width = $state(0);
  let height = $state(0);
  let ratio = $state(1);
  let focused = $state(false);
  let time = $state('');

  function refresh(): void {
    width = window.innerWidth;
    height = window.innerHeight;
    ratio = window.devicePixelRatio;
    focused = document.hasFocus();
    time = new Date().toLocaleTimeString('ru-RU');
  }

  // Enter, пробел и Esc окно не закрывают (D-01): человек мог набирать текст в другой программе.
  // Гасим и keyup: пробел на кнопке с фокусом срабатывает при отпускании.
  function swallow(e: KeyboardEvent): void {
    if (e.key === 'Enter' || e.key === ' ' || e.key === 'Escape') e.preventDefault();
  }

  function close(): void {
    void announceClose().catch(() => {});
  }

  onMount(() => {
    refresh();
    const clock = setInterval(refresh, 1000);
    let sent = false;
    let frame = 0;
    const ready = () => {
      if (sent) return;
      sent = true;
      void announceReady().catch(() => {});
    };
    const fallback = setTimeout(ready, FRAME_FALLBACK_MS);
    // Два кадра: первый рисует разметку, ко второму она уже на экране.
    void tick().then(() => {
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(ready);
      });
    });
    return () => {
      clearInterval(clock);
      clearTimeout(fallback);
      cancelAnimationFrame(frame);
    };
  });
</script>

<svelte:window
  onkeydowncapture={swallow}
  onkeyupcapture={swallow}
  onresize={refresh}
  onfocus={refresh}
  onblur={refresh}
/>

<LkRoot {theme}>
  <div class="screen" class:opaque>
    <main class="card">
      <h1>Тест окна поверх всех</h1>
      <dl class="state">
        <dt>Размер окна</dt>
        <dd>{width} × {height}</dd>
        <dt>devicePixelRatio</dt>
        <dd>{ratio}</dd>
        <dt>Фокус у документа</dt>
        <dd>{focused ? 'есть' : 'нет'}</dd>
        <dt>Фон</dt>
        <dd>{opaque ? 'непрозрачный' : 'затемнение'}</dd>
        <dt>Время</dt>
        <dd>{time}</dd>
      </dl>
      <LkButton variant="primary" onclick={close}>Закрыть тест</LkButton>
    </main>
  </div>
</LkRoot>

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    overflow: hidden;
  }

  /* Остров ДС красит свой фон; здесь он должен быть прозрачным, затемнение рисует .screen. */
  :global(body .lk-root) {
    background: transparent;
  }

  .screen {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--lk-space-6);
    background: var(--lk-overlay);
  }

  .screen.opaque {
    background: var(--lk-bg);
  }

  .card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--lk-space-5);
    max-width: 100%;
    max-height: 100%;
    overflow: auto;
    padding: var(--lk-space-7);
    border: 1px solid var(--lk-border-strong);
    border-radius: var(--lk-radius-lg);
    background: var(--lk-surface);
    box-shadow: var(--lk-shadow-2);
  }

  h1 {
    margin: 0;
    font-size: var(--lk-h1-fs);
    text-align: center;
  }

  .state {
    display: grid;
    grid-template-columns: auto auto;
    gap: var(--lk-space-2) var(--lk-space-5);
    margin: 0;
    font-size: var(--lk-h3-fs);
  }

  dt {
    color: var(--lk-text-2);
  }

  dd {
    margin: 0;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
