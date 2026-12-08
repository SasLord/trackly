<script lang="ts">
  // UI-SPEC §6.2: экран «Подключение…» (старт и автовход). Кнопок нет.
  import ServiceCard from './ServiceCard.svelte';
  import LkSpinner from '@trackly/link-design/LkSpinner.svelte';
  import LkButton from '@trackly/link-design/LkButton.svelte';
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

<ServiceCard>
  <div class="body" role="status" aria-live="polite">
    <LkSpinner size={24} />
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
      <LkButton variant="link" onclick={() => quit().catch(() => {})}>Закрыть Link</LkButton>
    </div>
  {/if}
</ServiceCard>

<style lang="scss">
  .body {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--lk-space-3);
    color: var(--lk-accent);
  }

  .text {
    margin: 0;
    font-size: var(--lk-fs-body);
    color: var(--lk-text-2);
    text-align: center;
  }

  .caption,
  .server {
    margin: 0;
    font-size: var(--lk-fs-caption);
    color: var(--lk-text-3);
    text-align: center;
  }

  .server {
    margin-top: var(--lk-space-4);
  }

  .quit {
    display: flex;
    justify-content: center;
    margin-top: var(--lk-space-4);
  }
</style>
