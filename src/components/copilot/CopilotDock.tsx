'use client';

/**
 * The copilot chat dock (bottom-left). Two modes:
 *  - LLM agent loop (server inference + browser-side tool execution)
 *  - Local expert (deterministic, data-first briefings; always available)
 */

import { useEffect, useRef, useState } from 'react';
import { host } from '@/lib/engine/host';
import { executeTool, parseToolCalls } from './tools';
import { localExpertAnswer } from './localExpert';

interface Msg {
  role: 'user' | 'assistant';
  content: string;
}

const SUGGESTIONS = ['世界状态如何？', '分析最近的战争与外交', '哪个文明最强？', '神经学习系统的真实表现？'];

export default function CopilotDock() {
  const [open, setOpen] = useState(false);
  const [mode, setMode] = useState<'llm' | 'local'>('llm');
  const [busy, setBusy] = useState(false);
  const [messages, setMessages] = useState<Msg[]>([]);
  const [input, setInput] = useState('');
  const [llmAvailable, setLlmAvailable] = useState<boolean | null>(null);
  const listRef = useRef<HTMLDivElement>(null);

  // probe LLM availability once (static deployments have no /api)
  useEffect(() => {
    fetch('/api/copilot', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ messages: [{ role: 'user', content: 'ping' }] }),
    })
      .then((r) => setLlmAvailable(r.ok))
      .catch(() => setLlmAvailable(false));
  }, []);

  useEffect(() => {
    listRef.current?.scrollTo({ top: listRef.current.scrollHeight });
  }, [messages, busy]);

  const send = async (text?: string) => {
    const content = (text ?? input).trim();
    if (!content || busy) return;
    setInput('');
    setBusy(true);
    if (!open) setOpen(true);
    setMessages((m) => [...m, { role: 'user', content }]);

    try {
      if (mode === 'local' || llmAvailable === false) {
        const reply = localExpertAnswer(content);
        setMessages((m) => [...m, { role: 'assistant', content: reply }]);
      } else {
        await agentLoop(content, (assistantMsg) => {
          setMessages((m) => [...m, assistantMsg]);
        });
      }
    } catch (e) {
      setMessages((m) => [
        ...m,
        {
          role: 'assistant',
          content: `⚠️ LLM 不可用（${e instanceof Error ? e.message : '网络错误'}），已切换到本地专家模式。`,
        },
        { role: 'assistant', content: localExpertAnswer(content) },
      ]);
      setLlmAvailable(false);
    } finally {
      setBusy(false);
    }
  };

  /** The agent loop: LLM ↔ tools (executed on the live engine). */
  const agentLoop = async (userText: string, onAssistant: (m: Msg) => void) => {
    const history: Msg[] = [...messages, { role: 'user', content: userText }];
    for (let round = 0; round < 5; round++) {
      const res = await fetch('/api/copilot', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ messages: history.slice(-24) }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const { content } = await res.json();

      const calls = parseToolCalls(content ?? '');
      if (!calls) {
        onAssistant({ role: 'assistant', content: content ?? '…' });
        return;
      }
      // execute all requested tools against the live engine
      const results = calls.map((c) => executeTool(c));
      history.push({ role: 'assistant', content: JSON.stringify(calls) });
      history.push({
        role: 'user',
        content:
          'TOOL_RESULT: ' +
          JSON.stringify(results).slice(0, 24000) +
          '\n（基于以上真实引擎数据回答用户，不要再次输出工具 JSON）',
      });
    }
    onAssistant({ role: 'assistant', content: '（工具轮次超限，请缩小问题范围再试。）' });
  };

  return (
    <>
      {/* collapsed bubble */}
      {!open && (
        <button
          onClick={() => setOpen(true)}
          className="nx-panel absolute bottom-4 left-4 z-30 flex h-12 items-center gap-2 px-4 text-[13px] font-medium hover:brightness-110"
        >
          <span className="h-2 w-2 rounded-full bg-[var(--nx-accent)]" />
          研究副驾
          <span className="nx-chip">
            {mode === 'llm' && llmAvailable !== false ? 'LLM Agent' : '本地专家'}
          </span>
        </button>
      )}

      {open && (
        <div className="nx-panel absolute bottom-4 left-4 z-30 flex h-[min(52vh,460px)] w-[min(92vw,400px)] flex-col overflow-hidden">
          {/* header */}
          <div className="flex items-center gap-2 border-b border-[var(--nx-border)] px-3 py-2">
            <span className="h-2 w-2 rounded-full bg-[var(--nx-accent)]" />
            <span className="text-[13px] font-semibold">研究副驾 Copilot</span>
            <button
              onClick={() => setMode(mode === 'llm' ? 'local' : 'llm')}
              className={`nx-btn px-2 py-0.5 text-[10px] ${mode === 'local' ? 'nx-btn-active' : ''}`}
              title={
                llmAvailable === false
                  ? 'LLM 端点不可用（静态部署），本地专家始终可用'
                  : '切换 LLM Agent / 本地专家'
              }
            >
              {mode === 'llm' ? 'LLM Agent' : '本地专家'}
              {llmAvailable === false ? '（离线）' : ''}
            </button>
            <div className="flex-1" />
            <button onClick={() => setOpen(false)} className="nx-btn px-2 py-0.5" title="收起">
              ▾
            </button>
          </div>

          {/* messages */}
          <div ref={listRef} className="min-h-0 flex-1 space-y-2.5 overflow-y-auto px-3 py-3">
            {messages.length === 0 && (
              <div className="space-y-2">
                <div className="text-[11.5px] leading-5 text-[var(--nx-ink-dim)]">
                  我可以直接查询这个真实运行的涌现世界：文明、战争、编年史、三层学习系统的损失。问我任何研究问题。
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {SUGGESTIONS.map((s) => (
                    <button key={s} onClick={() => send(s)} className="nx-chip hover:text-[var(--nx-ink)]">
                      {s}
                    </button>
                  ))}
                </div>
              </div>
            )}
            {messages.map((m, i) => (
              <div
                key={i}
                className={`nx-fade max-w-[92%] rounded-xl px-3 py-2 text-[12px] leading-5 ${
                  m.role === 'user'
                    ? 'ml-auto bg-[rgba(224,179,84,0.14)] text-[var(--nx-ink)]'
                    : 'border border-[var(--nx-border)] bg-black/25'
                }`}
              >
                <Markdownish text={m.content} />
              </div>
            ))}
            {busy && (
              <div className="flex items-center gap-2 text-[11px] text-[var(--nx-ink-dim)]">
                <span className="inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-[var(--nx-accent)]" />
                正在查询引擎数据…
              </div>
            )}
          </div>

          {/* input */}
          <div className="flex gap-2 border-t border-[var(--nx-border)] p-2.5">
            <input
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && !e.nativeEvent.isComposing && send()}
              placeholder={mode === 'llm' ? '问任何研究问题…' : '本地专家：世界状态 / 战争 / 神经学习…'}
              className="min-w-0 flex-1 rounded-lg border border-[var(--nx-border)] bg-black/30 px-3 py-2 text-[12.5px] outline-none placeholder:text-[var(--nx-ink-dim)] focus:border-[var(--nx-accent)]"
            />
            <button
              onClick={() => send()}
              disabled={busy || !input.trim()}
              className="rounded-lg bg-[var(--nx-accent)] px-3.5 text-[12.5px] font-semibold text-[#10140f] disabled:opacity-50"
            >
              发送
            </button>
          </div>
        </div>
      )}
    </>
  );
}

/** minimal markdown renderer: **bold**, `-` lists, line breaks */
function Markdownish({ text }: { text: string }) {
  return (
    <div>
      {text.split('\n').map((line, i) => {
        const parts = line.split(/(\*\*[^*]+\*\*)/g).map((p, j) =>
          p.startsWith('**') && p.endsWith('**') ? (
            <b key={j}>{p.slice(2, -2)}</b>
          ) : (
            <span key={j}>{p}</span>
          ),
        );
        return (
          <div key={i} className={line.startsWith('-') ? 'pl-1' : undefined}>
            {parts}
          </div>
        );
      })}
    </div>
  );
}
