# 03. 结构体、枚举与模式匹配 —— 用类型消灭非法状态

> **配套可运行示例**：[03_structs_enums_pattern.rs](../examples/03_structs_enums_pattern.rs)  
> **运行命令**：`cargo run --example 03_structs_enums_pattern` ｜ **测试命令**：`cargo test --example 03_structs_enums_pattern`

---

## 一、本章核心直觉

如果你写过 Java、Python 或 C++，一定熟悉 `class Child extends Parent` 类继承；而在 Rust 中，**没有类继承**。Rust 用一套更直观、更不容易写出 Bug 的数据建模组合取而代之（如果你写过 TypeScript 的联合类型 `type Event = Connected | Disconnected`，会倍感亲切）：

- **结构体 `struct`（打包多个字段 —— “同时拥有”）**：“一个用户**既有** `name` **又有** `email` **又有** `age`”。
- **枚举 `enum`（多选一状态 —— “要么…要么…”）**：“一次支付**要么是**现金（附带金额），**要么是**信用卡（附带卡号与金额），**要么是**免费试用”。
- **模式匹配 `match`**：像精准的分拣机一样拆开结构体和枚举，并由编译器强制检查**所有分支一个都不能漏**。

> *（术语小贴士：以后你在技术文章里看到听起来很高大上的“代数数据类型 ADT”、“积类型 Product Type”、“和类型 Sum Type”，指的其实就是 `struct` + `enum` 这套组合！）*

---

## 二、结构体（`struct`）与方法（`impl`）

### 1. 结构体的三种形式

1. **具名字段结构体**：最常用，支持**字段初始化简写**（变量名与字段名相同时省去 `: var`）和**结构体更新语法 `..other`**。
   > **⚠️ 所有权小陷阱**：`let user2 = User { email: new_email, ..user1 };` 中，如果 `user1` 有未覆写的非 `Copy` 字段（如 `username: String`），该字段的所有权会 **Move** 到 `user2`，导致 `user1` 的该字段不可再被访问！
2. **元组结构体（Tuple Struct）**：`struct Kilometers(f64);`、`struct Miles(f64);` —— 经典的 **Newtype 模式**，在运行时零额外开销的前提下，利用类型系统彻底防止把“英里”误传给需要“公里”的函数！
3. **单元结构体（Unit-Like Struct）**：`struct AdminRole;` —— 里面没有任何字段，运行时占 **0 字节内存**（编译完在内存里不占任何空间），常用于给某个空壳类型实现接口（Trait）或充当身份标记。

### 2. `impl` 方法块与三种 `self` 接收者

Rust 将**数据布局（`struct`）**与**行为方法（`impl`）**清晰分离：

| 第一个参数写法 | 完整等价形式 | 语义与典型场景 |
| :--- | :--- | :--- |
| 无 `self` 参数 | 关联函数 `Type::func()` | 构造器惯用法 `Self::new(...)`、`Self::with_capacity(...)` |
| `&self` | `self: &Self` | **只读借用**（90% 查询/计算方法的首选） |
| `&mut self` | `self: &mut Self` | **可变借用**（原地更新内部字段状态） |
| **`self`** | `self: Self` | **夺走（消耗）自身所有权**！常用于转化为另一种类型（如 `into_bytes(self)`、状态机 `draft.publish()`），调用后原实例在编译期立即失效，杜绝重复操作！ |

---

## 三、枚举（`enum`）与告别空指针的 `Option<T>`

### 1. 超越整数常量的强类型枚举

在 C/Java/Go 中，枚举主要是具名常量；而在 Rust 中，**每个变体（Variant）都可以内嵌任意类型的数据**：

```rust
enum Payment {
    Cash(u64),                                      // 内嵌单个元组值（分）
    CreditCard { last4: String, amount_cents: u64 }, // 内嵌具名结构体字段
    FreeTrial,                                      // 无附加数据
}
```
而且你可以直接用 `impl Payment { ... }` 为枚举实现方法！

### 2. 消灭“十亿美元错误”：`Option<T>`

