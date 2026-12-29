<script lang="ts">
  // Вместо SearchBar в check-request-search: ввод текста без настоящего поля.
  let {
    value = $bindable(''),
    oninput,
  }: {
    value?: string;
    oninput?: (_v: string) => void;
  } = $props();

  (globalThis as unknown as { __h: { type: (_v: string) => void } }).__h.type = (v) => {
    value = v;
    oninput?.(v);
  };
</script>

<i data-query={value}></i>
