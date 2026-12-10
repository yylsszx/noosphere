/**
 * Copilot tools: every tool executes in the browser against the LIVE engine
 * (the simulation runs client-side in wasm). The LLM never fabricates data
 * — it requests these and gets ground truth.
 */

import { host } from '@/lib/engine/host';
import { SPEEDS } from '@/lib/engine/host';

export interface ToolCall {
  tool: string;
  args: Record<string, any>;
}

export function parseToolCalls(text: string): ToolCall[] | null {
  // The model replies with ONLY a JSON array of tool calls when it needs data.
  const trimmed = text.trim();
  if (!trimmed.startsWith('[')) return null;
  try {
    const parsed = JSON.parse(trimmed);
    if (!Array.isArray(parsed)) return null;
    const calls = parsed.filter(
      (c) => c && typeof c.tool === 'string' && c.args && typeof c.args === 'object',
    );
    return calls.length > 0 ? calls : null;
  } catch {
    return null;
  }
}

export function executeTool(call: ToolCall): any {
  const { tool, args } = call;
  try {
    switch (tool) {
      case 'get_status':
        return host.getSnapshot()?.status ?? { error: 'engine not ready' };
      case 'get_civilizations':
        return host.getSnapshot()?.civs ?? [];
      case 'get_civilization_detail':
        return host.detailCiv(Number(args.id ?? 0));
      case 'get_recent_events':
        return host.engine?.events(0, Math.min(50, Number(args.limit ?? 12))) ?? [];
      case 'get_big_history':
        return host.digest(Math.min(30, Number(args.limit ?? 8)));
      case 'get_neural_status':
        return host.getSnapshot()?.neural ?? { error: 'not ready' };
      case 'get_relations':
        return host.getSnapshot()?.relations ?? {};
      case 'focus_on':
        host.focusOn(Number(args.x ?? 128), Number(args.y ?? 128), Number(args.zoom ?? 8));
        return { ok: true, focused: [args.x ?? 128, args.y ?? 128] };
      case 'set_speed': {
        const s = Math.max(0, Math.min(5, Number(args.speed ?? 1)));
        host.setSpeed(s as 0 | 1 | 2 | 3 | 4 | 5);
        return { ok: true, speed: s, ticksPerSecond: SPEEDS[s] };
      }
      default:
        return { error: `unknown tool: ${tool}` };
    }
  } catch (e) {
    return { error: e instanceof Error ? e.message : String(e) };
  }
}
