import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "NOOSPHERE · 多文明涌现研究引擎",
  description:
    "纯涌现的多文明演化沙盒：Rust+WASM 引擎、真实反向传播的多层文明神经网络、全屏像素世界与 AI 研究副驾。Pure-emergence multi-civilization research engine with real learning.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="zh-CN" className="h-full antialiased">
      <body className="h-full overflow-hidden">{children}</body>
    </html>
  );
}
