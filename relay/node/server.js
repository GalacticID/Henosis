// Relay webhook Henosis untuk server Node biasa (Render, Railway, VPS). Protokolnya sama dengan worker.js.
// Tidak menyimpan apa pun; tanda tangan diperiksa oleh aplikasi.
const http = require("node:http");
const crypto = require("node:crypto");
const { WebSocketServer } = require("ws");

const MAX_BODY = 16 * 1024;
const channels = new Map(); // kanal -> satu sambungan aplikasi
const channelOf = (secret) => crypto.createHash("sha256").update(secret).digest("hex").slice(0, 32);
const reply = (res, status, text) => {
  res.writeHead(status, { "content-type": "text/plain" });
  res.end(text);
};

const server = http.createServer((req, res) => {
  const [, kind, key] = req.url.split("?")[0].split("/");
  if (req.method !== "POST" || kind !== "h" || !/^[0-9a-f]{32}$/.test(key ?? "")) {
    return reply(res, kind ? 404 : 200, "Henosis relay");
  }
  const parts = [];
  let size = 0;
  req.on("data", (chunk) => {
    size += chunk.length;
    if (size <= MAX_BODY) parts.push(chunk);
  });
  req.on("end", () => {
    if (size > MAX_BODY) return reply(res, 413, "too large");
    const socket = channels.get(key);
    if (!socket || socket.readyState !== socket.OPEN) return reply(res, 503, "app offline");
    const body = Buffer.concat(parts).toString("utf8");
    socket.send(JSON.stringify({ body, signature: req.headers["x-tako-signature"] ?? "" }));
    reply(res, 200, "ok");
  });
});

const sockets = new WebSocketServer({ noServer: true, maxPayload: 1024 });
server.on("upgrade", (req, socket, head) => {
  const [, kind, secret] = req.url.split("?")[0].split("/");
  if (kind !== "ws" || !/^[A-Za-z0-9]{24,64}$/.test(secret ?? "")) return socket.destroy();
  sockets.handleUpgrade(req, socket, head, (ws) => {
    const channel = channelOf(secret);
    channels.get(channel)?.close(4000, "replaced");
    channels.set(channel, ws);
    ws.on("message", (data) => {
      if (String(data) === "ping") ws.send("pong");
    });
    ws.on("error", () => {});
    ws.on("close", () => {
      if (channels.get(channel) === ws) channels.delete(channel);
    });
  });
});

server.listen(process.env.PORT || 8787);
