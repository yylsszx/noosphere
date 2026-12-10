'use client';

/**
 * The smart side dock: chronicle, civilization inspector, metric dashboard,
 * neural laboratory (live, REAL loss curves), and world parameters.
 */

import { useMemo, useState, useEffect, useRef } from 'react';
import { host } from '@/lib/engine/host';
import { useUi, useSnapshot, tickToDate } from '@/hooks/useHost';
import { civColor } from '@/lib/engine/colors';
import { eventIcon } from '@/components/hud/Hud';

type Tab = 'chronicle' | 'civs' | 'metrics' | 'neural' | 'world';

const TABS: Array<{ id: Tab; label: string; icon: string }> = [
  { id: 'chronicle', label: '编年史', icon: '📜' },
  { id: 'civs', label: '文明', icon: '🏛' },
  { id: 'metrics', label: '指标', icon: '📈' },
  { id: 'neural', label: '神经', icon: '🧠' },
  { id: 'world', label: '世界', icon: '⚙' },
];

export default function PanelsDock() {
  const [tab, setTab] = useState<Tab>('chronicle');
  const [open, setOpen] = useState(true);
  const ui = useUi();

  if (!ui.ready) return null;

  return (
    <div className="absolute right-3 top-[70px] bottom-3 z-20 flex" style={{ width: open ? 368 : 44 }}>
      {!open && (
        <button
          onClick={() => setOpen(true)}
          className="nx-panel h-11 w-11 text-lg leading-none text-[var(--nx-ink-dim)] hover:text-[var(--nx-ink)]"
          title="展开面板"
        >
          ◀
        </button>
      )}
      {open && (
        <div className="nx-panel flex w-full flex-col overflow-hidden">
          <div className="flex items-center gap-1 border-b border-[var(--nx-border)] p-2">
            {TABS.map((t) => (
              <button
                key={t.id}
                onClick={() => setTab(t.id)}
                className={`nx-btn flex-1 ${tab === t.id ? 'nx-btn-active' : ''}`}
              >
                {t.icon} {t.label}
              </button>
            ))}
            <button
              onClick={() => setOpen(false)}
              className="nx-btn px-2 py-1"
              title="收起"
            >
              ▶
            </button>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto p-3">
            {tab === 'chronicle' && <ChronicleTab />}
            {tab === 'civs' && <CivsTab />}
            {tab === 'metrics' && <MetricsTab />}
            {tab === 'neural' && <NeuralTab />}
            {tab === 'world' && <WorldTab />}
          </div>
        </div>
      )}
    </div>
  );
}

/* ============================== CHRONICLE ============================== */

function ChronicleTab() {
  const snap = useSnapshot();
  const [all, setAll] = useState<Array<any>>([]);
  const feedRef = useRef<HTMLDivElement>(null);

  // accumulate events (snap.events are the newest 48 since last fetch)
  useEffect(() => {
    setAll((prev) => {
      const seen = new Set(prev.map((e) => e.seq));
      const fresh = (snap?.events ?? []).filter((e) => !seen.has(e.seq));
      return fresh.length ? [...fresh.reverse(), ...prev].slice(0, 300) : prev;
    });
  }, [snap?.events]);

  const digest = useMemo(() => all.filter((e) => e.sev >= 0.55).slice(0, 12), [all]);

  return (
    <div className="flex h-full flex-col gap-3">
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          大事记 · 高严重度
        </div>
        <div className="flex flex-wrap gap-1">
          {digest.length === 0 && (
            <span className="text-[11px] text-[var(--nx-ink-dim)]">尚无重大事件</span>
          )}
          {digest.map((e) => (
            <span key={e.seq} className="nx-chip">
              {eventIcon(e.kind)} {e.text.length > 18 ? e.text.slice(0, 18) + '…' : e.text}
            </span>
          ))}
        </div>
      </div>
      <div className="text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
        全部事件（点击定位）
      </div>
      <div ref={feedRef} className="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
        {all.length === 0 && (
          <div className="text-[11px] text-[var(--nx-ink-dim)]">等待历史发生…</div>
        )}
        {all.map((e) => (
          <button
            key={e.seq}
            onClick={() => e.x > 0 && host.focusOn(e.x, e.y, 8)}
            className="nx-fade flex w-full items-start gap-2 rounded-lg border border-transparent px-2 py-1 text-left hover:border-[var(--nx-border)]"
          >
            <span className="mt-[1px] text-[11px]">{eventIcon(e.kind)}</span>
            <span className="min-w-0 flex-1">
              <span className="block text-[11.5px] leading-5">{e.text}</span>
              <span className="block text-[10px] tabular-nums text-[var(--nx-ink-dim)]">
                {tickToDate(e.tick)}
              </span>
            </span>
            {e.sev >= 0.6 && (
              <span className="mt-1 h-1.5 w-1.5 shrink-0 rounded-full bg-[#d96459]" />
            )}
          </button>
        ))}
      </div>
    </div>
  );
}

