# 🦀 RustPlayground：由浅入深 Rust 核心特性学习笔记与实战

一套**专为“有其他语言编程经验（Java / Python / JS/TS / Go / C++）的初级工程师”量身打造**、零第三方依赖（纯标准库 `std`）、基于最新 **Rust 2024 Edition** 的渐进式学习仓库。每一章拒绝干瘪的概念堆砌，用你熟悉的语言做桥梁、用大白话和内存图解讲清底层逻辑，并配有**一一对应的可运行、可实验、可测试示例（`examples/`）**，最终在第 09 章汇流为多模块并发实战项目 **`MiniKV`**。

---

## 🌉 1 分钟跨语言概念速查桥（从你熟悉的语言看 Rust）

| 你在其他语言里熟悉的概念 | Rust 中的对应设计 | 所在章节 |
| :--- | :--- | :---: |
| `const` / `final` / 普通变量 | `let`（**默认深度不可变**）、`let mut`（显式可变）、`const`（编译期常量） | 第 01 章 |
| GC 垃圾回收 / 手动 `free` | **所有权（Ownership）+ 借用检查（`&T` 多读 / `&mut T` 独占写）**，编译期自动释放 | 第 02 章 |
| `class`（数据+方法） / TS 联合类型 | `struct` + `impl` 方法块 + **可携带任意数据的强类型 `enum`** + `match` | 第 03 章 |
| `null` / `nil` / `undefined` | **彻底没有 `null`！** 统一用 `Option<T>`（`Some(值)` 或 `None`），编译期防空指针 | 第 03 章 |
| `ArrayList` / `list` / `dict` / `Map` | `Vec<T>` 动态数组、`String` UTF-8 字符串、`HashMap<K, V>` 哈希字典 | 第 04 章 |
| `try / catch` 异常 或 Go `if err != nil` | **`Result<T, E>` 返回值 + `?` 一键错误传播运算符**（既显式安全又无样板噪音） | 第 04 章 |
| `interface` / `Protocol` + 泛型 `<T>` | **`Trait`（特征）** + 零开销单态化泛型 / `dyn Trait` 动态对象 + **生命周期 `'a` 保质期合同** | 第 05 章 |
| 箭头函数 `(x) => ...` / `Stream` 流 | **闭包 `\|x\| ...`**（`Fn`/`FnMut`/`FnOnce`）+ 零中间数组分配的惰性 **`Iterator`** | 第 06 章 |
| 对象共享引用 / 引用计数指针 | 智能指针 `Box<T>`（独占堆）、`Rc<T>`（单线程多所有者）、`RefCell<T>`（内部可变性） | 第 07 章 |
| 多线程 + `synchronized` / `sync.Mutex` / `chan` | `thread::scope`、`mpsc` 消息通道、**锁直接包裹数据的 `Arc<Mutex<T>>`**（编译期禁绝数据竞争） | 第 08 章 |
| `package.json` / `go.mod` / `Maven` | **`Cargo.toml`** + `src/lib.rs` 模块树 + 内置单元测试 / 集成测试 / 文档测试 | 第 09 章 |

---

## 🗺️ 学习路线图（由浅入深 9 大阶段）

```text
  [01 基础与表达式哲学] ──▶ [02 所有权与借用检查] ──▶ [03 结构体/枚举/模式匹配]
                                                                │
  [06 闭包与零成本迭代器] ◀── [05 泛型/Trait/生命周期] ◀── [04 集合与错误处理体系]
            │
            ▼
  [07 智能指针与内部可变性] ──▶ [08 无畏并发编程] ──▶ [09 工程化与 MiniKV 综合实战]
```

