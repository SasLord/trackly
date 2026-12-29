<script lang="ts">
  // Вместо Input в check-request-investigation: ввод текста без настоящего поля.
  let {
    id = '',
    value = $bindable(''),
    oninput,
  }: {
    id?: string;
    value?: string;
    oninput?: (_v: string) => void;
  } = $props();

  type Hooks = { __h: { inputs: Record<string, { type(_v: string): void; value(): string }> } };
  // svelte-ignore state_referenced_locally
  (globalThis as unknown as Hooks).__h.inputs[id] = {
    type: (v) => {
      value = v;
      oninput?.(v);
    },
    value: () => value,
  };
</script>

<i data-query={value}></i>
