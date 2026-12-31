<script lang="ts">
  // Стенд check-link-requests: карточка заявки, которой передали содержимое «Чата».
  import RequestCard from '../../src/components/requests/RequestCard.svelte';
</script>

<RequestCard>
  {#snippet chat(request)}<p>переписка {request.id}</p>{/snippet}
</RequestCard>
