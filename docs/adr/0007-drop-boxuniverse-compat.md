# ADR-007: 不兼容 BoxUniverse 旧格式

- 状态：**已接受**（2026-12-02，D9）
- 日期：2026-12-02
- 关联：[升级计划 §0.1](../plan/2027-ENGINE-PRODUCT-PLAN.md)

## 背景

仓库历史名为 `BoxUniverse-RustWASM`，README 曾宣称
「BoxUniverse Compatible — Load BoxUniverse IDE scenes directly」。
审计确认：

- 未发现任何可用的旧格式解析实现
- `Cargo.toml` 中的 `../BoxUniverse/*` 路径依赖指向不存在的目录，实际未被使用
- 旧格式没有 schema、没有样本、没有测试

## 决策

**不兼容 BoxUniverse 旧格式。**

- 旧格式**不进入 v1.0 范围**
- **不承诺自动转换**，也不实现导入器
- 仅提供一份**手动迁移说明**（可选，非阻塞）
- README、CHANGELOG、文档中移除所有「兼容 BoxUniverse」的宣称

自有场景格式为 **`.boxscene`**（JSON Schema + 校验器），与旧格式无继承关系。

## 后果

### 正面

- 少一条没有样本、没有测试的兼容路径，节省排期
- 文档与实现一致，不再有「宣称但不存在」的能力

### 负面 / 风险

- 既有 BoxUniverse IDE 用户需要手工迁移
- 仓库名称仍含 `BoxUniverse`，可能造成误解（改名不在 v1.0 范围）

## 未采用的替代方案

**提供旧格式导入器**：没有 schema 与样本，导入器无法验证正确性，
会重演「文档先行、实现缺席」的问题。已否决。
