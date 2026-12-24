"use strict";

const byId = (id) => document.getElementById(id);
const taskList = byId("tasks");
const search = byId("search");
const filters = [...document.querySelectorAll("[data-filter]")];
let snapshot;
let filter = "all";
let newest = "";
const pending = new Map();
const collapsed = new Set();
const panelFooter = byId("panel-footer");
const panel = byId("task-panel");
const toast = byId("toast");
let panelID = 0;
let returnFocus;
let toastTimer;
let highlightTimer;
let highlighted = new Set();
let replaying = true;

function element(tag, value, className) {
  const node = document.createElement(tag);
  if (value !== undefined) node.textContent = value;
  if (className) node.className = className;
  return node;
}

function section(parent, title, values) {
  if (!values?.length) return;
  parent.append(element("h3", title));
  const list = element("ul");
  for (const value of values) list.append(element("li", value));
  parent.append(list);
}

function notes(parent, values) {
  if (!values?.some(Boolean)) return;
  parent.append(element("h3", "Notes"));
  values.forEach((value, i) => {
    if (!value) return;
    const entry = element("details", undefined, "note");
    const preview = value.trim().split("\n")[0];
    entry.append(element("summary", `Note ${i + 1} · ${preview.length > 72 ? preview.slice(0, 72) + "…" : preview}`));
    const text = element("div", undefined, "task-body");
    text.append(element("pre", value));
    entry.append(text);
    parent.append(entry);
  });
}

function renderProject() {
  const { plan, project, time } = snapshot;
  byId("title").textContent = plan.tasks[0]?.title || project;
  byId("status").textContent = `${project} · Updated ${new Date(time).toLocaleString()}`;
  const work = plan.tasks.slice(1).filter((task) => !task.deleted);
  const total = work.length;
  const done = work.filter((task) => task.state === "done").length;
  const blocked = work.filter((task) => isBlocked(task, plan.tasks)).length;
  const active = work.filter((task) => task.state === "in_progress").length;
  byId("progress").replaceChildren(...[
    `${done}/${total} done`, `${active} in progress`, `${blocked} blocked`, `Project: ${displayState(plan.project_state)}`,
  ].map((text) => element("span", text, "metric")));
  byId("progress").hidden = false;
  const noteCount = (plan.project_notes || []).filter(Boolean).length;
  const fileCount = (plan.project_attachments || []).length;
  const guides = plan.guides || [];
  byId("project-title").textContent = `Project details${guides.length ? ` · ${guides.length} guides` : ""} · ${noteCount} notes · ${fileCount} files`;

  const details = byId("project-details");
  details.replaceChildren(element("span", plan.project_state || "pending", "pill"));
  if (plan.project_description) details.append(element("p", plan.project_description, "copy"));
  if (guides.length) details.append(element("h3", "Project guides"));
  for (const guide of guides) {
    const entry = element("details", undefined, "note");
    const text = element("div", undefined, "task-body");
    text.append(element("pre", guide.text));
    entry.append(element("summary", guide.name), text);
    details.append(entry);
  }
  notes(details, plan.project_notes);
  section(details, "Project attachments", plan.project_attachments);
  byId("project").hidden = false;
  byId("work").hidden = false;
  renderTasks();
}

function isBlocked(task, tasks) {
  return task.state !== "done" && (task.blockers || []).some((id) => tasks[id - 1]?.state !== "done");
}

