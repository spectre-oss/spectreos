import { spawn } from "node:child_process"
import { accessSync, constants } from "node:fs"
import { homedir } from "node:os"
import { join } from "node:path"
import { Plugin } from "@opencode/plugin"

function resolveTasktreeBinary(projectDir: string): string {
  const candidates = [
    process.env.TASKTREE_BIN,
    join(homedir(), "tasktree"),
    join(projectDir, "tools/tasktree/bin/tasktree"),
  ].filter((candidate): candidate is string => Boolean(candidate))

  for (const candidate of candidates) {
    try {
      accessSync(candidate, constants.X_OK)
      return candidate
    } catch {
      // Try next candidate
    }
  }

  return "tasktree"
}

async function execTasktree(
  binary: string,
  args: string[],
  options: { cwd: string; signal: AbortSignal; stdin?: string },
): Promise<string> {
  return await new Promise((resolve, reject) => {
    const child = spawn(binary, args, {
      cwd: options.cwd,
      signal: options.signal,
      stdio: ["pipe", "pipe", "pipe"],
    })

    const stdoutChunks: Buffer[] = []
    const stderrChunks: Buffer[] = []

    child.stdout.on("data", (chunk: Buffer) => stdoutChunks.push(chunk))
    child.stderr.on("data", (chunk: Buffer) => stderrChunks.push(chunk))

    child.on("error", (err) => {
      reject(new Error(`Failed to run ${binary}: ${err.message}`))
    })

    child.on("close", (code, signal) => {
      const stdout = Buffer.concat(stdoutChunks).toString("utf8").trim()
      const stderr = Buffer.concat(stderrChunks).toString("utf8").trim()
      const combined = [stdout, stderr].filter(Boolean).join("\n")

      if (code === 0) {
        resolve(combined || "(ok)")
        return
      }

      const reason = signal ? `terminated by signal ${signal}` : `exited with code ${code}`
      reject(new Error(combined ? `${combined}\n(${reason})` : `tasktree ${reason}`))
    })

    if (options.stdin !== undefined) {
      child.stdin.write(options.stdin)
    }
    child.stdin.end()
  })
}

