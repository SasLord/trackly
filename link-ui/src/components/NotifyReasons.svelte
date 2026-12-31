<script lang="ts">
  // Поводы уведомлений: группы «Чат» и «Заявки» (D-18, UI-SPEC §10.1). Каждая строка пишет своё поле.
  import LkSwitch from '@trackly/link-design/LkSwitch.svelte';
  import type { LinkPrefs } from '@trackly/link-design/prefs';
  import { requestsFeed } from '@trackly/requests/feed.svelte';

  type ReasonKey = Extract<keyof LinkPrefs, `notifChat${string}` | `notifReq${string}`>;
  interface Reason {
    key: ReasonKey;
    label: string;
    hint?: string;
    /** Только Менеджер и Администратор (D-20): Сотруднику такое событие не приходит. */
    staff?: boolean;
  }

  interface Props {
    prefs: LinkPrefs;
    disabled: boolean;
    onset: (patch: Partial<LinkPrefs>) => void;
  }

  const { prefs, disabled, onset }: Props = $props();

  const GROUPS: { title: string; reasons: Reason[] }[] = [
    {
      title: 'Чат',
      reasons: [
        { key: 'notifChatMessages', label: 'Сообщения' },
        {
          key: 'notifChatMentions',
          label: 'Упоминания и ответы мне',
          hint: 'Приходят, даже если уведомления беседы отключены.',
        },
        {
          key: 'notifChatReactions',
          label: 'Реакции',
          hint: 'Когда кто-то реагирует на ваше сообщение.',
        },
      ],
    },
    {
      title: 'Заявки',
      reasons: [
        { key: 'notifReqMessages', label: 'Сообщения в заявках' },
        {
          key: 'notifReqMentions',
          label: 'Упоминания и ответы мне',
          hint: 'Приходят, даже если оповещения по заявке отключены.',
        },
        {
          key: 'notifReqReactions',
          label: 'Реакции',
          hint: 'Когда кто-то реагирует на ваше сообщение.',
        },
        { key: 'notifReqNew', label: 'Новые заявки', staff: true },
        {
          key: 'notifReqStatus',
          label: 'Смена статуса',
          hint: 'В работе, выполнена, отклонена и другие — по вашим заявкам.',
        },
        {
          key: 'notifReqOther',
          label: 'Прочие события',
          hint: 'Файлы, перемещения устройства, новые участники.',
        },
      ],
    },
  ];

  // До первой ленты роль самая узкая, и «Новых заявок» не видно.
  const staff = $derived(requestsFeed.role === 'admin' || requestsFeed.role === 'manager');
</script>

<div class="reasons">
  {#each GROUPS as g (g.title)}
    <fieldset>
      <legend>{g.title}</legend>
      {#each g.reasons.filter((r) => staff || !r.staff) as r (r.key)}
        <LkSwitch
          label={r.label}
          hint={r.hint}
          checked={prefs[r.key]}
          {disabled}
          onchange={(v) => onset({ [r.key]: v })}
        />
      {/each}
    </fieldset>
  {/each}
</div>

<style>
  .reasons {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-5);
    padding-top: var(--lk-space-4);
    border-top: 1px solid var(--lk-border);
  }

  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--lk-space-3);
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    margin-bottom: var(--lk-space-2);
    font-size: var(--lk-fs-body);
    font-weight: 600;
    color: var(--lk-text);
  }
</style>