/* ============================= CIVILIZATIONS ============================ */

const STRATEGY_ZH = ['拓殖', '研究', '军事', '贸易', '文化', '民生'];

function CivsTab() {
  const snap = useSnapshot();
  const ui = useUi();
  const selected = ui.selection?.type === 'civ' ? ui.selection.id : null;

  if (selected !== null) {
    return <CivDetail civId={selected} />;
  }

  return (
    <div className="space-y-2">
      {(snap?.civs ?? []).map((c) => (
        <button
          key={c.id}
          onClick={() => {
            host.select({ type: 'civ', id: c.id });
            const pos = host.civCapitalPos(c.id);
            if (pos) host.focusOn(pos[0], pos[1], 9);
          }}
          className={`w-full rounded-xl border p-3 text-left transition ${
            c.alive
              ? 'border-[var(--nx-border)] hover:border-[rgba(240,234,216,0.35)]'
              : 'border-[var(--nx-border)] opacity-45'
          }`}
        >
          <div className="flex items-center gap-2">
            <span
              className="h-3 w-3 rounded-full"
              style={{ background: civColor(c.color) }}
            />
            <span className="text-[13px] font-medium">{c.name}</span>
            {!c.alive && <span className="nx-chip">已消亡</span>}
            {c.religion && <span className="nx-chip">✨ {c.religion}</span>}
          </div>
          <div className="mt-2 grid grid-cols-4 gap-2 text-[11px] tabular-nums text-[var(--nx-ink-dim)]">
            <div>人口 {fmt(c.pop, 0)}</div>
            <div>聚落 {c.settlements}</div>
            <div>科技 {c.tech.toFixed(1)}</div>
            <div>领土 {c.territory}</div>
          </div>
          <div className="mt-2 flex items-center gap-2">
            <span className="nx-chip">国策 · {c.strategyZh}</span>
            <span className="text-[10px] text-[var(--nx-ink-dim)]">
              RL 损失 {fmt(c.policyLoss, 3)}
            </span>
          </div>
        </button>
      ))}
    </div>
  );
}

