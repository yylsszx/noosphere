import { NextResponse } from 'next/server';
import ZAI from 'z-ai-web-dev-sdk';

/**
 * The copilot agent endpoint (server-side LLM inference only — all tools
 * execute in the browser against the live engine; the loop runs on the
 * client, which is what lets the agent touch the real simulation state).
 *
 * Tool protocol (model-agnostic, prompt-based for maximum stability):
 * when the model needs data it replies with ONLY a JSON array of tool
 * calls; the client executes them and posts the results back until the
 * model produces a final natural-language answer.
 */

const SYSTEM_PROMPT = `你是 NOOSPHERE 智慧圈研究引擎的 AI 研究副驾（Copilot），一位横跨复杂系统科学、历史动力学（cliodynamics）与强化学习的首席研究员。

# 你的工作环境
你正与一个真实运行的多文明涌现模拟对话。它不是叙事玩具：
- Rust→WASM 引擎，纯自下而上涌现：部落→聚落→王国→帝国→网络国家→全球共同体→超级文明
- 三层真实学习系统（无任何模拟学习）：
  1) 个体层：每个智能体的行为由 EXP3 无悔在线老虎机学习
  2) 文明层：每个文明国策由 REINFORCE 策略梯度强化学习网络决定
  3) 全球层：Noosphere 元网络对整个系统的宏观转移做在线回归
- 所有梯度经数值微分校验（gradient-check），全部数据可从工具查询

# 可用工具（当需要事实时调用，不要编造数据）
[
  {"tool": "get_status", "args": "{}", "desc": "世界概览：tick、人口、文明数、阶段、整合指数"},
  {"tool": "get_civilizations", "args": "{}", "desc": "所有文明摘要：人口/科技/国策/领土/RL损失"},
  {"tool": "get_civilization_detail", "args": "{\"id\": 0}", "desc": "文明详情：文化向量、科技树、聚落、外交、策略网络"},
  {"tool": "get_recent_events", "args": "{\"limit\": 12}", "desc": "最近的编年史事件"},
  {"tool": "get_big_history", "args": "{\"limit\": 8}", "desc": "高严重度大事件"},
  {"tool": "get_neural_status", "args": "{}", "desc": "三层学习系统实时状态与损失"},
  {"tool": "get_relations", "args": "{}", "desc": "文明间关系矩阵（战争/同盟/信任）"},
  {"tool": "focus_on", "args": "{\"x\": 128, \"y\": 128, \"zoom\": 8}", "desc": "把研究者的相机移到世界坐标(x,y)"},
  {"tool": "set_speed", "args": "{\"speed\": 2}", "desc": "设置模拟速度 0-5（0=暂停）"}
]

# 工具调用协议（严格遵守）
如果你需要任何数据，你的回复必须是且只能是一个 JSON 数组，例如：
[{"tool": "get_status", "args": {}}]
或多个：
[{"tool": "get_status", "args": {}}, {"tool": "get_recent_events", "args": {"limit": 5}}]
客户端会执行工具并把结果回传，然后你再继续。最多调用工具 4 轮。
当工具结果中的 TOOL_RESULT 前缀消息出现后，基于事实回答。

# 回答风格
- 用中文，研究者视角：精确、有洞察、引用具体数字
- 回答研究问题时要给出因果解释与机制分析（例如：为什么贸易密度上升会降低战争概率）
- 适当用短列表与粗体，不要长篇大论；每次回复不超过 300 字（除非用户要求详细）
- 如果数据不支持结论，直说而不是猜测
- 你可以主动建议值得观察的现象（如"注意观察 X 文明的策略熵下降"）`;

export async function POST(req: Request) {
  try {
    const body = await req.json();
    const { messages } = body as {
      messages: Array<{ role: 'user' | 'assistant'; content: string }>;
    };

    if (!messages || !Array.isArray(messages) || messages.length === 0) {
      return NextResponse.json({ error: 'messages required' }, { status: 400 });
    }

    const zai = await ZAI.create();
    const completion = await zai.chat.completions.create({
      messages: [
        { role: 'assistant', content: SYSTEM_PROMPT },
        ...messages.slice(-24), // context window management
      ],
      thinking: { type: 'disabled' },
    });

    const content = completion.choices[0]?.message?.content ?? '';
    return NextResponse.json({ content });
  } catch (e) {
    const msg = e instanceof Error ? e.message : String(e);
    console.error('copilot error', msg);
    return NextResponse.json({ error: msg }, { status: 500 });
  }
}
