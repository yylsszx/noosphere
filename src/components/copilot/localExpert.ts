/**
 * The Local Expert: a fully client-side research analyst. Deterministic,
 * dependency-free, honest about its nature — it assembles REAL engine data
 * into research briefings without an LLM. Used when the LLM endpoint is
 * unavailable (static deployments) or when the user prefers local mode.
 *
 * It is not a language model; it is a data-first briefing engine with
 * intent matching. Every number in its answers comes from the engine.
 */

import { host } from '@/lib/engine/host';
import { tickToDate } from '@/hooks/useHost';

const fmt = (v: number, d = 0) =>
  isFinite(v) ? v.toLocaleString('zh-CN', { maximumFractionDigits: d }) : '—';

export function localExpertAnswer(question: string): string {
  const snap = host.getSnapshot();
  if (!snap) return '引擎尚未就绪。';
  const q = question.toLowerCase();
  const { status, civs, neural, stage, relations } = snap;

  const has = (...keys: string[]) => keys.some((k) => q.includes(k));

  // --- intents ---
  if (has('状态', '概览', '怎么样', '现状', '整体', 'status', '总结', '汇报')) {
    return [
      `**世界概览** · ${tickToDate(status.tick)}`,
      `- 人口 **${fmt(status.population)}**，文明 ${status.civsAlive} 个，聚落 ${status.settlements} 座`,
      `- 演化阶段：**${stage.stageZh}**（整合指数 ${(stage.index * 100).toFixed(1)}%，下一阶段 ${(stage.progressNext * 100).toFixed(0)}%）`,
      `- 学习系统：元网络损失 ${neural.meta.loss.toPrecision(3)}（${neural.meta.steps} 步真实训练），全系统 ${neural.proof.totalParameters} 参数`,
      `- 最强文明：${strongest(civs)}`,
    ].join('\n');
  }

  if (has('事件', '历史', '编年史', '发生了什么', '大事')) {
    const evs = host.engine?.events(0, 8) ?? [];
    if (evs.length === 0) return '编年史暂无记录。';
    return [
      '**最近大事**（点击编年史面板可定位地图）',
      ...evs.map((e) => `- ${tickToDate(e.tick)}：${e.text}`),
    ].join('\n');
  }

  if (has('文明', 'civ', '国家', '帝国', '谁')) {
    const lines = civs
      .slice()
      .sort((a, b) => b.pop - a.pop)
      .map(
        (c) =>
          `- **${c.name}**${c.alive ? '' : '（已消亡）'}：人口 ${fmt(c.pop)} · 科技 ${c.tech.toFixed(2)} · 国策「${c.strategyZh}」· 领土 ${c.territory} 格${c.religion ? ` · 信奉${c.religion}` : ''}`,
      );
    return ['**文明扫描**', ...lines].join('\n');
  }

  if (has('战争', '交战', '和平', '外交', '关系', '同盟')) {
    const wars = relations.matrix.filter((r) => r.state === 0);
    const allies = relations.matrix.filter((r) => r.state === 4);
    if (wars.length === 0 && allies.length === 0)
      return '当前无战争、无同盟——各文明处于和平竞争状态。';
    const warLines = wars.map((w) => {
      const a = relations.civs.find((c) => c.id === w.a)?.name ?? w.a;
      const b = relations.civs.find((c) => c.id === w.b)?.name ?? w.b;
      return `- ⚔️ **${a} × ${b}**（信任 ${w.trust.toFixed(2)}，战争疲劳 ${w.warExhaustion.toFixed(2)}）`;
    });
    const allyLines = allies.map((w) => {
      const a = relations.civs.find((c) => c.id === w.a)?.name ?? w.a;
      const b = relations.civs.find((c) => c.id === w.b)?.name ?? w.b;
      return `- 🤝 ${a} ↔ ${b}`;
    });
    return ['**战争与外交**', ...warLines, ...allyLines].join('\n');
  }

  if (has('神经', '学习', '训练', '损失', 'loss', 'rl', '强化')) {
    return [
      '**三层真实学习系统状态**',
      `- 全球元网络：损失 ${neural.meta.loss.toPrecision(3)}，已训练 ${neural.meta.steps} 步（在线回归真实转移）`,
      `- 文明策略网络（REINFORCE）：${neural.civs
        .map((c) => `${c.name} ${c.policyLoss.toFixed(2)}`)
        .join(' · ')}`,
      `- 个体层（EXP3）：平均决策熵 ${neural.individuals.meanEntropy.toFixed(3)}，采集 ${(neural.individuals.actionMix[1] * 100).toFixed(0)}% / 耕作 ${(neural.individuals.actionMix[2] * 100).toFixed(0)}%`,
      `- 证明：${neural.proof.totalParameters} 参数，${neural.proof.method}`,
    ].join('\n');
  }

  if (has('阶段', '整合', '超级文明', '进化', '下一步', '何时')) {
    const zh = ['部落', '村落', '酋邦', '王国', '帝国', '网络国家', '全球共同体', '超级文明'];
    return [
      `**阶段：${stage.stageZh}**（${stage.stageEn}）`,
      `- 整合指数 ${(stage.index * 100).toFixed(1)}%，距下一阶段 ${(stage.progressNext * 100).toFixed(0)}%`,
      `- 路线：${zh.join(' → ')}`,
      '- 整合指数由真实信号构成：贸易密度 22% + 文化趋同 24% + 最高科技 18% + 和平指数 16% + 共享观念 20%',
      stage.stage >= 7 ? '- **已涌现：超级文明。**' : '- 提升路径：提高贸易密度与文化交融、保持和平、推动前沿科技。',
    ].join('\n');
  }

  if (has('暂停', '停止', '慢', '快', '速度', '播放')) {
    const s = has('暂停', '停止') ? 0 : has('慢') ? 1 : 4;
    host.setSpeed(s as 0 | 1 | 2 | 3 | 4 | 5);
    return `已把速度设为 ${['暂停', '1×', '2×', '4×', '8×', '16×'][s]}。`;
  }

  if (has('你好', 'hi', 'hello', '在吗', '你是谁')) {
    return '你好，我是智慧圈研究副驾（本地专家模式）。我可以汇报世界状态、分析文明与战争、解读三层学习系统。试试：「世界状态」「最近发生了什么」「神经学习状态」。';
  }

  // --- default: structured briefing ---
  return [
    '（本地专家模式：关键词匹配。可用指令：世界状态 / 最近事件 / 文明扫描 / 战争外交 / 神经学习 / 阶段整合）',
    '',
    `当前：${stage.stageZh} · 人口 ${fmt(status.population)} · ${status.civsAlive} 文明`,
    `提示：接入 LLM 模式后，我可以用自然语言深入分析任意问题。`,
  ].join('\n');
}

function strongest(civs: any[]): string {
  const alive = civs.filter((c) => c.alive);
  if (alive.length === 0) return '无幸存文明';
  const top = alive.reduce((a, b) => (b.score > a.score ? b : a));
  return `**${top.name}**（评分 ${top.score.toFixed(1)}）`;
}
