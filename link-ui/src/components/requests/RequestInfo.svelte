<script lang="ts">
  import Icon from '@trackly/link-design/Icon.svelte';
  import { iconName } from '@trackly/link-design/icons';
  import { getChatHost } from '@trackly/chat/host';
  import { fullDateTitle, happenedAt } from '@trackly/chat/policies/dates';
  import { statusView } from '@trackly/requests/chat/stateBar';
  import { requestStatusLabel, requestStatusTone } from '@trackly/requests/labels';
  import type { RequestDto } from '@trackly/requests/types';

  // «Информация» (Фаза 57, UI-SPEC §3.4). Все значения - текстовые узлы.
  let { request }: { request: RequestDto } = $props();
</script>

<div class="scroll">
  <div class="content">
    <dl>
      <div>
        <dt>Статус</dt>
        <dd class="status {requestStatusTone(request.status)}">
          <Icon name={iconName(statusView(request.status).icon)} size={16} />
          {requestStatusLabel(request.status)}
        </dd>
      </div>
      <div>
        <dt>Создана</dt>
        <dd title={fullDateTitle(request.createdAtUtc)}>
          {happenedAt(request.createdAtUtc, getChatHost().now())}
        </dd>
      </div>
    </dl>
  </div>
</div>

<style lang="scss">
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    scrollbar-width: thin;
    padding: var(--lk-space-4);
    container-type: inline-size;
  }

  .content {
    display: grid;
    gap: var(--lk-space-5);
    /* 760px вместе с полями. */
    max-width: 728px;
  }

  dl {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--lk-space-4);
    margin: 0;
  }

  @container (min-width: 560px) {
    dl {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  dt {
    font-size: var(--lk-fs-caption);
    line-height: 16px;
    color: var(--lk-text-2);
  }

  dd {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .status {
    display: flex;
    align-items: center;
    gap: var(--lk-space-1);
    font-weight: 600;
    white-space: normal;
  }

  .info {
    color: var(--lk-info-text);
  }

  .warning {
    color: var(--lk-warning-text);
  }

  .success {
    color: var(--lk-success-text);
  }

  .danger {
    color: var(--lk-danger-text);
  }

  .muted {
    color: var(--lk-text-2);
  }
</style>
