// Relay webhook Henosis: Tako -> Worker ini -> aplikasi di PC streamer (WebSocket).
// Tidak menyimpan apa pun. Token webhook tetap di PC; tanda tangan diperiksa oleh aplikasi.
import { DurableObject } from "cloudflare:workers";

const MAX_BODY = 16 * 1024;

export class Channel extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    // Ping dijawab tanpa membangunkan objek, jadi tidak memakan kuota durasi.
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  async fetch(request) {
    if (request.headers.get("Upgrade") === "websocket") {
      // Satu aplikasi per kanal: sambungan lama ditutup.
      for (const old of this.ctx.getWebSockets()) old.close(4000, "replaced");
      const [client, server] = Object.values(new WebSocketPair());
      this.ctx.acceptWebSocket(server);
      return new Response(null, { status: 101, webSocket: client });
    }
    const event = await request.text();
    let delivered = 0;
    for (const socket of this.ctx.getWebSockets()) {
      try {
        socket.send(event);
        delivered++;
      } catch {}
    }
    return delivered ? new Response("ok") : new Response("app offline", { status: 503 });
  }

  webSocketMessage() {}
  webSocketClose(socket) {
    try {
      socket.close();
    } catch {}
  }
}

async function channelOf(secret) {
  const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret));
  return [...new Uint8Array(hash)].slice(0, 16).map((b) => b.toString(16).padStart(2, "0")).join("");
}

export default {
  async fetch(request, env) {
    const [, kind, key] = new URL(request.url).pathname.split("/");
    // Aplikasi: GET /ws/<rahasia>. Hanya pemegang rahasia yang bisa membaca kanalnya.
    if (kind === "ws" && /^[A-Za-z0-9]{24,64}$/.test(key ?? "")) {
      if (request.headers.get("Upgrade") !== "websocket") return new Response("upgrade required", { status: 426 });
      const id = env.CHANNEL.idFromName(await channelOf(key));
      return env.CHANNEL.get(id).fetch(request);
    }
    // Tako: POST /h/<kanal>.
    if (kind === "h" && request.method === "POST" && /^[0-9a-f]{32}$/.test(key ?? "")) {
      const body = await request.text();
      if (body.length > MAX_BODY) return new Response("too large", { status: 413 });
      const event = JSON.stringify({ body, signature: request.headers.get("X-Tako-Signature") ?? "" });
      const id = env.CHANNEL.idFromName(key);
      return env.CHANNEL.get(id).fetch("https://relay/event", { method: "POST", body: event });
    }
    return new Response("Henosis relay", { status: kind ? 404 : 200 });
  },
};
