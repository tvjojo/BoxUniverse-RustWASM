# BoxEngine WASM 示例 - 组件功能升级指南


<!-- truth-banner:v1 -->
> ⚠️ **历史文档（2026-12 之前），内容未经验证**
>
> 本文件记录的是当时的设计意图与宣称能力。2026-12-01 的审计确认其中多项能力
> **尚未实现或从未接入渲染路径**（例如 WebGPU 后端、glTF、阴影）。请勿以本文档
> 作为实现状态的依据。
>
> - 当前真实能力：[README「已验证可用」](../../README.md) ＋ [capability-matrix.json](../../capability-matrix.json)
> - 完整差距：[与 three.js r187 的差距分析](../../docs/analysis/2026-12-THREEJS-GAP-ANALYSIS.md)
> - 执行计划：[2027 产品与工程升级计划 v2.2](../../docs/plan/2027-ENGINE-PRODUCT-PLAN.md)
> - 已确认决策：[ENGINE-UPGRADE-2027.md](../../ENGINE-UPGRADE-2027.md)

---


## 📋 概述

本文档说明如何使用创建的WASM示例来反向进行BoxEngine组件功能升级。

---

## 🎯 示例分类与升级方向

### 1. 基础示例 (basic.php, basic.html)

**当前功能**:
- 基础场景创建
- 简单物体操作
- 基本灯光设置

**可升级方向**:
- [ ] 添加更多几何体类型
- [ ] 支持材质系统
- [ ] 添加纹理映射
- [ ] 支持场景序列化

**升级代码参考**:
```php
// 扩展SceneBuilder添加更多几何体
public function addTorusKnot(string $name, float $radius = 1.0, float $tube = 0.3, int $p = 2, int $q = 3): self
{
    $this->objects[] = [
        'name' => $name,
        'type' => 'torusknot',
        'radius' => $radius,
        'tube' => $tube,
        'p' => $p,
        'q' => $q,
    ];
    return $this;
}
```

---

### 2. 完整Web集成示例 (complete.html)

**当前功能**:
- 场景管理
- 物体属性编辑
- 场景导出

**可升级方向**:
- [ ] 添加撤销/重做功能
- [ ] 支持多视图
- [ ] 添加物体对齐工具
- [ ] 支持场景导入

**升级代码参考**:
```javascript
// 添加撤销/重做功能
class SceneManager {
    constructor() {
        this.history = [];
        this.historyIndex = -1;
    }
    
    execute(action) {
        // 保存当前状态
        this.history = this.history.slice(0, this.historyIndex + 1);
        this.history.push(action);
        this.historyIndex++;
        
        // 执行动作
        action.execute();
    }
    
    undo() {
        if (this.historyIndex >= 0) {
            this.history[this.historyIndex].undo();
            this.historyIndex--;
        }
    }
    
    redo() {
        if (this.historyIndex < this.history.length - 1) {
            this.historyIndex++;
            this.history[this.historyIndex].execute();
        }
    }
}
```

---

### 3. 物理模拟示例 (physics.html)

**当前功能**:
- 重力模拟
- 碰撞检测
- 弹性效果

**可升级方向**:
- [ ] 添加刚体约束
- [ ] 支持软体物理
- [ ] 添加布料模拟
- [ ] 支持流体模拟

**升级代码参考**:
```javascript
// 添加刚体约束
class PhysicsConstraint {
    constructor(bodyA, bodyB, type = 'distance') {
        this.bodyA = bodyA;
        this.bodyB = bodyB;
        this.type = type;
        this.stiffness = 0.5;
        this.damping = 0.1;
    }
    
    solve() {
        switch (this.type) {
            case 'distance':
                this.solveDistanceConstraint();
                break;
            case 'hinge':
                this.solveHingeConstraint();
                break;
            case 'spring':
                this.solveSpringConstraint();
                break;
        }
    }
    
    solveDistanceConstraint() {
        const dx = this.bodyB.position.x - this.bodyA.position.x;
        const dy = this.bodyB.position.y - this.bodyA.position.y;
        const dz = this.bodyB.position.z - this.bodyA.position.z;
        const distance = Math.sqrt(dx * dx + dy * dy + dz * dz);
        
        // 弹簧力计算
        const force = (distance - this.restLength) * this.stiffness;
        // 应用阻尼
        // ...
    }
}
```

---

### 4. 粒子系统示例 (particles.html)

**当前功能**:
- 多种粒子预设
- 发射速率控制
- 粒子生命周期

**可升级方向**:
- [ ] 添加粒子碰撞
- [ ] 支持粒子拖尾
- [ ] 添加粒子光源
- [ ] 支持GPU粒子

**升级代码参考**:
```javascript
// 粒子拖尾效果
class ParticleTrail {
    constructor(particle, maxLength = 10) {
        this.particle = particle;
        this.maxLength = maxLength;
        this.positions = [];
    }
    
    update(dt) {
        // 记录位置
        this.positions.push({
            x: this.particle.position.x,
            y: this.particle.position.y,
            z: this.particle.position.z
        });
        
        // 限制长度
        if (this.positions.length > this.maxLength) {
            this.positions.shift();
        }
        
        // 绘制拖尾
        this.drawTrail();
    }
    
    drawTrail() {
        for (let i = 0; i < this.positions.length - 1; i++) {
            const alpha = i / this.positions.length;
            const pos = this.positions[i];
            // 绘制线条
            ctx.strokeStyle = `rgba(255, 100, 50, ${alpha})`;
            ctx.beginPath();
            ctx.moveTo(pos.x, pos.y);
            ctx.lineTo(this.positions[i + 1].x, this.positions[i + 1].y);
            ctx.stroke();
        }
    }
}
```

