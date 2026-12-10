'use client';

import { useRef } from 'react';

export default function LaunchScreen({
  seedInput,
  setSeedInput,
  civCount,
  setCivCount,
  onLaunch,
  error,
  launching,
}: {
  seedInput: string;
  setSeedInput: (v: string) => void;
  civCount: number;
  setCivCount: (v: number) => void;
  onLaunch: () => void;
  error: string | null;
  launching: boolean;
}) {
  const inputRef = useRef<HTMLInputElement>(null);

  return (
    <div className="absolute inset-0 flex items-center justify-center bg-[#10140f]/70 backdrop-blur-sm">
      <div className="nx-panel w-[min(92vw,520px)] p-8 nx-fade">
        <div className="flex items-baseline gap-3">
          <div className="text-[11px] tracking-[0.3em] text-[var(--nx-accent)]">
            NOOSPHERE ENGINE
          </div>
          <div className="text-[11px] text-[var(--nx-ink-dim)]">v0.1 · Rust→WASM</div>
        </div>
        <h1 className="mt-3 text-3xl font-semibold tracking-wide">
          智慧圈 · 多文明纯涌现研究引擎
        </h1>
        <p className="mt-3 text-[13px] leading-6 text-[var(--nx-ink-dim)]">
          无预设剧本：部落、聚落、帝国与战争全部自下而上涌现。每个文明由
          <span className="text-[var(--nx-ink)]">真实的策略梯度强化学习</span>
          决定国策，全球系统由<span className="text-[var(--nx-ink)]">真实的在线回归元网络</span>
          持续学习——没有一处模拟的学习。
        </p>

        <div className="mt-6 grid grid-cols-2 gap-4">
          <label className="text-xs text-[var(--nx-ink-dim)]">
            世界种子（决定论：同种子 = 同历史）
            <input
              ref={inputRef}
              value={seedInput}
              onChange={(e) => setSeedInput(e.target.value.replace(/[^0-9]/g, ''))}
              className="mt-2 w-full rounded-lg border border-[var(--nx-border)] bg-black/30 px-3 py-2 text-sm text-[var(--nx-ink)] outline-none focus:border-[var(--nx-accent)]"
              placeholder="1337"
            />
          </label>
          <label className="text-xs text-[var(--nx-ink-dim)]">
            初始文明数量
            <select
              value={civCount}
              onChange={(e) => setCivCount(Number(e.target.value))}
              className="mt-2 w-full rounded-lg border border-[var(--nx-border)] bg-black/30 px-3 py-2 text-sm text-[var(--nx-ink)] outline-none focus:border-[var(--nx-accent)]"
            >
              {[3, 4, 5, 6, 8].map((n) => (
                <option key={n} value={n} className="bg-[#181d17]">
                  {n} 个文明
                </option>
              ))}
            </select>
          </label>
        </div>

        {error && (
          <div className="mt-4 rounded-lg border border-[#d96459]/40 bg-[#d96459]/10 px-3 py-2 text-xs text-[#d96459]">
            引擎启动失败：{error}
          </div>
        )}

        <button
          onClick={onLaunch}
          disabled={launching}
          className="mt-6 w-full rounded-xl bg-[var(--nx-accent)] px-4 py-3 text-sm font-semibold text-[#10140f] transition hover:brightness-110 disabled:opacity-60"
        >
          {launching ? '正在创生世界…' : '创生世界 · 开始观察'}
        </button>

        <p className="mt-4 text-[11px] leading-5 text-[var(--nx-ink-dim)]">
          快捷键：空格 暂停/继续 · 1-5 速度 · D 导演模式 · F 跟随选中 ·
          滚轮缩放 · 拖拽平移 · 点击选中
        </p>
      </div>
    </div>
  );
}