| 阶段 | 核心主题 | 学习笔记 | 配套代码 | 一键运行命令 |
| :---: | :--- | :--- | :--- | :--- |
| **01** | **基础语法与表达式哲学**<br>不可变默认、变量遮蔽、静态标量/复合类型、安全溢出、表达式 vs 语句 | [01_basics.md](notes/01_basics.md) | [01_basics.rs](examples/01_basics.rs) | `cargo run --example 01_basics` |
| **02** | **所有权、移动语义与借用检查（灵魂篇）**<br>栈与堆布局、Move / Copy / Clone、编译期读写锁 `&T` 与 `&mut T`、NLL、切片 `&str` / `&[T]` | [02_ownership_borrowing.md](notes/02_ownership_borrowing.md) | [02_ownership_borrowing.rs](examples/02_ownership_borrowing.rs) | `cargo run --example 02_ownership_borrowing` |
| **03** | **结构体、强类型枚举与模式匹配**<br>Newtype、消耗 `self` 的编译期状态机、代数数据类型、`Option<T>`、`match` / `let-else` | [03_structs_enums_pattern.md](notes/03_structs_enums_pattern.md) | [03_structs_enums_pattern.rs](examples/03_structs_enums_pattern.rs) | `cargo run --example 03_structs_enums_pattern` |
| **04** | **常用集合与错误处理体系**<br>`Vec<T>` 扩容借用保护、`String` UTF-8 本质、`HashMap` Entry API、`Result<T, E>` 与 `?` 传播 | [04_collections_and_errors.md](notes/04_collections_and_errors.md) | [04_collections_and_errors.rs](examples/04_collections_and_errors.rs) | `cargo run --example 04_collections_and_errors` |
| **05** | **泛型、Trait 与生命周期**<br>单态化零成本抽象、Trait 约束、静态分发 vs `dyn Trait` 虚表、生命周期 `'a` 与省略规则 | [05_generics_traits_lifetimes.md](notes/05_generics_traits_lifetimes.md) | [05_generics_traits_lifetimes.rs](examples/05_generics_traits_lifetimes.rs) | `cargo run --example 05_generics_traits_lifetimes` |
| **06** | **闭包、迭代器与函数式抽象**<br>`FnOnce` / `FnMut` / `Fn` 捕获机制、惰性迭代器、链式适配器、`Result` 短路收集 | [06_closures_and_iterators.md](notes/06_closures_and_iterators.md) | [06_closures_and_iterators.rs](examples/06_closures_and_iterators.rs) | `cargo run --example 06_closures_and_iterators` |
| **07** | **智能指针与内部可变性**<br>`Deref` 与 `Drop` (RAII)、`Box<T>` 递归类型、`Rc<T>` 共享所有权、`Cell` / `RefCell` 运行期借用检查 | [07_smart_pointers.md](notes/07_smart_pointers.md) | [07_smart_pointers.rs](examples/07_smart_pointers.rs) | `cargo run --example 07_smart_pointers` |
| **08** | **无畏并发（Fearless Concurrency）**<br>`thread::spawn` 与 `thread::scope`、`mpsc` 消息通道、`Arc<Mutex<T>>` / `RwLock`、`Send` & `Sync` | [08_fearless_concurrency.md](notes/08_fearless_concurrency.md) | [08_fearless_concurrency.rs](examples/08_fearless_concurrency.rs) | `cargo run --example 08_fearless_concurrency` |
| **09** | **综合实战：模块工程化与 `MiniKV` 引擎**<br>Crate 模块拆分、三维测试体系、零拷贝命令解析 `Command<'a>`、TTL 过期与并发安全存储 | [09_capstone_minikv.md](notes/09_capstone_minikv.md) | [src/](src/) & [tests/](tests/) | `cargo run` |

---

## 🚀 推荐学习方式（三步闭环）

### 第一步：先读笔记建立心智模型
按 `01` → `09` 顺序阅读 `notes/` 目录下的 Markdown 笔记。每篇笔记都重点解答 **“Rust 为什么要这样设计”**，配有栈/堆内存 ASCII 图解及与其他语言的横向对比。

### 第二步：运行对应示例 + 触发“编译期实验”
运行单章示例查看直观的分节输出：
```bash
cargo run --example 02_ownership_borrowing
```
接着打开对应的 `examples/0X_xxx.rs` 源码，搜索 **`🧪 [动手实验]`**：
- 每个示例中都预留了被注释掉的“典型踩坑代码”；
- **取消注释后运行 `cargo check --example 0X_xxx`**，亲自阅读 `rustc` 享誉业界的报错诊断信息 —— 学会看懂借用检查器和类型系统的提示，是掌握 Rust 最快的方式！

### 第三步：跑通全套单元测试、集成测试与文档测试
每个示例底部都内置了单元测试，`src/` 与 `tests/` 中还包含库测试、集成测试与文档测试：
```bash
# 运行第 01~08 章所有示例内置的单元测试
cargo test --examples

# 运行第 09 章 MiniKV 综合实战演示
cargo run

# 运行全仓库所有测试（库单元测试 + 集成测试 + 文档测试 + 示例测试）
cargo test --all-targets && cargo test --doc
```

---

## 📂 项目目录结构

```text
RustPlayground/
├── Cargo.toml                         # Rust 2024 配置（零第三方依赖）
├── README.md                          # 学习路线总览与使用指南
├── notes/                             # 由浅入深 9 篇核心机制图解笔记
│   ├── 01_basics.md
│   ├── 02_ownership_borrowing.md
│   ├── 03_structs_enums_pattern.md
│   ├── 04_collections_and_errors.md
│   ├── 05_generics_traits_lifetimes.md
│   ├── 06_closures_and_iterators.md
│   ├── 07_smart_pointers.md
│   ├── 08_fearless_concurrency.md
│   └── 09_capstone_minikv.md
├── examples/                          # 与第 01~08 章一一对应的独立可运行示例（含实验与单测）
│   ├── 01_basics.rs
│   ├── 02_ownership_borrowing.rs
│   ├── 03_structs_enums_pattern.rs
│   ├── 04_collections_and_errors.rs
│   ├── 05_generics_traits_lifetimes.rs
│   ├── 06_closures_and_iterators.rs
│   ├── 07_smart_pointers.rs
│   └── 08_fearless_concurrency.rs
├── src/                               # 第 09 章综合实战：MiniKV 并发键值存储引擎
│   ├── lib.rs                         # 库入口、模块导出与文档测试
│   ├── main.rs                        # MiniKV 终端交互与多线程并发压测演示
│   ├── error.rs                       # 自定义错误枚举与 From 自动转换
│   ├── command.rs                     # 基于生命周期 'a 的零拷贝命令解析器
│   └── store.rs                       # Arc + RwLock + Atomic 并发存储与 TTL 淘汰实现
└── tests/
    └── minikv_integration.rs          # MiniKV 外部视角集成测试
```
