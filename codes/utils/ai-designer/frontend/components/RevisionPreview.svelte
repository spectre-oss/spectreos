<script>
  import { tick } from "svelte";
  let { revision, close } = $props();
  let view = $state("Outline");
  let dialog;
  let copyStatus = $state("");
  const views = ["Outline", "Flow", "HTML", "Source"];

  function escapeHtml(text) {
    return text.replace(/[&<>"']/g, char => ({
      "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
    })[char]);
  }

  const source = $derived(`<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
  <title>${escapeHtml(revision.title)}</title>
  <style>
    body { font: 16px system-ui; margin: 24px auto; padding: 0 16px; max-width: 46rem; background: #fafafa; color: #242424; }
    section { border-top: 1px solid #ddd; padding: 12px 0; }
    h2 { font-size: 1rem; }
    p { white-space: pre-wrap; overflow-wrap: anywhere; }
  </style>
</head>
<body>
  <h1>${escapeHtml(revision.title)}</h1>
${revision.sections.map(({ name, detail }) =>
  `  <section><h2>${escapeHtml(name)}</h2><p>${escapeHtml(detail)}</p></section>`).join("\n")}
</body>
</html>`);

  async function copySource() {
    try {
      await navigator.clipboard.writeText(source);
      copyStatus = "Source copied.";
    } catch {
      copyStatus = "Could not copy the source.";
    }
  }

  async function enlarge() {
    await tick();
    dialog?.showModal();
  }
</script>

<aside class="work-drawer" aria-label="Revision preview">
  <header><div><strong>Revision {revision.number}</strong><small>Design outline</small></div>
    <button type="button" class="chat-control" onclick={close} aria-label="Close preview">×</button>
  </header>
  <div class="work-tabs" role="group" aria-label="Preview view">
    {#each views as item}
      <button type="button" class="chat-control" aria-pressed={view === item} onclick={() => { view = item; copyStatus = ""; }}>{item}</button>
    {/each}
  </div>
  <div class="work-content">
    {#if view === "Outline"}
      <h2>{revision.title}</h2>
      {#each revision.sections as section}
        <section><h3>{section.name}</h3><p>{section.detail}</p></section>
      {/each}
    {:else if view === "Flow"}
      <h2>{revision.title}</h2>
      <ol class="revision-flow">
        {#each revision.sections as section}
          <li><strong>{section.name}</strong><p>{section.detail}</p></li>
        {/each}
      </ol>
    {:else if view === "HTML"}
      <button type="button" class="chat-control" onclick={enlarge}>Expand preview</button>
      <iframe title="Revision HTML render" sandbox="" srcdoc={source}></iframe>
    {:else}
      <button type="button" class="chat-control" onclick={copySource}>Copy HTML</button>
      <span class="source-status" role="status">{copyStatus}</span>
      <pre><code>{source}</code></pre>
    {/if}
  </div>
  <dialog bind:this={dialog} class="html-dialog">
    <form method="dialog"><button class="chat-control" aria-label="Close expanded preview">×</button></form>
    {#if view === "HTML"}
      <iframe title="Expanded revision HTML render" sandbox="" srcdoc={source}></iframe>
    {/if}
  </dialog>
</aside>