---

### 5. 动画系统示例 (animation.html)

**当前功能**:
- 多种动画类型
- 缓动函数
- 动画控制

**可升级方向**:
- [ ] 添加骨骼动画
- [ ] 支持动画混合
- [ ] 添加动画状态机
- [ ] 支持动画事件

**升级代码参考**:
```javascript
// 动画状态机
class AnimationStateMachine {
    constructor() {
        this.states = new Map();
        this.currentState = null;
        this.transitions = [];
    }
    
    addState(name, animation) {
        this.states.set(name, animation);
    }
    
    addTransition(from, to, condition) {
        this.transitions.push({ from, to, condition });
    }
    
    update(dt) {
        // 检查转换条件
        for (const transition of this.transitions) {
            if (this.currentState === transition.from && transition.condition()) {
                this.currentState = transition.to;
                this.states.get(transition.to).reset();
                break;
            }
        }
        
        // 更新当前状态
        if (this.currentState) {
            this.states.get(this.currentState).update(dt);
        }
    }
    
    setState(name) {
        this.currentState = name;
        this.states.get(name).reset();
    }
}
```

---

### 6. 材质系统示例 (materials.html)

**当前功能**:
- 多种材质预设
- 材质属性调节
- 自发光效果

**可升级方向**:
- [ ] 添加PBR材质
- [ ] 支持法线贴图
- [ ] 添加环境贴图
- [ ] 支持材质继承

**升级代码参考**:
```javascript
// PBR材质系统
class PBRMaterial {
    constructor() {
        this.baseColor = [1, 1, 1, 1];
        this.metallic = 0.0;
        this.roughness = 0.5;
        this.normalMap = null;
        this.albedoMap = null;
        this.metallicRoughnessMap = null;
        this.envMap = null;
        this.envMapIntensity = 1.0;
    }
    
    createShader() {
        return `
            // PBR着色器
            vec3 calculatePBR(vec3 normal, vec3 viewDir, vec3 lightDir) {
                // 计算F0
                vec3 F0 = mix(vec3(0.04), baseColor.rgb, metallic);
                
                // 计算Fresnel
                vec3 F = fresnelSchlick(max(dot(normal, viewDir), 0.0), F0);
                
                // 计算Cook-Torrance BRDF
                float NDF = distributionGGX(normal, viewDir, lightDir, roughness);
                float G = geometrySmith(normal, viewDir, lightDir, roughness);
                
                vec3 numerator = NDF * G * F;
                float denominator = 4.0 * max(dot(normal, viewDir), 0.0) * max(dot(normal, lightDir), 0.0);
                vec3 specular = numerator / max(diameter, 0.001);
                
                // 能量守恒
                vec3 kS = F;
                vec3 kD = vec3(1.0) - kS;
                kD *= 1.0 - metallic;
                
                return (kD * albedo / PI + specular) * lightColor * NdotL;
            }
        `;
    }
}
```

---

## 🔧 升级工作流程

### 步骤1: 分析现有示例

1. **功能分析**: 分析示例的当前功能
2. **代码审查**: 检查代码结构和实现
3. **性能分析**: 识别性能瓶颈
4. **用户反馈**: 收集用户需求

### 步骤2: 规划升级内容

1. **优先级排序**: 根据用户需求和开发成本排序
2. **技术可行性**: 评估技术可行性
3. **资源分配**: 分配开发资源
4. **时间估算**: 估算开发时间

### 步骤3: 实现升级

1. **代码重构**: 重构现有代码
2. **功能添加**: 添加新功能
3. **测试验证**: 编写测试用例
4. **性能优化**: 优化性能

### 步骤4: 文档更新

1. **API文档**: 更新API文档
2. **示例更新**: 更新示例代码
3. **用户指南**: 更新用户指南
4. **发布说明**: 编写发布说明

---

## 📊 升级示例映射

| 示例文件 | 对应组件 | 升级方向 |
|----------|----------|----------|
| basic.php | PHP SDK | 扩展SceneBuilder API |
| basic.html | JS/TS API | 扩展BoxEngine类 |
| complete.html | 场景编辑器 | 添加编辑器功能 |
| physics.html | 物理引擎 | 添加约束和软体 |
| particles.html | 粒子系统 | 添加拖尾和光源 |
| animation.html | 动画系统 | 添加骨骼和状态机 |
| materials.html | 材质系统 | 添加PBR和贴图 |

---

## 🎯 优先级建议

### 高优先级
1. **物理约束系统** - 物理模拟的核心功能
2. **骨骼动画** - 游戏开发的必需功能
3. **PBR材质** - 现代3D渲染的标准

### 中优先级
1. **粒子拖尾** - 视觉效果增强
2. **动画状态机** - 复杂动画管理
3. **法线贴图** - 表面细节增强

### 低优先级
1. **流体模拟** - 高级物理效果
2. **GPU粒子** - 性能优化
3. **材质继承** - 代码复用

---

## 📝 升级记录模板

```markdown
# 升级记录

## 日期: YYYY-MM-DD

### 升级内容
- [ ] 功能1
- [ ] 功能2

### 修改文件
- file1.js: 描述修改
- file2.php: 描述修改

### 测试结果
- [ ] 单元测试通过
- [ ] 集成测试通过
- [ ] 性能测试通过

### 备注
其他说明...
```

---

## 🔍 参考资源

- [BoxEngine API文档](../../docs/API.md)
- [Three.js参考](https://threejs.org/docs/)
- [WebGL规范](https://www.khronos.org/registry/webgl/specs/latest/)
- [W3C WebGPU](https://www.w3.org/TR/webgpu/)

---

## 📞 问题反馈

如需帮助或有建议，请联系开发团队。
