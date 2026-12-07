const TTL_MS = 95000;
const TTL_SEC = 95;
const memSessions = new Map();

function pruneMem(now) {
  for (const [k, v] of memSessions.entries()) {
    if (v.exp <= now) memSessions.delete(k);
  }
}

function cleanId(raw) {
  if (typeof raw !== "string") return "";
  let out = "";
  for (let i = 0; i < raw.length && out.length < 40; i++) {
    const c = raw.charCodeAt(i);
    const ok = (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 45 || c === 95;
    if (ok) out += raw[i];
  }
  return out;
}

async function recordPing(env, id, state) {
  const now = Date.now();
  const cleanState = state === "playing" ? "playing" : "launcher";
  if (env && env.PRESENCE_KV) {
    await env.PRESENCE_KV.put("s:" + id, cleanState, { expirationTtl: TTL_SEC });
  } else {
    pruneMem(now);
    memSessions.set(id, { state: cleanState, exp: now + TTL_MS });
  }
}

async function getCounts(env) {
  let online = 0;
  let playing = 0;
  if (env && env.PRESENCE_KV) {
    const list = await env.PRESENCE_KV.list({ prefix: "s:" });
    online = list.keys.length;
    const sample = list.keys.slice(0, 200);
    const states = await Promise.all(sample.map((k) => env.PRESENCE_KV.get(k.name)));
    for (const s of states) {
      if (s === "playing") playing++;
    }
  } else {
    const now = Date.now();
    pruneMem(now);
    online = memSessions.size;
    for (const v of memSessions.values()) {
      if (v.state === "playing") playing++;
    }
  }
  return { online, playing };
}

function jsonResp(obj, status = 200) {
  return new Response(JSON.stringify(obj), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store, max-age=0",
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
      "Access-Control-Allow-Headers": "Content-Type",
    },
  });
}

export default {
  async fetch(request, env) {
    if (request.method === "OPTIONS") {
      return jsonResp({ ok: true });
    }

    const url = new URL(request.url);
    let path = url.pathname;
    while (path.length > 1 && path.endsWith("/")) {
      path = path.slice(0, -1);
    }

    if (request.method === "POST" && path === "/ping") {
      try {
        const body = await request.json();
        const id = cleanId(body && body.id);
        if (id.length < 6) {
          return jsonResp({ error: "invalid id" }, 400);
        }
        await recordPing(env, id, body && body.state);
        return jsonResp(await getCounts(env));
      } catch {
        return jsonResp({ error: "bad json" }, 400);
      }
    }

    if (request.method === "GET" && (path === "/stats" || path === "/")) {
      return jsonResp(await getCounts(env));
    }

    if (request.method === "GET" && path === "/badge.json") {
      const { online, playing } = await getCounts(env);
      const msg = playing > 0
        ? `${playing} jogando · ${online} online`
        : `${online} online`;
      return jsonResp({
        schemaVersion: 1,
        label: "Ao Vivo",
        message: msg,
        color: playing > 0 ? "22C55E" : (online > 0 ? "0EA5E9" : "64748B"),
      });
    }

    return jsonResp({ error: "not found" }, 404);
  },
};