function renderTasks() {
  if (!snapshot) return;
  const { tasks, current } = snapshot.plan;
  const activeControl = document.activeElement?.id;
  const children = new Map();
  tasks.forEach((task, index) => {
    if (task.deleted) return;
    if (!children.has(task.parent)) children.set(task.parent, []);
    children.get(task.parent).push(index + 1);
  });
  const stack = (children.get(0) || []).map((id) => [id, 0]).reverse();
  const rendered = document.createDocumentFragment();
  const visited = new Set();
  const query = search.value.trim().toLowerCase();
  const matchingOnly = Boolean(query) || filter !== "all";
  const marked = new Set(highlighted);
  if (!matchingOnly) {
    for (const id of highlighted) {
      const ancestors = new Set();
      for (let parent = tasks[id - 1]?.parent; parent && !ancestors.has(parent); parent = tasks[parent - 1]?.parent) {
        ancestors.add(parent);
        if (collapsed.has(parent)) marked.add(parent);
      }
    }
  }
  let count = 0;
  while (stack.length) {
    const [id, depth] = stack.pop();
    if (visited.has(id)) continue;
    visited.add(id);
    const task = tasks[id - 1];
    const state = task.state || "pending";
    const blocked = isBlocked(task, tasks);
    const ready = !blocked && state !== "done" && id > 1;
    const matches = !query || [id, task.title, task.description, task.priority, ...(task.notes || []),
      ...(task.attachments || []), ...(task.related_files || []), ...(task.objectives || []).map((item) => item.text)].some((value) => String(value ?? "").toLowerCase().includes(query));
    if (matches && (filter === "all" || (filter === "ready" && ready) ||
        (filter === "blocked" && blocked) || (filter === "done" && state === "done"))) {
      count++;
      const row = element("div", undefined, "task task-row");
      row.style.setProperty("--indent", `${Math.min(depth, 4) * .24}rem`);
      if (id === current) row.classList.add("current");
      if (marked.has(id)) row.classList.add("changed");
      const hasChildren = Boolean(children.get(id)?.length);
      if (hasChildren && !matchingOnly) {
        const toggle = element("button", undefined, "branch-toggle");
        toggle.type = "button";
        toggle.id = `branch-${id}`;
        const expanded = !collapsed.has(id);
        toggle.setAttribute("aria-expanded", String(expanded));
        toggle.setAttribute("aria-label", `${expanded ? "Collapse" : "Expand"} subtasks of ${task.title}`);
        toggle.addEventListener("click", () => {
          if (expanded) collapsed.add(id);
          else collapsed.delete(id);
          renderTasks();
        });
        row.append(toggle);
      } else {
        row.append(element("span", undefined, "branch-space"));
      }

      const details = element("button", undefined, "task-open");
      details.type = "button";
      details.id = `task-${id}`;
      details.dataset.taskId = id;
      details.setAttribute("aria-haspopup", "dialog");
      const line = element("span", undefined, "task-line");
      line.append(element("span", String(id), "task-id"), element("span", task.title, "task-name"));
      if (id === current) line.append(element("span", "Selected task", "sr-only"));
      const stateLabel = displayState(state);
      const status = element("span", undefined, "task-status");
      status.append(element("span", blocked ? "blocked" : stateLabel,
        `task-state ${blocked ? "blocked" : state === "done" ? "done" : ""}`));
      if (task.priority && task.priority !== "normal") {
        status.append(element("span", task.priority, "task-priority"));
      }
      details.append(line, status);
      details.addEventListener("click", () => openTask(id));
      row.append(details);
      rendered.append(row);
    }
    const descendants = matchingOnly || !collapsed.has(id) ? children.get(id) || [] : [];
    for (let i = descendants.length - 1; i >= 0; i--) stack.push([descendants[i], depth + 1]);
  }
  if (!count) rendered.append(element("p", "No tasks match.", "empty"));
  byId("results").textContent = `${count} shown`;
  taskList.replaceChildren(rendered);
  if (/^(task|branch)-\d+$/.test(activeControl || "")) byId(activeControl)?.focus({ preventScroll: true });
}

function displayState(state) {
  return state === "in_progress" ? "in progress" : state || "pending";
}

