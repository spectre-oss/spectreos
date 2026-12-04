<script>
  let { text } = $props();
  const parts = $derived(text.split(/(```[^\n]*\n[\s\S]*?```)/));

  function tokens(line) {
    return line.split(/(`[^`\n]+`|\*\*[^*\n]+\*\*|\[[^\]\n]+\]\(https?:\/\/[^\s)]+\))/g);
  }
  function link(token) {
    return token.match(/^\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)$/);
  }
</script>

<div class="chat-text">
  {#each parts as part}
    {#if part.startsWith("```") && part.endsWith("```")}
      {@const newline = part.indexOf("\n")}
      <div class="code-block">
        <small>{part.slice(3, newline).trim() || "Code"}</small>
        <pre><code>{part.slice(newline + 1, -3)}</code></pre>
      </div>
    {:else if part.trim()}
      <p>{#each tokens(part.trim()) as token}{#if token.startsWith("`") && token.endsWith("`") && token.length > 2}<code>{token.slice(1, -1)}</code>{:else if token.startsWith("**") && token.endsWith("**") && token.length > 4}<strong>{token.slice(2, -2)}</strong>{:else if link(token)}<a href={link(token)[2]} target="_blank" rel="noopener noreferrer" title={link(token)[2]}>{link(token)[1]}</a>{:else}{token}{/if}{/each}</p>
    {/if}
  {/each}
</div>
