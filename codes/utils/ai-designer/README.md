# AI Designer

AI Designer is a Delta Chat group app. A bot account in the group uses Delta Chat Core to post two Webxdc attachments:

- **AI Designer** is the entry point for the planned design editor. The starter shows when the WASM arrives.
- **Design Demo** previews the bot's output. The starter runs a small WASM fixture and displays its result.

Each attachment has its own realtime channel. When someone opens either attachment, it joins that channel and requests the WASM. The bot answers on the same channel, so reopening an app or joining late starts a fresh transfer. [Webxdc realtime API](https://webxdc.org/docs/spec/joinRealtimeChannel.html)

## Build and run

Use Go 1.22+ and a recent `deltachat-rpc-server` supporting the Webxdc realtime methods. Set up a dedicated bot account in a Core accounts directory and add it to the target Delta Chat group. Use the bot's local account and group IDs. The RPC server needs exclusive access to that accounts directory. [Delta Chat Core RPC API](https://js.jsonrpc.delta.chat/classes/RawClient.html)

From this directory, build the Svelte frontend, the Go binary, and both attachments:

```sh
npm ci
npm run build
go build -o ai-designer .
./ai-designer package dist
```

To send both attachments to the group, run the following with your account and group IDs. This queues two new messages each time. Save the IDs printed by the command.

```sh
./ai-designer publish --accounts /path/to/bot-accounts --account 1 --chat 10
```

Start the bot using the two attachment IDs returned by `publish`. Pending outgoing messages resume when the bot starts. Keep this process running while participants use the apps.

```sh
./ai-designer serve --accounts /path/to/bot-accounts --account 1 --designer 11 --demo 12
```

Open **AI Designer** and check for **WASM received**. Open **Design Demo** and check for **WASM demo result: 2 + 3 = 5**. Close and reopen either attachment to exercise the late-join path. If the account, group, or attachments are recreated, use the new local IDs.

Pass `--wasm /path/to/module.wasm` to serve a replacement module up to 2 MiB. The starter compiles a replacement module as a transfer check. The demo executes the bundled fixture only.

See the [implementation plan](PLAN.md) for the editor and AI integration.

## Local browser preview

Build the Go binary as above, then run these commands in separate terminals.

```sh
./ai-designer preview --app designer
./ai-designer preview --app demo
```

Open [Designer](http://127.0.0.1:8765) and [Demo](http://127.0.0.1:8766). The local Webxdc shim uses HTTP to exercise the same WASM request and response format as the bot. Delta Chat supplies its own Webxdc API when running the packaged attachments.

Designer keeps conversations and selected revisions in local browser or Webxdc storage when available. Expand a revision to see its design outline, select it as the starting point for the next prompt, or export the selected outline as JSON. In Delta Chat, Share prepares a file for the user to send. Prompt suggestions use local templates, and free-form prompts are recorded in the revision brief. The WASM status reports the actual transfer.

The chat also supports in-thread search, copying and quoting messages, and attaching up to five local references. Small images show thumbnails. Draft revisions store attachment names and any quoted text, and show the steps used to assemble the local outline. Preview opens the outline, section flow, sandboxed HTML rendering, or HTML source.
