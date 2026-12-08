<script lang="ts">
  // UI-SPEC §6.2: экран «Подключение…» (старт и автовход). Кнопок нет.
  import AuthShell from '@trackly/kit/components/AuthShell.svelte';
  import Spinner from '@trackly/kit/components/Spinner.svelte';
  import Button from '@trackly/kit/components/Button.svelte';
  import LinkMark from '@trackly/link-design/LinkMark.svelte';
  import { quit } from '../lib/linkApi';

  interface Props {
    /** Что делаем сейчас: проверяем сервер или выполняем автовход. */
    phase?: 'server' | 'sso';
    /** Адрес сервера, если уже известен. */
    server?: string;
    /** Сервер молчит дольше 15 с. */
    slow?: boolean;
    /** Linux без трея: кнопка «Закрыть Link» (D-20). */
    showQuit?: boolean;
  }

  const { phase = 'server', server, slow = false, showQuit = false }: Props = $props();
</script>

<AuthShell maxWidth={400}>
  <div class="logo"><LinkMark variant={3} size={24} title="Link" /></div>
  <div class="body" role="status" aria-live="polite">
    <Spinner size="lg" />
    <p class="text">
      {phase === 'sso' ? 'Выполняется автоматический вход…' : 'Подключение к серверу…'}
    </p>
    {#if slow}
      <p class="caption">Сервер не отвечает. Link продолжает попытки.</p>
    {/if}
  </div>
  {#if server}
    <p class="server">Сервер: {server}</p>
  {/if}
  {#if showQuit}
    <div class="quit">
      <Button variant="link" onclick={() => quit().catch(() => {})}>Закрыть Link</Button>
    </div>
  {/if}
</AuthShell>

<style lang="scss">
  .logo {
    color: var(--lk-accent);
    display: flex;
    justify-content: center;
    margin-bottom: var(--tr-space-md);
  }

  .body {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--tr-space-sm);
  }

  .text {
    margin: 0;
    font-size: var(--tr-font-size-body);
    color: var(--tr-text-secondary);
    text-align: center;
  }

  .caption,
  .server {
    margin: 0;
    font-size: var(--tr-font-size-caption);
    color: var(--tr-text-tertiary);
    text-align: center;
  }

  .server {
    margin-top: var(--tr-space-md);
  }

  .quit {
    display: flex;
    justify-content: center;
    margin-top: var(--tr-space-md);
  }
</style>
