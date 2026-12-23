<script lang="ts">
  // Экран чужой ленты в Link (D-25): полосу и общее тело ленты добавляет задача 2 плана 52-49.
  import type { ModConversationOpenResponse } from '@trackly/chatmod/modApi';

  interface Props {
    opened: ModConversationOpenResponse;
    onBack: () => void;
  }
  const { opened }: Props = $props();
</script>

<div data-conversation={opened.conversation.id}></div>