function renderPanel() {
  const { tasks, current } = snapshot.plan;
  const task = tasks[panelID - 1];
  if (!task || task.deleted) {
    panel.close();
    return;
  }
  byId("panel-title").textContent = `${panelID}. ${task.title}`;
  const body = byId("panel-body");
  body.replaceChildren(element("p", `State: ${displayState(task.state)}`, "meta"),
    element("p", `Priority: ${task.priority || "normal"}`, "meta"));
  if (panelID === current) body.append(element("p", "Selected task", "meta"));
  if (task.parent) body.append(element("p", `Parent: ${task.parent}. ${tasks[task.parent - 1]?.title || "Unknown"}`, "meta"));
  if (task.description) body.append(element("p", task.description, "copy"));
  section(body, "Objectives", (task.objectives || []).flatMap((item, index) =>
    item.text ? [`${displayState(item.state || (item.done ? "done" : "pending"))} · ${index + 1}. ${item.text}`] : []));
  notes(body, task.notes);
  section(body, "Dependencies", (task.blockers || []).map((id) => `${id}. ${tasks[id - 1]?.title || "Unknown"} (${displayState(tasks[id - 1]?.state)})`));
  section(body, "Attachments", task.attachments);
  section(body, "Related files", task.related_files);
  section(body, "Subtasks", tasks.flatMap((child, i) => child.parent === panelID ? [`${i + 1}. ${child.title}`] : []));
}

function openTask(id) {
  const task = snapshot?.plan.tasks[id - 1];
  if (!task || task.deleted) return;
  panelID = id;
  renderPanel();
  if (!panel.open) {
    returnFocus = document.activeElement;
    panel.insertBefore(toast, panelFooter);
    panel.showModal();
  }
}

function showUpdate(ids, directID) {
  clearTimeout(toastTimer);
  const target = directID || (ids.length === 1 ? ids[0] : 0);
  const candidate = snapshot.plan.tasks[target - 1];
  const task = candidate?.deleted ? null : candidate;
  byId("toast-message").textContent = task
    ? `#${target} ${task.title} · ${displayState(task.state)}`
    : ids.length ? `${ids.length} tasks updated` : "Project updated";
  const open = byId("toast-task");
  open.hidden = !task;
  open.onclick = task ? () => { toast.hidden = true; openTask(target); } : null;
  toast.hidden = false;
  toastTimer = setTimeout(() => { toast.hidden = true; }, 6500);
}

function clickedBackdrop(event) {
  if (event.target !== panel) return false;
  const { left, right, top, bottom } = panel.getBoundingClientRect();
  return event.clientX < left || event.clientX > right || event.clientY < top || event.clientY > bottom;
}

let pressedBackdrop = false;
panel.addEventListener("pointerdown", (event) => {
  pressedBackdrop = event.button === 0 && clickedBackdrop(event);
});
panel.addEventListener("pointercancel", () => { pressedBackdrop = false; });
panel.addEventListener("click", (event) => {
  if (pressedBackdrop && clickedBackdrop(event)) panel.close();
  pressedBackdrop = false;
});
byId("panel-close").addEventListener("click", () => panel.close());
panel.addEventListener("close", () => {
  if (panel.open) return;
  pressedBackdrop = false;
  document.body.append(toast);
  const row = byId(`task-${panelID}`);
  (row || (returnFocus?.isConnected ? returnFocus : search)).focus({ preventScroll: true });
  panelID = 0;
});
byId("toast-dismiss").addEventListener("click", () => { toast.hidden = true; });

let touchStart;
taskList.addEventListener("touchstart", (event) => {
  const row = event.target.closest("[data-task-id]");
  const touch = event.changedTouches[0];
  touchStart = row && event.touches.length === 1 ? { id: Number(row.dataset.taskId), x: touch.clientX, y: touch.clientY } : null;
}, { passive: true });
taskList.addEventListener("touchcancel", () => { touchStart = null; });
taskList.addEventListener("touchend", (event) => {
  if (!touchStart) return;
  const touch = event.changedTouches[0];
  const dx = touch.clientX - touchStart.x;
  if (dx >= 50 && Math.abs(touch.clientY - touchStart.y) < dx / 2) openTask(touchStart.id);
  touchStart = null;
}, { passive: true });

