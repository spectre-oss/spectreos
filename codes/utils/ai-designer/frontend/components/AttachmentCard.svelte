<script>
  let { attachment, remove } = $props();
</script>

<div class="attachment-card">
  {#if attachment.thumbnail}
    <img src={attachment.thumbnail} alt="" width="34" height="34">
  {:else}
    <span aria-hidden="true">▧</span>
  {/if}
  <span class="attachment-label">
    <strong>{attachment.name}</strong>
    <small>{attachment.size < 1024 ? attachment.size + " B" : Math.ceil(attachment.size / 1024) + " KB"}</small>
  </span>
  {#if remove}
    <button class="chat-control" type="button" aria-label={"Remove " + attachment.name} onclick={remove}>×</button>
  {/if}
</div>
