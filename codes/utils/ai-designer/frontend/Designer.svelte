<script>
  import { onMount, tick } from "svelte";
  import ChatText from "./components/ChatText.svelte";
  import AttachmentCard from "./components/AttachmentCard.svelte";
  import RevisionPreview from "./components/RevisionPreview.svelte";
  import Activity from "./components/Activity.svelte";

  const suggestions = [
    { icon: "▦", title: "Dashboard", prompt: "Design a project dashboard with a weekly activity chart." },
    { icon: "◫", title: "Mobile app", prompt: "Sketch a mobile onboarding flow for a budgeting app." },
    { icon: "◇", title: "Landing page", prompt: "Design a landing page for a photography portfolio." },
  ];

  const storageKey = "ai-designer.drafts.v1";
  const example = [{
    id: 1,
    title: "Example · Studio portfolio",
    selectedRevision: 2,
    messages: [
      { role: "user", text: "Design a minimal portfolio for a photography studio." },
      { role: "assistant", text: "I’d open with one full-width photograph and a short studio introduction. Below that, a quiet two-column grid can give each project room to breathe.",
        revision: { number: 1, title: "Photo-led portfolio", sections: [
          { name: "Hero", detail: "Full-width lead photograph and studio introduction." },
          { name: "Selected work", detail: "Two-column grid with project captions." },
        ] } },
      { role: "user", text: "Make the project grid the main focus. Keep the introduction to one line, and put the booking link in the footer." },
      { role: "assistant", text: "Start with a single line above the grid. Give each project a large image and a short caption, then end the page with one clear booking link.",
        revision: { number: 2, title: "Project-first portfolio", sections: [
          { name: "Introduction", detail: "One line naming the studio and its specialty." },
          { name: "Project grid", detail: "Large images and short captions. Stack projects on narrow screens." },
          { name: "Footer", detail: "A single booking link after the last project." },
        ] } },
    ],
  }];

  function readDrafts() {
    try {
      const saved = JSON.parse(localStorage.getItem(storageKey));
      if (Array.isArray(saved?.sessions) && saved.sessions.length &&
          saved.sessions.every(item => Number.isSafeInteger(item?.id) &&
            typeof item.title === "string" && Array.isArray(item.messages))) {
        return saved;
      }
    } catch {
      // The app can still run when local storage is unavailable.
    }
    return { sessions: example, active: 1 };
  }

  const saved = readDrafts();
  let sessions = $state(saved.sessions);
  let active = $state(sessions.some(item => item.id === saved.active) ? saved.active : sessions[0].id);
  let nextId = Math.max(...sessions.map(item => item.id)) + 1;
  let draft = $state("");
  let sidebar = $state(false);
  let exportError = $state("");
  let showFind = $state(false);
  let find = $state("");
  let matchIndex = $state(0);
  let findInput = $state();
  let showLatest = $state(false);
  let pinnedRevision = $state(null);
  let pendingFiles = $state([]);
  let quoted = $state("");
  let filePicker;
  let dragging = $state(false);
  let dragDepth = 0;
  const canShare = typeof window.webxdc?.sendToChat === "function";
  let input;
  let conversation;
  let transfer = $state({ state: "pending", message: "Connecting to the designer bot…" });
  let session = $derived(sessions.find(item => item.id === active));
  let matches = $derived(find.trim() ? session.messages.flatMap((message, index) =>
    message.text.toLowerCase().includes(find.trim().toLowerCase()) ||
    message.revision?.sections.some(section =>
      (section.name + " " + section.detail).toLowerCase().includes(find.trim().toLowerCase()))
      ? [index] : []) : []);

  function updateScroll() {
    showLatest = conversation.scrollHeight - conversation.scrollTop - conversation.clientHeight > 90;
  }

  async function toggleFind() {
    showFind = !showFind;
    if (showFind) {
      await tick();
      findInput?.focus();
    } else {
      find = "";
    }
  }

  async function jumpMatch(delta) {
    if (!matches.length) return;
    matchIndex = (matchIndex + delta + matches.length) % matches.length;
    await tick();
    conversation?.querySelector(`[data-message="${matches[matchIndex]}"]`)?.scrollIntoView({ block: "nearest" });
  }

  async function copyMessage(text) {
    try {
      await navigator.clipboard.writeText(text);
      exportError = "Copied message.";
    } catch {
      exportError = "Could not copy the message.";
    }
  }

  function quoteMessage(text) {
    quoted = text;
    input?.focus();
  }

  async function addFiles(files) {
    const target = active;
    const available = 5 - pendingFiles.length;
    if (files.length > available) exportError = "A prompt can include up to five files.";
    for (const file of Array.from(files).slice(0, available)) {
      let thumbnail;
      if (file.size <= 256 * 1024 && /^image\/(png|jpeg|webp|gif)$/.test(file.type)) {
        thumbnail = await new Promise(resolve => {
          const reader = new FileReader();
          reader.onload = () => resolve(reader.result);
          reader.onerror = () => resolve(undefined);
          reader.readAsDataURL(file);
        });
      }
      if (active !== target) return;
      if (pendingFiles.length >= 5) break;
      pendingFiles.push({ name: file.name, size: file.size, thumbnail });
    }
  }

  $effect(() => {
    const serialized = JSON.stringify({ sessions, active });
    try {
      localStorage.setItem(storageKey, serialized);
    } catch {
      // Keep the draft usable for the current session when persistence fails.
    }
  });

  function scrollToLatest(behavior = "instant") {
    conversation?.scrollTo({ top: conversation.scrollHeight, behavior });
  }

  onMount(() => scrollToLatest());

  async function select(id) {
    active = id;
    draft = "";
    sidebar = false;
    exportError = "";
    pinnedRevision = null;
    pendingFiles = [];
    quoted = "";
    find = "";
    matchIndex = 0;
    await tick();
    scrollToLatest();
  }

  async function newDesign() {
    sessions.unshift({ id: nextId, title: "Untitled design", messages: [] });
    select(nextId++);
    await tick();
    input?.focus();
  }

  async function openSample() {
    let sample = sessions.find(item => item.sample === "dashboard-tour-v1");
    if (!sample) {
      sample = {
        id: nextId++,
        title: "Sample · Launch dashboard",
        sample: "dashboard-tour-v1",
        selectedRevision: 2,
        messages: [
          {
            role: "user",
            text: "Design a project dashboard for a launch team. Make overdue tasks easy to spot.",
            attachments: [{ name: "launch-brief.txt", size: 1240 }],
          },
          {
            role: "assistant",
            text: "I’d start with a **launch overview** and keep overdue tasks in a separate list so they stay visible while the team scans the timeline.",
            steps: ["Recorded the launch brief", "Outlined the dashboard", "Saved revision 1"],
            revision: {
              number: 1,
              title: "Launch overview",
              sections: [
                { name: "Launch status", detail: "Show the launch date, owner, and number of blocked tasks." },
                { name: "Overdue tasks", detail: "Group overdue items by owner, with the oldest due date first." },
                { name: "Timeline", detail: "Show milestones for the next two weeks." },
              ],
            },
          },
          {
            role: "user",
            text: "Move overdue tasks above the timeline. Add an empty state for teams that are on track.",
            quote: "Keep overdue tasks in a separate list so they stay visible while the team scans the timeline.",
          },
          {
            role: "assistant",
            text: "Revision 2 puts **overdue tasks first** and adds a clear on-track state. Open **Preview** to inspect the outline, flow, rendered HTML, or source.",
            steps: ["Started from revision 1", "Moved overdue tasks above the timeline", "Added an on-track state", "Saved revision 2"],
            revision: {
              number: 2,
              title: "Triage-first dashboard",
              sections: [
                { name: "Overdue tasks", detail: "Lead with overdue items, sorted by age. Each row shows the task, owner, due date, and next action." },
                { name: "On-track state", detail: "When no tasks are overdue, show ‘You’re on track’ and the next milestone." },
                { name: "Launch timeline", detail: "Show the upcoming milestones below the task list." },
              ],
            },
          },
        ],
      };
      sessions.unshift(sample);
    }
    await select(sample.id);
    conversation?.scrollTo({ top: 0, behavior: "instant" });
  }

  function choose(prompt) {
    draft = prompt;
    input?.focus();
  }

  async function send(event) {
    event?.preventDefault();
    const text = draft.trim();
    if (!text && !pendingFiles.length && !quoted) return;
    const prompt = text || "Review the attached context.";
    if (!session.messages.length) {
      session.title = prompt.length > 34 ? prompt.slice(0, 33) + "…" : prompt;
    }
    const choice = suggestions.find(item => item.prompt === text);
    const previous = session.messages.findLast(message => message.revision)?.revision;
    const selected = session.messages.find(message => message.revision?.number === session.selectedRevision)?.revision;
    const templates = {
      Dashboard: [
        { name: "Overview", detail: "Summarize the key metrics in a compact row." },
        { name: "Weekly activity", detail: "Give the chart the main area and show a readable date range." },
        { name: "Recent updates", detail: "List the latest changes in reverse chronological order." },
      ],
      "Mobile app": [
        { name: "Welcome", detail: "Explain the value with one primary action." },
        { name: "Goal setup", detail: "Ask for one budgeting goal and show progress through the flow." },
        { name: "First budget", detail: "Preview the budget with a clear next action." },
      ],
      "Landing page": [
        { name: "Featured work", detail: "Open with a photograph and a short introduction." },
        { name: "Portfolio", detail: "Present selected work in a grid with concise captions." },
        { name: "Contact", detail: "End with a clear way to get in touch." },
      ],
    };
    const sections = choice ? templates[choice.title] : [
      ...(selected?.sections.filter(section => section.name !== "Revision brief") ?? []),
      { name: "Revision brief", detail: prompt },
      ...(quoted ? [{ name: "Quoted context", detail: quoted }] : []),
      ...pendingFiles.map(file => ({ name: "Reference file", detail: file.name })),
    ];
    const revision = {
      number: (previous?.number ?? 0) + 1,
      title: choice?.title ?? selected?.title ?? "Design brief",
      sections,
    };
    session.messages.push(
      { role: "user", text, attachments: pendingFiles.slice(), quote: quoted },
      { role: "assistant", text: choice
          ? "Here’s a starting outline for the design."
          : "I’ve captured your request in the draft brief.",
        revision, steps: [selected ? `Used revision ${selected.number} as the starting point` : "Started a design outline",
          choice ? "Applied the suggested outline" : "Recorded the prompt", "Saved a local revision"] },
    );
    session.selectedRevision = revision.number;
    pendingFiles = [];
    quoted = "";
    draft = "";
    await tick();
    scrollToLatest("smooth");
    input?.focus();
  }
  function downloadRevision() {
    const revision = session.messages.find(message => message.revision?.number === session.selectedRevision)?.revision;
    if (!revision) return;
    const file = new File([JSON.stringify({ design: session.title, ...revision }, null, 2)],
      `design-revision-${revision.number}.json`, { type: "application/json" });
    if (typeof window.webxdc?.sendToChat === "function") {
      window.webxdc.sendToChat({ file: { name: file.name, blob: file } })
        .catch(() => { exportError = "Could not share the revision."; });
    } else {
      const url = URL.createObjectURL(file);
      const link = document.createElement("a");
      link.href = url;
      link.download = file.name;
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    }
  }
