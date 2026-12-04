<script>
  let { steps } = $props();
</script>

<details class="activity">
  <summary>Draft activity <small>{steps.length} steps</small></summary>
  <ol>
    {#each steps as step}
      <li><span aria-hidden="true">✓</span> {step}</li>
    {/each}
  </ol>
</details>
