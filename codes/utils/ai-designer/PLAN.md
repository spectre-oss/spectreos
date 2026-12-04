# AI Designer implementation plan

## Bot and realtime transport

The Go bot runs a Delta Chat Core RPC server against the bot's accounts directory. Publishing queues a pair of messages and prints their IDs. Serving joins both message channels, filters events by account and message ID, and responds to requests on their originating channel. The browser requests one 4 KiB chunk at a time and retries until it receives a matching response or reaches the timeout. The response includes the transfer token, chunk index, module size, and SHA-256 digest. Clients verify the digest when Web Crypto is available and compile the assembled bytes. The digest checks content consistency. The realtime channel is shared by participants in that Webxdc instance. [Core events](https://js.jsonrpc.delta.chat/types/T.EventType.html), [Webxdc realtime semantics](https://webxdc.org/docs/spec/joinRealtimeChannel.html)

Validate the transport with a bot and two real Delta Chat clients in the same group. Open both attachments concurrently, reopen them after a disconnect, exercise a multi-chunk module, and check that each instance receives replies on its own channel.

## Designer and demo

1. Define a versioned design document and renderer ABI. Choose the supported components, editing operations, WASM imports, and limits for preview execution.
2. Build the Designer editor with prompt input, revision selection, and a preview. Persist project state on the bot and use stable revision IDs so a reconnect can recover the current design.
3. Add a bot-side model adapter for a configured AI provider. Send the prompt and relevant revision to the adapter, validate the returned design against the schema, and report job status in Designer. Keep provider credentials in the bot process.
4. Have the bot build and retain the WASM for each accepted revision. Extend the transfer protocol to request a specific immutable revision. The bot should announce the selected revision separately on each attachment channel.
5. Give Design Demo a renderer for accepted builds. Authenticate published revisions against the bot before enabling execution of generated WASM, constrain its host imports, and run it with a worker timeout.
6. Verify the full flow with two participants. Submit a prompt in Designer, check the resulting revision in Demo, then reopen Demo and confirm it retrieves the same published revision.
