"use strict";

const status = document.querySelector("#status");
const retry = document.querySelector("#retry");
function report(message, state = "pending") {
  if (status) status.textContent = message;
  if (retry) retry.hidden = state !== "error";
  window.dispatchEvent(new CustomEvent("designer-wasm", { detail: { message, state } }));
}

const preview = document.querySelector("#preview");
const chunkSize = 4096;
const maxSize = 2 * 1024 * 1024;
const encoder = new TextEncoder();
const decoder = new TextDecoder();
let channel;
let transfer;

function complete(message) {
  clearInterval(transfer?.timer);
  transfer = undefined;
  report(message, "error");
}

function requestChunk() {
  if (transfer.attempts >= 15) {
    complete("The bot did not respond. Check the connection and retry.");
    return;
  }
  transfer.attempts += 1;
  channel.send(encoder.encode(JSON.stringify({
    type: "wasm-request-v1", token: transfer.token, index: transfer.index,
  })));
}

async function receive(data) {
  if (!transfer || data.length > 8192) return;
  let frame;
  let bytes;
  try {
    frame = JSON.parse(decoder.decode(data));
    if (frame?.type !== "wasm-chunk-v1" || frame.token !== transfer.token ||
        frame.index !== transfer.index || !Number.isInteger(frame.size) ||
        frame.size <= 0 || frame.size > maxSize ||
        typeof frame.sha256 !== "string" || !/^[a-f0-9]{64}$/.test(frame.sha256) ||
        typeof frame.bytes !== "string") return;
    bytes = Uint8Array.from(atob(frame.bytes), char => char.charCodeAt(0));
  } catch {
    return;
  }

  const offset = transfer.index * chunkSize;
  if (bytes.length !== Math.min(chunkSize, frame.size - offset) ||
      (transfer.buffer && (transfer.buffer.length !== frame.size ||
                           transfer.digest !== frame.sha256))) return;
  transfer.buffer ??= new Uint8Array(frame.size);
  transfer.digest = frame.sha256;
  transfer.buffer.set(bytes, offset);
  const received = offset + bytes.length;
  report(`Receiving WASM… ${received} / ${frame.size} bytes`);
  if (received < frame.size) {
    transfer.index += 1;
    transfer.attempts = 0;
    requestChunk();
    return;
  }

  clearInterval(transfer.timer);
  const finished = transfer;
  transfer = undefined;
  try {
    if (globalThis.crypto?.subtle) {
      const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", finished.buffer));
      const hex = Array.from(digest, byte => byte.toString(16).padStart(2, "0")).join("");
      if (hex !== finished.digest) throw new Error("Checksum mismatch");
    }
    const module = await WebAssembly.compile(finished.buffer);
    // The starter demo runs only the bundled, known fixture.
    if (preview && finished.buffer.every((byte, index) => byte === fixture[index]) &&
        finished.buffer.length === fixture.length) {
      const instance = await WebAssembly.instantiate(module);
      preview.textContent = `WASM demo result: 2 + 3 = ${instance.exports.add(2, 3)}`;
    } else if (preview) {
      preview.textContent = "WASM compiled successfully.";
    }
    report("WASM received.", "ready");
  } catch {
    complete("Could not verify or compile the WASM. Retry the download.");
  }
}

const fixture = Uint8Array.from(
  "0061736d0100000001070160027f7f017f030201000707010361646400000a09010700200020016a0b"
    .match(/../g), byte => parseInt(byte, 16),
);

function start() {
  if (retry) retry.hidden = true;
  if (preview) preview.textContent = "";
  if (typeof window.webxdc?.joinRealtimeChannel !== "function") {
    report("This Delta Chat client does not support Webxdc realtime.", "error");
    return;
  }
  try {
    if (!channel) {
      channel = window.webxdc.joinRealtimeChannel();
      channel.setListener(receive);
    }
    const token = Array.from(crypto.getRandomValues(new Uint8Array(16)),
      byte => byte.toString(16).padStart(2, "0")).join("");
    transfer = { token, index: 0, attempts: 0, timer: setInterval(requestChunk, 1500) };
    report("Waiting for the bot…");
    requestChunk();
  } catch {
    complete("Could not connect to Webxdc realtime. Retry the connection.");
  }
}

retry?.addEventListener("click", start);
window.addEventListener("designer-retry-wasm", start);
window.addEventListener("pagehide", () => {
  clearInterval(transfer?.timer);
  channel?.leave();
  channel = undefined;
});
window.addEventListener("pageshow", start);