export default Plugin.define({
  id: "tasktree",
  async setup(ctx) {
    const projectDir = ctx.location.directory
    const run = (args: string[], signal: AbortSignal, stdin?: string) =>
      execTasktree(resolveTasktreeBinary(projectDir), args, { cwd: projectDir, signal, stdin })

    await ctx.tool.transform((editor) => {
      editor.namespace({
        name: "tasktree",
        description: "Plan, track, pick up, and hand off coding work using Tasktree projects",
      })

      editor.add({
        name: "run",
        description:
          "Run any Tasktree CLI command directly (without a shell). Examples: ['list-projects'], ['beryllium'], ['beryllium', 'resume'], ['beryllium', '22', 'note', '--stdin'].",
        input: {
          type: "object",
          properties: {
            args: {
              type: "array",
              items: { type: "string" },
              description: "Arguments passed directly to the tasktree binary.",
            },
            stdin: {
              type: "string",
              description: "Optional standard input (useful with `--stdin` for multiline notes or guides).",
            },
          },
          required: ["args"],
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: false },
        execute: async (input, context) => {
          const { args, stdin } = input as { args: string[]; stdin?: string }
          return { content: await run(args, context.signal, stdin) }
        },
      })

      editor.add({
        name: "list_projects",
        description: "List all saved Tasktree project IDs.",
        input: {
          type: "object",
          properties: {},
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: true },
        execute: async (_input, context) => ({
          content: await run(["list-projects"], context.signal),
        }),
      })

      editor.add({
        name: "show",
        description: "Show a Tasktree project tree, or details and subtasks for a specific task ID.",
        input: {
          type: "object",
          properties: {
            project: { type: "string", description: "Tasktree project ID (e.g. 'beryllium', 'fajita', 'sunfish')." },
            taskId: { type: "integer", description: "Optional numeric task ID to inspect without changing selection." },
          },
          required: ["project"],
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: true },
        execute: async (input, context) => {
          const { project, taskId } = input as { project: string; taskId?: number }
          const args = taskId !== undefined ? [project, String(taskId)] : [project]
          return { content: await run(args, context.signal) }
        },
      })

      editor.add({
        name: "resume",
        description: "Show project guides, selected task, latest handoff note, blocked tasks, and ready work.",
        input: {
          type: "object",
          properties: {
            project: { type: "string", description: "Tasktree project ID." },
          },
          required: ["project"],
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: true },
        execute: async (input, context) => {
          const { project } = input as { project: string }
          return { content: await run([project, "resume"], context.signal) }
        },
      })

      editor.add({
        name: "next",
        description: "Show ready tasks in priority order, followed by blocked tasks and unfinished dependencies.",
        input: {
          type: "object",
          properties: {
            project: { type: "string", description: "Tasktree project ID." },
          },
          required: ["project"],
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: true },
        execute: async (input, context) => {
          const { project } = input as { project: string }
          return { content: await run([project, "next"], context.signal) }
        },
      })

      editor.add({
        name: "switch",
        description: "Select a task by numeric ID as the current focus in a Tasktree project.",
        input: {
          type: "object",
          properties: {
            project: { type: "string", description: "Tasktree project ID." },
            taskId: { type: "integer", description: "Numeric task ID to select." },
          },
          required: ["project", "taskId"],
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: true },
        execute: async (input, context) => {
          const { project, taskId } = input as { project: string; taskId: number }
          return { content: await run([project, "switch", String(taskId)], context.signal) }
        },
      })

      editor.add({
        name: "set_state",
        description: "Update the state of a task (e.g. pending, in_progress, blocked, done).",
        input: {
          type: "object",
          properties: {
            project: { type: "string", description: "Tasktree project ID." },
            taskId: { type: "integer", description: "Numeric task ID." },
            state: {
              type: "string",
              enum: ["pending", "in_progress", "blocked", "done"],
              description: "New task state.",
            },
          },
          required: ["project", "taskId", "state"],
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: true },
        execute: async (input, context) => {
          const { project, taskId, state } = input as { project: string; taskId: number; state: string }
          return { content: await run([project, String(taskId), "state", state], context.signal) }
        },
      })

      editor.add({
        name: "note",
        description: "Save a handoff note on a Tasktree project or a specific task.",
        input: {
          type: "object",
          properties: {
            project: { type: "string", description: "Tasktree project ID." },
            taskId: { type: "integer", description: "Optional numeric task ID; omit to add a project-wide note." },
            text: { type: "string", description: "Note content (supports multiline text)." },
          },
          required: ["project", "text"],
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: true },
        execute: async (input, context) => {
          const { project, taskId, text } = input as { project: string; taskId?: number; text: string }
          const args =
            taskId !== undefined
              ? [project, String(taskId), "note", "--stdin"]
              : [project, "note", "--stdin"]
          return { content: await run(args, context.signal, text) }
        },
      })

      editor.add({
        name: "add_task",
        description: "Create a new child task in a Tasktree project.",
        input: {
          type: "object",
          properties: {
            project: { type: "string", description: "Tasktree project ID." },
            title: { type: "string", description: "Task title." },
            parent: { type: "integer", description: "Optional parent task ID (defaults to currently selected task)." },
            description: { type: "string", description: "Optional task description." },
            state: { type: "string", enum: ["pending", "in_progress", "blocked", "done"] },
            priority: { type: "string", enum: ["low", "normal", "high", "urgent"] },
          },
          required: ["project", "title"],
          additionalProperties: false,
        },
        options: { namespace: "tasktree", codemode: true },
        execute: async (input, context) => {
          const { project, title, parent, description, state, priority } = input as {
            project: string
            title: string
            parent?: number
            description?: string
            state?: string
            priority?: string
          }
          const args = [project, "new-task", "-title", title]
          if (parent !== undefined) args.push("-parent", String(parent))
          if (description !== undefined) args.push("-description", description)
          if (state !== undefined) args.push("-state", state)
          if (priority !== undefined) args.push("-priority", priority)
          return { content: await run(args, context.signal) }
        },
      })
    })
  },
})