Tony Hoare 曾将自己发明的 `null` 引用称为“十亿美元的错误”（无数 `NullPointerException` / `nil pointer dereference` 的元凶）。  
Rust **语言中根本没有 `null`**！当一个值“可能存在、也可能不存在”时，必须显式编码进类型系统的标准库枚举 `Option<T>` 中：

```rust
enum Option<T> {
    Some(T),
    None,
}
```

- 如果一个变量类型是 `User`，编译器向你 **100% 保证它绝不为空**，放心直接访问。
- 如果类型是 `Option<User>`，你**无法直接把它当 `User` 用**，编译器强迫你必须先处理 `None` 的情况！
- **高频实用方法（别到处写 `.unwrap()`，那样遇到 `None` 还是会像空指针一样直接崩溃！）**：
  > **心智小窍门**：把 `Option<T>` 想象成一个**“最多装 1 件物品的快递盒”**（效果非常像 JS/TS 里的可选链 `user?.profile?.name`）：
  - `opt.unwrap_or(default_val)`：拆盒子——有东西就拿出来，是空盒（`None`）就给你兜底默认值。
  - `opt.unwrap_or_else(|| compute_default())`：同上，但只有在真是空盒时才去执行闭包算默认值（省性能）。
  - `opt.map(|v| transform(v))`：隔盒加工——有东西就拿出来转换一下再装回新盒子里；是空盒就啥也不干，原样返回 `None`。
  - `opt.and_then(|v| fallible_step(v))`：防套娃链式加工——如果下一步 `fallible_step(v)` 自己也返回一个盒子 `Option<U>`，用 `map` 会套成两层盒中盒 `Option<Option<U>>`，用 `and_then` 则会自动拍平成一层 `Option<U>`！

---

## 四、模式匹配全套武器库

### 1. `match`：穷尽且强大的分支解构

```rust
match status_code {
    200 => "OK",
    code @ 201..=299 => { /* @ 绑定：既验证在 201~299 范围内，又把具体数值绑定到变量 code */ "2xx Success" }
    401 | 403 => "Auth Error",              // 多模式或 |
    n if n >= 500 => "Server Error",        // 匹配守卫 (Match Guard)
    _ => "Other",                           // 通配符兜底，满足穷尽性检查
}
```

### 2. 什么时候用 `if let`、`let ... else`、`while let` 和 `matches!`？

| 语法糖 | 适用痛点与最佳场景 | 代码示例 |
| :--- | :--- | :--- |
| `if let` | 只关心**某一种**匹配分支，其余忽略 | `if let Some(token) = header { use_token(token); }` |
| **`let ... else`** | **提前返回（卫语句）神器**！若匹配成功，直接把解构出的变量留在当前函数外层使用；若匹配失败，`else` 大括号里必须立刻离开当前流程（如 `return` / `break` / `continue`），彻底告别一层套一层的 `if` 缩进金字塔！ | `let Some(id) = req.user_id else { return Err("未登录"); };` |
| `while let` | 只要模式持续匹配就循环（如不断从栈顶 `pop()`） | `while let Some(task) = queue.pop() { run(task); }` |
| `matches!` 宏 | 只想判断一个值**是否符合某个模式**并返回 `bool` | `let is_ok = matches!(code, 200..=299);` |

---

## 五、常见编译器报错与避坑指南

| 报错代码 | 原因剖析 | 解决方式 |
| :--- | :--- | :--- |
| `E0004: non-exhaustive patterns` | `match` 没有覆盖目标类型的所有可能变体或数值范围 | 补齐缺失的枚举变体（推荐！未来新增变体时编译器能帮你找出漏改点），或明确添加 `_ => ...` 兜底 |
| `E0382`（发生在 `match opt` 之后） | `match opt { Some(s) => ... }` 默认把 `opt` 内部的 `String` **Move** 进了分支变量 `s`，导致 `opt` 被掏空 | 改为匹配借用 `match &opt`（编译器会自动把分支里的 `s` 也变成只读引用 `&String`，不偷走原数据的所有权！） |

---

## 六、动手实践

1. 运行示例，重点体会“消耗 `self` 的编译期状态机”和丰富的模式匹配语法：
   ```bash
   cargo run --example 03_structs_enums_pattern
   ```
2. 运行单元测试：
   ```bash
   cargo test --example 03_structs_enums_pattern
   ```
