<script lang="ts">
  import DocView from './DocView.svelte';
  import type { ComponentProps } from 'svelte';

  // Таблица в отправленном сообщении (RTE-15, UI-SPEC §5.1). Только привязки атрибутов Svelte:
  // из документа берутся лишь colspan/rowspan числом (T-54-10). Содержимое ячеек рисует DocView.
  type Obj = Record<string, unknown>;

  let { node, ctx }: { node: Obj; ctx: ComponentProps<typeof DocView>['ctx'] } = $props();

  const kids = (n: Obj): Obj[] => (Array.isArray(n['content']) ? (n['content'] as Obj[]) : []);

  /** Число объединяемых столбцов или строк; всё, что не число, считается единицей. */
  function span(cell: Obj, name: 'colspan' | 'rowspan'): number {
    const a = cell['attrs'];
    const v = typeof a === 'object' && a !== null ? (a as Obj)[name] : null;
    return typeof v === 'number' && Number.isFinite(v) ? Math.min(100, Math.max(1, v | 0)) : 1;
  }

  const rows = $derived(kids(node));

  // Прокручиваемая вбок обёртка получает фокус с клавиатуры; влезающая таблица — нет.
  let wrap = $state<HTMLDivElement | null>(null);
  let scrolls = $state(false);

  $effect(() => {
    const el = wrap;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const measure = () => (scrolls = el.scrollWidth > el.clientWidth);
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    if (el.firstElementChild) ro.observe(el.firstElementChild);
    measure();
    return () => ro.disconnect();
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class="wrap"
  bind:this={wrap}
  tabindex={scrolls ? 0 : undefined}
  role={scrolls ? 'group' : undefined}
  aria-label={scrolls ? 'Таблица, прокручивается вбок' : undefined}
>
  <table>
    <tbody>
      {#each rows as row, r (r)}
        <tr>
          {#if row['type'] === 'tableRow'}
            {#each kids(row) as cell, c (c)}
              {#if cell['type'] === 'tableHeader'}
                <th scope="col" colspan={span(cell, 'colspan')} rowspan={span(cell, 'rowspan')}>
                  <div class="cell">
                    {#each kids(cell) as block, b (b)}
                      <DocView node={block} {ctx} root={false} />
                    {/each}
                  </div>
                </th>
              {:else if cell['type'] === 'tableCell'}
                <td colspan={span(cell, 'colspan')} rowspan={span(cell, 'rowspan')}>
                  <div class="cell">
                    {#each kids(cell) as block, b (b)}
                      <DocView node={block} {ctx} root={false} />
                    {/each}
                  </div>
                </td>
              {:else}
                <!-- Незнакомое содержимое строки не пропадает молча. -->
                <td><div class="cell"><DocView node={cell} {ctx} root={false} /></div></td>
              {/if}
            {/each}
          {:else}
            <td><div class="cell"><DocView node={row} {ctx} root={false} /></div></td>
          {/if}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  /* Таблица занимает до всей ширины ленты; прокрутка вбок внутри обёртки — только когда таблица
     шире ленты (D-14). */
  .wrap {
    min-width: 0;
    max-width: 100%;
    margin: 4px 0;
    overflow-x: auto;
  }

  .wrap:focus-visible {
    outline: 2px solid var(--lk-focus);
    outline-offset: 2px;
  }

  table {
    border-collapse: collapse;
    table-layout: auto;
  }

  th,
  td {
    min-width: 80px;
    max-width: 320px;
    padding: 4px 8px;
    border: 1px solid var(--lk-border);
    color: var(--lk-text);
    text-align: left;
    vertical-align: top;
    overflow-wrap: break-word;
  }

  th {
    background: var(--lk-sunken);
    font-weight: 600;
  }

  /* Ширину ячейки держит внутренний блок: min/max-width на самой ячейке браузер в автоматической
     раскладке не соблюдает. 80 и 320 минус горизонтальные отступы. */
  .cell {
    min-width: 64px;
    max-width: 304px;
  }

  .cell :global(img) {
    max-width: 100%;
  }

  .cell :global(.p + .p) {
    margin-top: 4px;
  }
</style>