function changedTasks(previous, next) {
  if (!previous) return [];
  return next.tasks.flatMap((task, index) => {
    const id = index + 1;
    const before = previous.tasks[index];
    const selectionChanged = (previous.current === id) !== (next.current === id);
    const dependenciesChanged = (task.blockers || []).some((id) =>
      previous.tasks[id - 1]?.state !== next.tasks[id - 1]?.state);
    return selectionChanged || dependenciesChanged || JSON.stringify(before) !== JSON.stringify(task) ? [id] : [];
  });
}

function onUpdate({ payload, href }) {
  if (payload?.type !== "tasktree.snapshot.v1") return;
  const { revision, part, total, data } = payload;
  if (typeof revision !== "string" || !/^\d{19}$/.test(revision) || revision <= newest ||
      !Number.isInteger(total) || total < 1 || total > 64 ||
      !Number.isInteger(part) || part < 0 || part >= total ||
      typeof data !== "string" || data.length > 64000) return;
  try {
    let candidate = pending.get(revision);
    if (!candidate) {
      candidate = { total, parts: new Map() };
      pending.set(revision, candidate);
      if (pending.size > 4) pending.delete([...pending.keys()].sort()[0]);
    }
    if (candidate.total !== total) return;
    if (typeof href === "string") candidate.href = href;
    candidate.parts.set(part, atob(data));
    if (candidate.parts.size !== total) return;
    const bytes = Uint8Array.from(Array.from({ length: total }, (_, i) => candidate.parts.get(i)).join(""), (c) => c.charCodeAt(0));
    const next = JSON.parse(new TextDecoder().decode(bytes));
    if (typeof next.project !== "string" || !Array.isArray(next.plan?.tasks) ||
        !next.plan.tasks.length || !next.plan.tasks.every((task) => task && typeof task.title === "string")) return;
    const previous = snapshot;
    const ids = changedTasks(previous?.plan, next.plan);
    const directID = Number(candidate.href?.match(/^index\.html#task-(\d+)$/)?.[1]) || 0;
    const changed = !replaying && (!previous || JSON.stringify(previous.plan) !== JSON.stringify(next.plan));
    if (changed) {
      clearTimeout(highlightTimer);
      highlighted = new Set(ids);
      if (directID) highlighted.add(directID);
      highlightTimer = setTimeout(() => {
        highlighted.clear();
        taskList.querySelectorAll(".changed").forEach((row) => row.classList.remove("changed"));
      }, 4600);
    }
    newest = revision;
    snapshot = next;
    for (const key of pending.keys()) if (key <= newest) pending.delete(key);
    renderProject();
    if (panel.open && ids.includes(panelID)) renderPanel();
    if (changed) showUpdate(ids, directID);
  } catch (error) {
    pending.delete(revision);
    byId("status").textContent = "Could not read one project update. Open the latest update to retry.";
  }
}

search.addEventListener("input", renderTasks);
function applyFilter(value) {
  filter = value;
  for (const choice of filters) choice.setAttribute("aria-pressed", String(choice.dataset.filter === value));
  renderTasks();
}

for (const button of filters) button.addEventListener("click", () => applyFilter(button.dataset.filter));
byId("collapse-all").addEventListener("click", () => {
  if (!snapshot) return;
  for (const task of snapshot.plan.tasks) if (!task.deleted && task.parent) collapsed.add(task.parent);
  search.value = "";
  applyFilter("all");
});
byId("open-all").addEventListener("click", () => {
  collapsed.clear();
  search.value = "";
  applyFilter("all");
});
if (window.webxdc) {
  Promise.resolve(window.webxdc.setUpdateListener(onUpdate, 0)).then(() => {
    replaying = false;
    const deepLink = Number(location.hash.match(/^#task-(\d+)$/)?.[1]);
    if (deepLink) openTask(deepLink);
  }).catch(() => {
    byId("status").textContent = "Project updates could not be loaded.";
  });
} else {
  byId("status").textContent = "Open this app in Delta Chat to receive project updates.";
}
