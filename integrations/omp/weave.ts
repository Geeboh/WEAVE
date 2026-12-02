import type { ExtensionAPI } from "@oh-my-pi/pi-coding-agent";

const runtime = (): Record<string, string | undefined> => {
  const candidate: unknown = globalThis;
  if (typeof candidate !== "object" || candidate === null || !("process" in candidate)) return {};
  const process = candidate.process;
  if (typeof process !== "object" || process === null || !("env" in process)) return {};
  const env = process.env;
  if (typeof env !== "object" || env === null) return {};
  return Object.fromEntries(Object.entries(env).filter((entry): entry is [string, string] => typeof entry[1] === "string"));
};

async function request(path: string): Promise<{ status: number; body: unknown }> {
  const env = runtime();
  const response = await fetch(`${env.WEAVE_URL ?? "http://127.0.0.1:8767"}${path}`, {
    headers: env.WEAVE_TOKEN ? { Authorization: `Bearer ${env.WEAVE_TOKEN}` } : {},
  });
  const text = await response.text();
  let body: unknown;
  try { body = JSON.parse(text); } catch { body = { error: "WEAVE returned non-JSON output" }; }
  return { status: response.status, body };
}

function result(response: { status: number; body: unknown }) {
  return {
    content: [{ type: "text" as const, text: JSON.stringify(response.body) }],
    details: { status: response.status, source: "weave/api/v1" },
  };
}

export default function weaveExtension(pi: ExtensionAPI) {
  pi.setLabel("WEAVE");
  const z = pi.zod;
  pi.registerTool({
    name: "weave_status",
    label: "WEAVE status",
    description: "Read bounded authenticated WEAVE service status.",
    parameters: z.object({}),
    async execute() { return result(await request("/api/v1/status")); },
  });
  pi.registerTool({
    name: "weave_find",
    label: "WEAVE find",
    description: "Find eligible WEAVE assets with bounded summaries.",
    parameters: z.object({ query: z.string().max(512) }),
    async execute(_toolCallId, params) { return result(await request(`/api/v1/find?limit=3&max_payload_bytes=6144&text=${encodeURIComponent(params.query)}`)); },
  });
  pi.registerTool({
    name: "weave_assess",
    label: "WEAVE assess",
    description: "Read-only bounded WEAVE assessment.",
    parameters: z.object({ root: z.string().max(512).optional() }),
    async execute(_toolCallId, params) { return result(await request(params.root ? `/api/v1/assess?root=${encodeURIComponent(params.root)}` : "/api/v1/assess")); },
  });
  pi.registerCommand("weave", {
    description: "Run a bounded WEAVE operation.",
    handler: async (args, ctx) => {
      const command = args.trim().split(/\s+/, 1)[0] || "status";
      const path = command === "find" ? `/api/v1/find?limit=3&max_payload_bytes=6144&text=${encodeURIComponent(args.trim().slice(5))}` : "/api/v1/status";
      const response = await request(path);
      ctx.ui.notify(`WEAVE ${command}: ${response.status}`, response.status < 400 ? "info" : "warning");
    },
  });
}
