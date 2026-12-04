// Served only by the local preview. Delta Chat supplies webxdc.js in the apps.
"use strict";

window.webxdc ??= {
  joinRealtimeChannel() {
    const connection = new AbortController();
    let listener;

    return {
      setListener(callback) {
        listener = callback;
      },
      async send(data) {
        try {
          const response = await fetch("./realtime", {
            method: "POST",
            body: data,
            signal: connection.signal,
          });
          if (response.ok && !connection.signal.aborted) {
            const bytes = new Uint8Array(await response.arrayBuffer());
            if (!connection.signal.aborted) listener?.(bytes);
          }
        } catch {
          // The app retries a missing response, as on a Webxdc channel.
        }
      },
      leave() {
        connection.abort();
      },
    };
  },
};
