<script lang="ts">
  import Avatar from '@trackly/link-design/Avatar.svelte';

  // Аватарка человека вне чата: мост токенов и без кружка присутствия (D-14, DSN-06). Имя всегда
  // стоит рядом, поэтому от читалки она скрыта.
  const { userId, name, size }: { userId: number; name: string; size: 20 | 24 | 32 | 64 | 96 } =
    $props();
</script>

<span class="lk-bridge user-avatar" aria-hidden="true">
  <Avatar id={userId} {name} {size} presence={false} />
</span>

<style lang="scss">
  .user-avatar {
    display: inline-flex;
    flex: none;
  }
</style>
