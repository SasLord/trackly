<script lang="ts">
  // Разделитель «Новые сообщения» (UI-SPEC §7.3): линия акцента и подпись справа.
  // id нужен ленте, чтобы прокрутить к разделителю при открытии беседы.
  let {
    id = 'lk-chat-new-divider',
    label = 'Новые сообщения',
  }: {
    id?: string;
    /** В ветке с событиями - «Новое» (Фаза 56, DSN-09). */
    label?: string;
  } = $props();
</script>

<div class="new" {id} role="separator">
  <span class="line"></span>
  <span class="label">{label}</span>
</div>

<style>
  .new {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 16px 0;
    padding: 0 16px;
  }

  .line {
    flex: 1;
    height: 1px;
    background: var(--lk-accent);
  }

  .label {
    color: var(--lk-accent-text);
    font-size: 12px;
    font-weight: 600;
  }
</style>
