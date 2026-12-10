'use client';

/**
 * Floating inspector card for the selected entity (agent / settlement),
 * bottom-right above the panels dock. Shows live engine data.
 */

import { useEffect, useMemo, useState } from 'react';
import { host } from '@/lib/engine/host';
import { useUi } from '@/hooks/useHost';
import { civColor } from '@/lib/engine/colors';

const ACTION_ZH = ['休息', '采集', '耕作', '工坊', '贸易', '战斗', '研学', '迁徙'];
const ROLE_ZH = ['孩童', '采集者', '农人', '工匠', '商旅', '战士', '学者', '长者'];

export default function SelectionCard() {
  const ui = useUi();
  const [, force] = useState(0);

  useEffect(() => {
    const t = setInterval(() => force((x) => x + 1), 500);
    return () => clearInterval(t);
  }, []);

  const detail = useMemo(() => {
    void ui;
    if (!host.selection || !host.engine) return null;
    if (host.selection.type === 'agent') return { type: 'agent', data: host.detailAgent(host.selection.id) };
    if (host.selection.type === 'settlement')
      return { type: 'settlement', data: host.detailSettlement(host.selection.id) };
    return null;
  }, [ui.selection, ui, ]);

  if (!detail?.data) return null;
  const snap = host.getSnapshot();

  if (detail.type === 'agent') {
    const a = detail.data as any;
    const civ = snap?.civs.find((c) => c.id === a.civ);
    return (
      <div className="nx-panel absolute bottom-4 left-1/2 z-20 w-[min(92vw,380px)] -translate-x-1/2 p-3">
        <Header color={civ ? civColor(civ.color) : '#999'} title={`个体 #${a.id}`} sub={civ?.name} onClose={() => host.select(null)} />
        <div className="mt-2 grid grid-cols-4 gap-2 text-center">
          <Cell label="年龄" v={`${Math.floor(a.age / 52)} 岁`} />
          <Cell label="精力" v={`${(a.energy * 100).toFixed(0)}%`} />
          <Cell label="健康" v={`${(a.health * 100).toFixed(0)}%`} />
          <Cell label="职业" v={ROLE_ZH[roleIdx(a.role)]} />
        </div>
        <div className="mt-2 text-[11px] leading-5 text-[var(--nx-ink-dim)]">
          当前行为：{ACTION_ZH[actionIdx(a.action)]} · 一生采集 {a.foodGain.toFixed(2)} 粮 ·
          研学 {a.researchGain.toFixed(3)} · 伤害 {a.damageDealt.toFixed(2)}
        </div>
        <div className="mt-2">
          <div className="mb-1 text-[10px] text-[var(--nx-ink-dim)]">
            EXP3 学习到的行为策略（熵 {a.banditEntropy.toFixed(2)}）
          </div>
          <div className="flex h-2 overflow-hidden rounded-full">
            {a.banditProbs.map((p: number, i: number) => (
              <div key={i} title={`${ACTION_ZH[i]} ${(p * 100).toFixed(0)}%`} style={{ width: `${p * 100}%`, background: `hsl(${i * 44}, 45%, 55%)` }} className="h-full" />
            ))}
          </div>
        </div>
        <button
          onClick={() => {
            host.focusOn(a.x, a.y, 14);
          }}
          className="nx-btn mt-2 w-full"
        >
          🎯 镜头对准并跟随（F）
        </button>
      </div>
    );
  }

  const s = detail.data as any;
  const civ = snap?.civs.find((c) => c.id === s.civ);
  return (
    <div className="nx-panel absolute bottom-4 left-1/2 z-20 w-[min(92vw,380px)] -translate-x-1/2 p-3">
      <Header color={civ ? civColor(civ.color) : '#999'} title={s.name} sub={civ?.name} onClose={() => host.select(null)} />
      <div className="mt-2 grid grid-cols-4 gap-2 text-center">
        <Cell label="人口" v={Math.floor(s.pop).toLocaleString()} />
        <Cell label="粮仓" v={Math.floor(s.food).toLocaleString()} />
        <Cell label="财富" v={Math.floor(s.wealth).toLocaleString()} />
        <Cell label="类型" v={s.kind === 'capital' ? '首都' : s.kind === 'city' ? '城市' : s.kind === 'town' ? '城镇' : '村落'} />
      </div>
      {(s.danger > 0.1 || s.unrest > 0.1 || s.plague > 0.01) && (
        <div className="mt-2 flex gap-1">
          {s.danger > 0.1 && <span className="nx-chip text-[#d96459]">战火 {(s.danger * 100).toFixed(0)}%</span>}
          {s.unrest > 0.1 && <span className="nx-chip text-[#d96459]">骚乱 {(s.unrest * 100).toFixed(0)}%</span>}
          {s.plague > 0.01 && <span className="nx-chip text-[#d96459]">瘟疫 {(s.plague * 100).toFixed(0)}%</span>}
        </div>
      )}
      <div className="mt-2 flex flex-wrap gap-1">
        {['农场', '粮仓', '工坊', '书院', '神庙', '兵营'].map((label, i) =>
          s.buildings?.[i] ? (
            <span key={label} className="nx-chip">
              {label} ×{s.buildings[i]}
            </span>
          ) : null,
        )}
      </div>
    </div>
  );
}

function Header({ color, title, sub, onClose }: { color: string; title: string; sub?: string; onClose: () => void }) {
  return (
    <div className="flex items-center gap-2">
      <span className="h-3 w-3 rounded-full" style={{ background: color }} />
      <span className="text-[13px] font-semibold">{title}</span>
      {sub && <span className="text-[11px] text-[var(--nx-ink-dim)]">{sub}</span>}
      <div className="flex-1" />
      <button onClick={onClose} className="nx-btn px-2 py-0.5 text-[10px]">
        关闭
      </button>
    </div>
  );
}

function Cell({ label, v }: { label: string; v: string }) {
  return (
    <div className="rounded-lg border border-[var(--nx-border)] px-1.5 py-1">
      <div className="text-[9px] text-[var(--nx-ink-dim)]">{label}</div>
      <div className="text-[12px] font-semibold tabular-nums">{v}</div>
    </div>
  );
}

function actionIdx(action: string): number {
  return Math.max(0, ACTION_ZH.indexOf(action));
}
function roleIdx(role: string): number {
  const i = ROLE_ZH.indexOf(role);
  return i >= 0 ? i : 0;
}