</script>

<svelte:window ondesigner-wasm={event => transfer = event.detail} />

<div class="shell">
  <aside class:open={sidebar} class="sidebar" aria-label="Design conversations">
    <div class="brand">
      <span class="mark" aria-hidden="true">✦</span>
      <span>AI Designer<small>Design workspace</small></span>
    </div>

    <button class="new" type="button" onclick={newDesign}><span aria-hidden="true">＋</span> New design</button>

    <button class="sample-link chat-control" type="button" onclick={openSample}>Open sample chat</button>

    <nav aria-label="Designs">
      <h2>Designs</h2>
      {#each sessions as item (item.id)}
        <button class:current={item.id === active} type="button" aria-current={item.id === active ? "true" : undefined} onclick={() => select(item.id)}>
          <span class="thread-icon" aria-hidden="true">◈</span>
          <span class="thread-title">{item.title}</span>
        </button>
      {/each}
    </nav>

    <div class="sidebar-footer">
      <span class="avatar" aria-hidden="true">D</span>
      <span>Designer<small>Webxdc workspace</small></span>
    </div>
  </aside>

  <main class:with-find={showFind}>
    <header class="topbar">
      <div class="breadcrumb">
        <button class="menu" type="button" aria-label="Toggle designs" aria-expanded={sidebar} onclick={() => sidebar = !sidebar}>☰</button>
        <span class="crumb-root">Designs</span><span class="divider" aria-hidden="true">/</span>
        <span class="active-title">{session.title}</span>
      </div>
      <button type="button" class="chat-control find-toggle" aria-pressed={showFind} onclick={toggleFind}>Find<span class="find-label"> in chat</span></button>
      <span class="connection" class:ready={transfer.state === "ready"} class:failed={transfer.state === "error"} role="status" title={transfer.message}>
        <span aria-hidden="true"></span>{transfer.state === "ready" ? "WASM ready" : transfer.state === "error" ? "WASM unavailable" : "Connecting"}
      </span>
      {#if transfer.state === "error"}
        <button type="button" class="retry" onclick={() => window.dispatchEvent(new Event("designer-retry-wasm"))}>Retry</button>
      {/if}
    </header>

    {#if showFind}
      <div class="find-bar">
        <input bind:this={findInput} aria-label="Search conversation" placeholder="Search conversation"
          bind:value={find} oninput={async () => { matchIndex = 0; await jumpMatch(0); }}
          onkeydown={event => {
            if (event.key === "Escape") toggleFind();
            if (event.key === "Enter") jumpMatch(event.shiftKey ? -1 : 1);
          }}>
        <span role="status">{matches.length ? (matchIndex + 1) + " / " + matches.length : find ? "No matches" : ""}</span>
        <button type="button" class="chat-control" aria-label="Previous match" disabled={!matches.length} onclick={() => jumpMatch(-1)}>↑</button>
        <button type="button" class="chat-control" aria-label="Next match" disabled={!matches.length} onclick={() => jumpMatch(1)}>↓</button>
        <button type="button" class="chat-control" aria-label="Close find" onclick={toggleFind}>×</button>
      </div>
    {/if}

    <div class="conversation" bind:this={conversation} onscroll={updateScroll}>
      {#if session.messages.length === 0}
        <section class="start">
          <div class="hero-icon" aria-hidden="true">✦</div>
          <h1>What are we designing?</h1>
          <p>Describe the interface you have in mind, or start with an idea below.</p>
          <div class="suggestions">
            {#each suggestions as item}
              <button type="button" onclick={() => choose(item.prompt)}>
                <span class="suggestion-icon" aria-hidden="true">{item.icon}</span>
                <span>{item.title}</span>
                <span class="arrow" aria-hidden="true">↗</span>
              </button>
            {/each}
          </div>
        </section>
      {:else}
        <section class="messages" aria-label="Design conversation" aria-live="polite">
          {#each session.messages as message, index (message)}
            <article class:user={message.role === "user"} class:found={matches[matchIndex] === index} data-message={index}>
              {#if message.role === "assistant"}
                <span class="author"><span aria-hidden="true">✦</span> Designer · Draft reply</span>
              {/if}
              {#if message.quote}<blockquote>{message.quote}</blockquote>{/if}
              {#if message.attachments?.length}
                <div class="attachment-rail">
                  {#each message.attachments as attachment}
                    <AttachmentCard {attachment} />
                  {/each}
                </div>
              {/if}
              {#if message.text}<ChatText text={message.text} />{/if}
              {#if message.steps}<Activity steps={message.steps} />{/if}
              <div class="message-actions">
                <button class="chat-control" type="button" onclick={() => copyMessage(message.text)}>Copy</button>
                <button class="chat-control" type="button" onclick={() => quoteMessage(message.text)}>Quote</button>
              </div>
              {#if message.revision}
                {@const revision = message.revision}
                <div class="revision">
                  <details open={session.selectedRevision === revision.number}>
                    <summary>
                      <span class="revision-icon" aria-hidden="true">▤</span>
                      <span class="revision-title">{revision.title}<small>Revision {revision.number} · {revision.sections.length} sections</small></span>
                    </summary>
                    <dl>
                      {#each revision.sections as section}
                        <div><dt>{section.name}</dt><dd>{section.detail}</dd></div>
                      {/each}
                    </dl>
                  </details>
                  <button type="button" class="revision-pick" aria-pressed={session.selectedRevision === revision.number}
                    onclick={() => { session.selectedRevision = revision.number; exportError = ""; }}>
                    {session.selectedRevision === revision.number ? "Selected" : "Select revision"}
                  </button>
                  <button type="button" class="revision-pick" onclick={() => pinnedRevision = revision}>Preview</button>
                </div>
              {/if}
            </article>
          {/each}
        </section>
      {/if}
    </div>

    {#if pinnedRevision}<RevisionPreview revision={pinnedRevision} close={() => pinnedRevision = null} />{/if}
    <div class="bottom">
      {#if showLatest}<button class="jump-latest chat-control" type="button" onclick={() => scrollToLatest("smooth")}>↓ Latest message</button>{/if}
      <form class="composer" class:dragging onsubmit={send}
        ondragenter={event => { if (event.dataTransfer.types.includes("Files")) { event.preventDefault(); dragDepth++; dragging = true; } }}
        ondragover={event => { if (dragging) event.preventDefault(); }}
        ondragleave={() => { dragDepth = Math.max(0, dragDepth - 1); dragging = dragDepth > 0; }}
        ondrop={event => { if (dragging) { event.preventDefault(); dragging = false; dragDepth = 0; addFiles(event.dataTransfer.files); } }}>
        {#if quoted}
          <div class="quoted-draft"><blockquote>{quoted}</blockquote><button class="chat-control" type="button" aria-label="Remove quote" onclick={() => quoted = ""}>×</button></div>
        {/if}
        {#if pendingFiles.length}
          <div class="attachment-rail">
            {#each pendingFiles as attachment, index}
              <AttachmentCard {attachment} remove={() => pendingFiles.splice(index, 1)} />
            {/each}
          </div>
        {/if}
        <textarea aria-label="Design prompt" placeholder="Describe a design or ask for a revision…" bind:this={input} bind:value={draft} rows="2" maxlength="4000"
          onkeydown={event => { if (event.key === "Enter" && !event.shiftKey && !event.isComposing) send(event); }}></textarea>
        <div class="composer-footer">
          <div class="composer-tools">
            <input type="file" multiple hidden bind:this={filePicker}
              onchange={event => { addFiles(event.currentTarget.files); event.currentTarget.value = ""; }}>
            <button type="button" class="chat-control" onclick={() => filePicker?.click()}>Attach</button>
            <span class="composer-note"><span aria-hidden="true">◈</span> Local draft</span>
            {#if session.selectedRevision}
              <button type="button" class="export" onclick={downloadRevision}>
                {canShare ? "Share" : "Export"} revision {session.selectedRevision}
              </button>
            {/if}
          </div>
          <button type="submit" class="send" disabled={!draft.trim() && !pendingFiles.length && !quoted} aria-label="Send prompt">↑</button>
        </div>
      </form>
      <div class="composer-hint" role="status">{exportError || "Enter to send · Shift + Enter for a new line"}</div>
    </div>
  </main>
</div>
