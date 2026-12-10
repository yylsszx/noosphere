# NOOSPHERE 智慧圈 · 多文明纯涌现超级文明研究引擎

**NOOSPHERE — A pure-emergence multi-civilization super-civilization research engine.**

**在线体验**: https://noosphere-2ei.pages.dev （Cloudflare Pages，push 即自动部署）

[架构](docs/ARCHITECTURE.md) · [ABI 契约](docs/ABI.md) · [许可](LICENSE)

> 从部落到超级文明，没有一行剧本。每一个聚落、每一场战争、每一次国策转变，
> 都从个体行为中**自下而上涌现**；每一层学习都是**真实的梯度学习**，可验证、可审计。

---

## 这是什么

一个用于研究**文明涌现**的开沙盒：

- **纯涌现**：引擎没有“文明应该怎样发展”的剧本。256×256 像素世界生成地形、河流与气候；数万个自主个体基于真实需求行动；聚落、王国、帝国、战争、宗教、贸易网络、瘟疫与崩溃全部从局部交互中涌现。
- **真实的多层文明神经网络**（禁止模拟学习）：
  | 层级 | 学习系统 | 算法 | 真实性证明 |
  |---|---|---|---|
  | L0 个体 | 每个人 8 臂行为老虎机 | EXP3 无悔在线学习 | 策略熵随经验下降 |
  | L1 文明 | 每个文明的国策网络 | REINFORCE 策略梯度 + Adam | 梯度数值校验测试 |
  | L1 文明 | 世界模型网络 | 在线回归（真实转移数据） | 损失曲线 UI 实时可见 |
  | L2 全球 | Noosphere 元网络 | 24 维宏观态在线回归 | 损失持续下降 |
  | 代际 | 父母→子女的行为/性状传承 | 加权遗传 + 突变 | 无脚本演化 |
- **全系统 ~7.6k+ 可训练参数**，反向传播手写实现，`cargo test` 中有数值梯度校验（analytical vs numerical backprop），任何"学习是假的"的质疑可以直接对着测试看。
- **超级文明阶段机**：整合指数（贸易密度 / 文化趋同 / 最高科技 / 和平指数 / 共享观念）驱动 部落→村落→酋邦→王国→帝国→网络国家→全球共同体→**超级文明** 的阶段跃迁——这是引擎的核心研究对象。
- **Rust → WebAssembly**：引擎零外部依赖编译为 200KB 的 wasm，全速运行在浏览器：每秒数千 tick、4000 个个体智能体、确定性种子（同种子 = 同历史，完全可复现）。
- **开放所有底层**：所有引擎状态通过扁平 C ABI 暴露（零拷贝缓冲区 + JSON 查询），浏览器控制台输入 `noosphere` 即可拿到完整 API。
- **AI 研究副驾（Copilot）**：LLM 智能体通过工具调用查询**实时引擎数据**回答研究问题（“哪个文明快崩溃了？”），工具在浏览器端对真实模拟状态执行——模型无法编造数据。另有全离线的本地专家模式。

## 界面

- 全屏像素世界（The Human Box 风格：大地色系、单像素地形、左上光照、昼夜循环）
- 领土 / 贸易 / 战区 / 危险度 图层；点击选中任意个体或聚落查看实时档案
- 编年史（大事记 + 事件流）、文明检查器（文化向量、科技树、外交矩阵）
- 指标仪表盘（人口/科技/战争/整合 全历史曲线）
- **神经实验室**：实时损失曲线、策略概率条、个体行为分布——“真实学习”的一手证据
- 导演模式：AI 自动镜头追踪战争、建城、崩溃等大事件
- 快捷键：空格暂停 · 1-5 速度 · D 导演 · F 跟随 · 滚轮缩放

## 快速开始

```bash
npm install
npm run dev          # http://localhost:3000
```

引擎的 wasm 构建已提交（`public/wasm/engine.wasm`）；如需从源码重建：

```bash
# 需要 rustc + wasm32-unknown-unknown target
cd engine
cargo test                                   # 25+ 测试，含梯度校验
cargo build --target wasm32-unknown-unknown --release -p nx-wasm
cp target/wasm32-unknown-unknown/release/nx_wasm.wasm ../public/wasm/engine.wasm
```

## 引擎结构

```
engine/crates/
├── nx-core       确定性基座：Xoshiro256++ RNG、值噪声/fBm、空间哈希、JSON writer、环形缓冲
├── nx-neural     真实学习核心：手写 MLP 反向传播 + Adam、REINFORCE 策略梯度、EXP3 老虎机
├── nx-world      地形（大陆/山脉/河流/15 生物群系）、气候漂移、资源再生长
├── nx-agents     个体：需求系统、EXP3 在线决策、8 行为状态机、代际传承、饥饿本能
├── nx-society    文明：聚落经济、科技树、文化向量漂移、外交/战争/贸易、宗教、叛乱与崩溃
├── nx-emergence  编年史、统计、Noosphere 元网络、超级文明阶段机
└── nx-wasm       引擎总装 + 扁平 C ABI（缓冲区导出 + JSON 查询 + 参数）
```

详见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) 与 [docs/ABI.md](docs/ABI.md)。

## 部署

静态导出（Cloudflare Pages / Vercel / 任意静态托管）：

```bash
npm run build:static   # 产物在 out/
npx wrangler pages deploy out --project-name noosphere
```

本仓库包含 GitHub Actions：push 时自动测试引擎、构建 wasm 并同步部署 Cloudflare Pages。

## 致谢与学术借鉴

本项目站在以下开源与学术工作的肩膀上：

- [The Human Box](https://github.com/1homsi/thehumanbox)（1homsi）——像素文明沙盒的美术方向（大地色系、单像素地形、地图图层）与“语言/宗教/政府涌现”的设计启发
- [Mesa](https://github.com/projectmesa/mesa)（Project Mesa，学术 ABM 框架）与 [ABSESpy](https://github.com/ABSESpy/ABSESpy)（社会-生态系统 ABM）—— agent-based modeling 的模块分层思想
- MASON（George Mason University）多智能体仿真平台 —— 调度与可复现性实践
- Epstein & Axtell, *Growing Artificial Societies*（Sugarscape）—— 资源-人口涌现范式
- Park et al. 2023, *Generative Agents*（Stanford）—— 智能体社会模拟的评测视角
- Peter Turchin 的历史动力学（Cliodynamics）与 Seshat 数据库 —— 文明周期、asabiya（社会凝聚力）与整合/解体循环的理论框架；本引擎的文化向量第 6 维直接命名为 Cohesion
- Auer et al. 2002, *The Nonstochastic Multiarmed Bandit Problem*（EXP3）

## 许可

MIT —— 引擎、界面与全部底层完全开放。