function CivDetail({ civId }: { civId: number }) {
  const [tick, setTick] = useState(0);
  const snap = useSnapshot();
  const detail = useMemo(() => {
    // refresh detail on every snapshot
    void snap;
    void tick;
    return host.detailCiv(civId);
  }, [snap, civId, tick]);

  useEffect(() => {
    const t = setInterval(() => setTick((x) => x + 1), 2500);
    return () => clearInterval(t);
  }, []);

  if (!detail) return <div className="text-xs text-[var(--nx-ink-dim)]">加载中…</div>;
  const axes = ['开放', '尚武', '虔信', '创新', '集权', '凝聚'];

  return (
    <div className="space-y-4">
      <button onClick={() => host.select(null)} className="nx-btn">
        ← 返回文明列表
      </button>

      <div className="flex items-center gap-2">
        <span className="h-4 w-4 rounded-full" style={{ background: civColor(detail.color) }} />
        <span className="text-lg font-semibold">{detail.name}</span>
        {!detail.alive && <span className="nx-chip">已消亡</span>}
      </div>

      <div className="grid grid-cols-3 gap-2 text-center text-[11px]">
        <Stat label="综合评分" value={fmt(detail.score, 1)} />
        <Stat label="科技平均" value={detail.tech.avg.toFixed(2)} />
        <Stat label="RL 回报" value={fmt(detail.lastReturn, 2)} />
      </div>

      {/* strategy vector (policy net output) */}
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          策略网络输出 π(a|s) — 当前：{detail.strategyZh}
        </div>
        <div className="space-y-1">
          {STRATEGY_ZH.map((label, i) => (
            <div key={label} className="flex items-center gap-2">
              <span className="w-8 text-[10px] text-[var(--nx-ink-dim)]">{label}</span>
              <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-white/8">
                <div
                  className="h-full rounded-full"
                  style={{
                    width: `${(detail.strategy[i] * 100).toFixed(0)}%`,
                    background: civColor(detail.color),
                  }}
                />
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* culture radar as bars */}
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          文化基因（文化向量，-1 … +1）
        </div>
        <div className="space-y-1">
          {axes.map((label, i) => {
            const v = detail.culture.values[i] ?? 0;
            return (
              <div key={label} className="flex items-center gap-2">
                <span className="w-8 text-[10px] text-[var(--nx-ink-dim)]">{label}</span>
                <div className="relative h-1.5 flex-1 rounded-full bg-white/8">
                  <div className="absolute inset-y-0 left-1/2 w-px bg-white/20" />
                  <div
                    className="absolute inset-y-0 rounded-full"
                    style={{
                      left: v >= 0 ? '50%' : `${50 + v * 50}%`,
                      width: `${Math.abs(v) * 50}%`,
                      background: v >= 0 ? '#7fae8a' : '#d96459',
                    }}
                  />
                </div>
                <span className="w-8 text-right text-[10px] tabular-nums text-[var(--nx-ink-dim)]">
                  {v.toFixed(2)}
                </span>
              </div>
            );
          })}
        </div>
      </div>

      {/* tech tree */}
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          科技树（政策网络的研究方向偏好驱动）
        </div>
        <div className="grid grid-cols-2 gap-x-3 gap-y-1">
          {['农业', '工具', '军事', '治理', '医学', '航海', '天文', '文字', '冶金', '能源'].map(
            (label, i) => (
              <div key={label} className="flex items-center gap-2">
                <span className="w-7 text-[10px] text-[var(--nx-ink-dim)]">{label}</span>
                <div className="h-1 flex-1 overflow-hidden rounded-full bg-white/8">
                  <div
                    className="h-full rounded-full bg-[var(--nx-accent)]"
                    style={{ width: `${(detail.tech.levels[i] ?? 0) * 10}%` }}
                  />
                </div>
                <span className="w-6 text-right text-[10px] tabular-nums text-[var(--nx-ink-dim)]">
                  {Math.floor(detail.tech.levels[i] ?? 0)}
                </span>
              </div>
            ),
          )}
        </div>
      </div>

      {/* settlements */}
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          聚落（{detail.settlements.length}）
        </div>
        <div className="space-y-1">
          {detail.settlements.map((s: any) => (
            <button
              key={s.id}
              onClick={() => {
                host.select({ type: 'settlement', id: s.id });
                host.focusOn(s.x, s.y, 10);
              }}
              className="flex w-full items-center justify-between rounded-lg border border-transparent px-2 py-1 text-left hover:border-[var(--nx-border)]"
            >
              <span className="text-[11.5px]">{s.name}</span>
              <span className="text-[10px] tabular-nums text-[var(--nx-ink-dim)]">
                {fmt(s.pop, 0)} 人
              </span>
            </button>
          ))}
        </div>
      </div>

      {/* relations */}
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          外交关系
        </div>
        <div className="space-y-1">
          {detail.relations.map((r: any) => (
            <div key={r.other} className="flex items-center justify-between text-[11px]">
              <span>{r.otherName}</span>
              <span
                style={{
                  color:
                    r.state === 0
                      ? '#d96459'
                      : r.state === 4
                        ? '#7fae8a'
                        : 'var(--nx-ink-dim)',
                }}
              >
                {['交战', '敌对和局', '中立', '友好', '同盟'][r.state] ?? '中立'}
                <span className="ml-2 text-[10px] tabular-nums text-[var(--nx-ink-dim)]">
                  信任 {r.trust.toFixed(2)}
                </span>
              </span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg border border-[var(--nx-border)] px-2 py-1.5">
      <div className="text-[9px] text-[var(--nx-ink-dim)]">{label}</div>
      <div className="text-[13px] font-semibold tabular-nums">{value}</div>
    </div>
  );
}

/* =============================== METRICS =============================== */

const METRIC_META: Record<string, { label: string; color: string; fmt: (v: number) => string }> = {
  population: { label: '总人口', color: '#7fae8a', fmt: (v) => fmt(v, 0) },
  territory: { label: '总领土', color: '#b0a05a', fmt: (v) => fmt(v, 0) },
  tech: { label: '平均科技', color: '#e0b354', fmt: (v) => v.toFixed(2) },
  wealth: { label: '总财富', color: '#c9a66b', fmt: (v) => fmt(v, 0) },
  war_intensity: { label: '战争对数', color: '#d96459', fmt: (v) => fmt(v, 0) },
  trade: { label: '贸易密度', color: '#8fb3c9', fmt: (v) => v.toFixed(2) },
  integration: { label: '整合指数', color: '#e0b354', fmt: (v) => v.toFixed(3) },
  pop_civs: { label: '文明数', color: '#9aa6a0', fmt: (v) => fmt(v, 0) },
};

function MetricsTab() {
  const snap = useSnapshot();
  const [civSel, setCivSel] = useState<number>(-1);
  const [tick, setTick] = useState(0);

  useEffect(() => {
    const t = setInterval(() => setTick((x) => x + 1), 2500);
    return () => clearInterval(t);
  }, []);

  const metrics = useMemo(() => {
    void snap;
    void tick;
    return host.metrics();
  }, [snap, tick]);

  if (!metrics) return <div className="text-xs text-[var(--nx-ink-dim)]">采集中…</div>;

  const global = metrics.global as Record<string, number[]>;
  const civMetrics =
    civSel >= 0 ? ((metrics.civs[civSel] ?? {}) as Record<string, number[]>) : null;

  return (
    <div className="space-y-4">
      {Object.entries(METRIC_META).map(([key, meta]) => {
        const series = civMetrics ? civMetrics[key] : global[key];
        if (!series || series.length === 0) return null;
        const current = series[series.length - 1];
        return (
          <div key={key}>
            <div className="mb-1 flex items-baseline justify-between">
              <span className="text-[11px] text-[var(--nx-ink-dim)]">
                {meta.label}
                {civMetrics && ' · ' + (snap?.civs.find((c) => c.id === civSel)?.name ?? '')}
              </span>
              <span className="text-[12px] font-semibold tabular-nums" style={{ color: meta.color }}>
                {meta.fmt(current)}
              </span>
            </div>
            <Sparkline series={series} color={meta.color} height={34} />
          </div>
        );
      })}
      <div className="border-t border-[var(--nx-border)] pt-3">
        <div className="mb-2 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          按文明查看
        </div>
        <div className="flex flex-wrap gap-1">
          <button
            onClick={() => setCivSel(-1)}
            className={`nx-chip ${civSel === -1 ? 'nx-tab-active' : ''}`}
          >
            全球
          </button>
          {(snap?.civs ?? []).map((c) => (
            <button
              key={c.id}
              onClick={() => setCivSel(c.id)}
              className={`nx-chip ${civSel === c.id ? 'nx-tab-active' : ''}`}
            >
              <span
                className="mr-1 inline-block h-1.5 w-1.5 rounded-full align-middle"
                style={{ background: civColor(c.color) }}
              />
              {c.name}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

function Sparkline({
  series,
  color,
  height = 40,
}: {
  series: number[];
  color: string;
  height?: number;
}) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const w = canvas.clientWidth;
    canvas.width = w * dpr;
    canvas.height = height * dpr;
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, height);

    if (series.length < 2) return;
    const min = Math.min(...series);
    const max = Math.max(...series);
    const range = max - min || 1;
    const step = w / (series.length - 1);

    // area
    ctx.beginPath();
    ctx.moveTo(0, height);
    series.forEach((v, i) => {
      ctx.lineTo(i * step, height - ((v - min) / range) * (height - 4) - 2);
    });
    ctx.lineTo(w, height);
    ctx.closePath();
    const grad = ctx.createLinearGradient(0, 0, 0, height);
    grad.addColorStop(0, color + '44');
    grad.addColorStop(1, color + '05');
    ctx.fillStyle = grad;
    ctx.fill();

    // line
    ctx.beginPath();
    series.forEach((v, i) => {
      const y = height - ((v - min) / range) * (height - 4) - 2;
      if (i === 0) ctx.moveTo(0, y);
      else ctx.lineTo(i * step, y);
    });
    ctx.strokeStyle = color;
    ctx.lineWidth = 1.5;
    ctx.stroke();
  }, [series, color, height]);

  return <canvas ref={ref} className="w-full" style={{ height }} />;
}

/* ============================== NEURAL LAB ============================= */

function NeuralTab() {
  const snap = useSnapshot();
  const [tick, setTick] = useState(0);
  useEffect(() => {
    const t = setInterval(() => setTick((x) => x + 1), 2000);
    return () => clearInterval(t);
  }, []);

  const neural = useMemo(() => {
    void snap;
    void tick;
    return host.getSnapshot()?.neural;
  }, [snap, tick]);

  if (!neural) return null;
  const ACTION_ZH = ['休息', '采集', '耕作', '工坊', '贸易', '战斗', '研学', '迁徙'];

  return (
    <div className="space-y-4">
      {/* proof panel */}
      <div className="rounded-xl border border-[rgba(224,179,84,0.35)] bg-[rgba(224,179,84,0.06)] p-3">
        <div className="flex items-center gap-2 text-[12px] font-semibold text-[var(--nx-accent)]">
          🧠 真实学习 · 证明
        </div>
        <p className="mt-1.5 text-[11px] leading-5 text-[var(--nx-ink-dim)]">
          全系统 <b className="text-[var(--nx-ink)]">{neural.proof.totalParameters.toLocaleString()}</b>{' '}
          个参数，梯度经数值微分校验（<code className="text-[10px]">cargo test</code> 的
          gradient-check）。方法：{neural.proof.method}
        </p>
        <div className="mt-2 grid grid-cols-3 gap-2 text-center">
          <Stat label="元网络损失(现在)" value={fmt(neural.proof.metaLossNow, 5)} />
          <Stat label="元网络损失(早期)" value={fmt(neural.proof.metaLossEarly, 5)} />
          <Stat label="训练步数" value={fmt(neural.meta.steps, 0)} />
        </div>
      </div>

      {/* meta network */}
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          全球元网络（Noosphere Meta-Net · 在线回归）
        </div>
        <Sparkline
          series={host.engine?.neuralDetail(neural.civs[0]?.id ?? 0)?.metaLossCurve ?? []}
          color="#e0b354"
          height={40}
        />
        <div className="mt-1 flex flex-wrap gap-1">
          {['人口变化', '创新速度', '冲突风险', '整合趋势', '崩溃风险', '联系强度'].map(
            (label, i) => {
              const v = neural.meta.forecast[i] ?? 0;
              return (
                <span key={label} className="nx-chip">
                  {label} {v.toFixed(2)}
                </span>
              );
            },
          )}
        </div>
      </div>

      {/* per-civ policy nets */}
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          文明策略网络（REINFORCE 策略梯度强化学习）
        </div>
        <div className="space-y-2">
          {neural.civs.map((c) => {
            const color = civColor(snap?.civs.find((x) => x.id === c.id)?.color ?? 0x808080);
            const maxProb = Math.max(...c.probs);
            return (
              <div key={c.id} className="rounded-xl border border-[var(--nx-border)] p-2.5">
                <div className="flex items-center justify-between">
                  <span className="flex items-center gap-1.5 text-[12px] font-medium">
                    <span className="h-2 w-2 rounded-full" style={{ background: color }} />
                    {c.name}
                  </span>
                  <span className="text-[10px] tabular-nums text-[var(--nx-ink-dim)]">
                    熵 {c.policyEntropy.toFixed(2)} · |∇| {c.policyGradNorm.toFixed(2)}
                  </span>
                </div>
                <div className="mt-1.5 flex h-3 overflow-hidden rounded-full">
                  {c.probs.map((p, i) => (
                    <div
                      key={i}
                      title={`${STRATEGY_ZH[i]} ${(p * 100).toFixed(1)}%`}
                      style={{ width: `${p * 100}%`, background: strategyColor(i) }}
                      className="h-full"
                    />
                  ))}
                </div>
                <div className="mt-1 flex items-center justify-between text-[10px] text-[var(--nx-ink-dim)]">
                  <span>
                    主导策略：{STRATEGY_ZH[maxProb === Math.max(...c.probs) ? c.probs.indexOf(maxProb) : 0]}
                    （{(maxProb * 100).toFixed(0)}%）
                  </span>
                  <span className="tabular-nums">策略损失 {fmt(c.policyLoss, 3)}</span>
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* individuals */}
      <div>
        <div className="mb-1 text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          个体层 · EXP3 在线老虎机（{neural.individuals.count} 人）
        </div>
        <div className="mb-1 flex h-3 overflow-hidden rounded-full">
          {neural.individuals.actionMix.map((v, i) => (
            <div key={i} title={`${ACTION_ZH[i]} ${(v * 100).toFixed(1)}%`} style={{ width: `${v * 100}%`, background: actionColor(i) }} className="h-full" />
          ))}
        </div>
        <div className="text-[10px] text-[var(--nx-ink-dim)]">
          平均决策熵 {neural.individuals.meanEntropy.toFixed(3)}（下降 = 个体在真实经验中收敛于有效行为）
        </div>
        <div className="mt-1 flex flex-wrap gap-1">
          {ACTION_ZH.map((label, i) => (
            <span key={label} className="nx-chip">
              <span
                className="mr-1 inline-block h-1.5 w-1.5 rounded-full align-middle"
                style={{ background: actionColor(i) }}
              />
              {label}
            </span>
          ))}
        </div>
      </div>
    </div>
  );
}

function strategyColor(i: number): string {
  return ['#8fb3c9', '#e0b354', '#d96459', '#c9a66b', '#b48ec9', '#7fae8a'][i] ?? '#888';
}
function actionColor(i: number): string {
  return ['#9aa6a0', '#7fae8a', '#b0a05a', '#c9a66b', '#8fb3c9', '#d96459', '#e0b354', '#b48ec9'][i] ?? '#888';
}

/* ================================ WORLD ================================ */

function WorldTab() {
  const ui = useUi();
  const [maxAgents, setMaxAgents] = useState(4000);
  const [war, setWar] = useState(1);
  const [trade, setTrade] = useState(1);
  const [founding, setFounding] = useState(1);

  return (
    <div className="space-y-5">
      <div>
        <div className="text-[10px] tracking-wider text-[var(--nx-ink-dim)]">世界参数（实时）</div>
        <div className="mt-3 space-y-4">
          <Slider
            label={`个体模拟上限：${maxAgents}`}
            min={500}
            max={8000}
            step={200}
            value={maxAgents}
            onChange={(v) => {
              setMaxAgents(v);
              host.engine?.setParam(10, v);
            }}
          />
          <Slider
            label={`战争倾向系数：${war.toFixed(1)}×`}
            min={0}
            max={3}
            step={0.1}
            value={war}
            onChange={(v) => {
              setWar(v);
              host.engine?.setParam(12, v);
            }}
          />
          <Slider
            label={`贸易形成系数：${trade.toFixed(1)}×`}
            min={0}
            max={3}
            step={0.1}
            value={trade}
            onChange={(v) => {
              setTrade(v);
              host.engine?.setParam(13, v);
            }}
          />
          <Slider
            label={`拓殖速率系数：${founding.toFixed(1)}×`}
            min={0}
            max={3}
            step={0.1}
            value={founding}
            onChange={(v) => {
              setFounding(v);
              host.engine?.setParam(11, v);
            }}
          />
        </div>
      </div>

      <div className="border-t border-[var(--nx-border)] pt-4">
        <div className="text-[10px] tracking-wider text-[var(--nx-ink-dim)]">
          关于这个世界
        </div>
        <div className="mt-2 space-y-1 text-[11px] text-[var(--nx-ink-dim)]">
          <div>种子：{ui.seed}（同种子完全复现）</div>
          <div>引擎：Rust → WebAssembly（无外部依赖）</div>
          <div>世界：256×256 地形格 · 15 生物群系 · 河流与气候漂移</div>
          <div>层级：EXP3 个体 → REINFORCE 文明 → 全球回归元网络</div>
        </div>
      </div>

      <div className="border-t border-[var(--nx-border)] pt-4">
        <div className="text-[11px] leading-5 text-[var(--nx-ink-dim)]">
          在浏览器控制台输入 <code className="text-[var(--nx-ink)]">noosphere</code>{' '}
          可直接访问引擎全部底层 API（开放所有底层）。
        </div>
      </div>
    </div>
  );
}

function Slider({
  label,
  min,
  max,
  step,
  value,
  onChange,
}: {
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  onChange: (v: number) => void;
}) {
  return (
    <label className="block">
      <span className="text-[11px] text-[var(--nx-ink)]">{label}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="mt-1.5 w-full"
      />
    </label>
  );
}

function fmt(v: number, digits = 0): string {
  if (!isFinite(v)) return '—';
  if (Math.abs(v) >= 1e6) return (v / 1e6).toFixed(1) + 'M';
  if (Math.abs(v) >= 1e4) return (v / 1e3).toFixed(1) + 'k';
  return v.toLocaleString('zh-CN', { maximumFractionDigits: digits, minimumFractionDigits: digits });
}
