<script lang="ts">
  import { fullDateTitle } from '../policies/dates';
  import type { ImMessage } from '../types';

  // Системная строка (UI-SPEC §7.5): по центру, без аватара и меты, время в title.
  // Текст готовит сервер (bodyText); выводится только текстовым узлом.
  let { message }: { message: ImMessage } = $props();
</script>

<div class="sys" title={fullDateTitle(message.createdAtUtc)} data-seq={message.seq}>
  {message.bodyText}
</div>

<style>
  .sys {
    padding: 8px 16px;
    color: var(--lk-text-3);
    font-size: 12px;
    font-weight: 400;
    text-align: center;
    overflow-wrap: anywhere;
  }
</style>
