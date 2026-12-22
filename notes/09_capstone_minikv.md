# 09. 工程化模块系统与 MiniKV 综合实战 —— 把所有特性拧成一股绳

> **配套项目源码**：[lib.rs](../src/lib.rs) ｜ [error.rs](../src/error.rs) ｜ [command.rs](../src/command.rs) ｜ [store.rs](../src/store.rs) ｜ [main.rs](../src/main.rs) ｜ [minikv_integration.rs](../tests/minikv_integration.rs)  
> **运行演示**：`cargo run`  
> **单元与集成测试**：`cargo test --lib --bins --test minikv_integration`  
> **文档测试（Doc-tests）**：`cargo test --doc`

---

## 一、Cargo 工程化与模块系统全解

前面 01~08 章我们都在单文件 `examples/*.rs` 中聚焦单个语言特性；但真实的 Rust 工程是由 **Package → Crate → Module** 三层结构组织起来的（如果你用过 Node.js 的 `package.json`、Python 的 `pyproject.toml`、Go 的 `go.mod` 或 Java Maven 的 `pom.xml`，`Cargo.toml` 就是 Rust 世界里集依赖管理、构建、测试、打包于一身的全能管家！）。

### 1. Package vs Library Crate vs Binary Crate

| 概念 | 定义与文件入口 | 在 `rust_playground` 中的体现 |
| :--- | :--- | :--- |
| **Package（包）** | 由一个 `Cargo.toml` 定义的工程单元；一个包里**最多只能有 1 个** Library Crate，但可以有**任意多个** Binary Crate | 整个 `RustPlayground` 仓库（`name = "rust_playground"`） |
| **Library Crate（库单元）** | 入口默认为 `src/lib.rs`；对外提供可复用的类型、函数与 Trait，**不能直接执行** | `src/lib.rs` —— 承载完整的 `MiniKV` 引擎，供 `main.rs`、`tests/` 和外部项目复用 |
| **Binary Crate（可执行单元）** | 入口默认为 `src/main.rs`（以及 `src/bin/*.rs`、`examples/*.rs`）；必须包含 `fn main()` | `src/main.rs` —— 作为 `rust_playground` 库的**第一个消费者**，负责终端演示 |

> **💡 黄金工程规范（Thin `main.rs`, Fat `lib.rs`）**：  
> 永远把核心业务逻辑放在库 crate（`src/lib.rs` 及其子模块）中，让 `src/main.rs` 只负责解析参数、组装依赖并调用 `use rust_playground::MiniKv;`。这样一来：
> 1. `tests/` 下的集成测试可以直接测试核心代码（集成测试**无法**导入纯 `main.rs` 里的代码！）；
> 2. 避免在 `src/main.rs` 里再次写 `mod store;` 导致同一份源码被重复编译进两个 crate。

### 2. `src/lib.rs` 与模块树（Module Tree）

在 Rust 中，文件**不会**仅因为放在 `src/` 下就自动加入编译，必须由父模块通过 `mod <name>;` 显式挂载到模块树上：

```text
crate (src/lib.rs)
 ├── pub mod error      ──▶ src/error.rs     （KvError、validate_key）
 ├── pub mod command    ──▶ src/command.rs   （Command<'a>、零拷贝解析）
 └── pub mod store      ──▶ src/store.rs     （MiniKv、KvResponse、KvStats、私有 Entry）
```

> **Rust 2018/2024 目录子模块风格**：当某个子模块需要继续拆分（例如 `store` 拆成 `store::entry` 和 `store::index`）时，现代 Rust 推荐新建 `src/store.rs` + `src/store/entry.rs`，而不是老旧的 `src/store/mod.rs`（避免了编辑器标签页里出现满屏 `mod.rs` 的困扰）。

### 3. 可见性控制原则（默认私有！）

Rust 遵循**最小权限原则（Private by Default）**：模块内的结构体、字段、函数、枚举默认全为私有，父模块无法窥探子模块的私有实现（但子模块可以看到父模块的私有项！）。

| 可见性修饰符 | 可访问范围 | `MiniKV` 中的实战案例 |
| :--- | :--- | :--- |
| *(无修饰符)* | 仅当前模块及其子模块 | `store.rs` 中的 `struct Entry`、`struct Inner` —— 隐藏内部锁与过期时间戳布局，未来改用跳表或分片锁无需破坏任何外部调用方 |
| `pub(super)` | 仅当前模块的直接父模块 | 适用于仅需向上级协调层暴露的内部细节 |
| `pub(crate)` | **整个当前 crate 内部共享**，但不暴露给外部调用者 | `error.rs` 中的 `pub(crate) fn validate_key(...)` —— 供 `store.rs` 复用校验逻辑，同时不污染公共 API |
| `pub` | 对外完全公开（前提是其路径上的祖先模块也公开，或通过 `pub use` 重导出） | `MiniKv`、`Command<'a>`、`KvError`、`KvResponse`、`KvStats` |

### 4. `use` 路径与 `pub use` 重导出（Facade 门面模式）

- **内部导入路径**：优先使用绝对路径 `use crate::error::KvError;`（清晰直观、移动文件不易断）；模块内测试子模块使用 `use super::*;` 导入父模块全部私有和公有项。
- **`pub use` 重导出**：在 `src/lib.rs` 顶部添加：
  ```rust
  pub use command::Command;
  pub use error::KvError;
  pub use store::{KvResponse, KvStats, MiniKv};
  ```
  原本调用方需要写冗长的 `use rust_playground::store::MiniKv;` 和 `use rust_playground::error::KvError;`，现在只需一句优雅的 `use rust_playground::{KvError, MiniKv};`！这就是库设计中经典的**门面模式（Facade）**——内部按职责分模块维护，外部呈现扁平简洁的 API。

---

## 二、Rust 三维自动化测试体系

Rust 将测试作为语言的一等公民，内置了由内而外、层层兜底的**三维测试体系**：

| 测试层级 | 存放位置 | 能否访问私有项 | 编译时机 | 核心职责 |
| :--- | :--- | :--- | :--- | :--- |
| **1. 单元测试（Unit Tests）** | 与源码同文件，放在 `#[cfg(test)] mod tests { ... }` 中 | **可以**（直接测试私有结构体与内部状态） | 仅在 `cargo test` 时编译，发布构建零体积开销 | 验证单个模块内部不变量（如 `store.rs` 验证惰性回收后底层 `HashMap` 确实变空、`command.rs` 验证切片指针零拷贝） |
| **2. 集成测试（Integration Tests）** | 根目录 `tests/*.rs`（每个文件都是独立的外部 crate） | **不可以**（只能调用 `pub` API） | 仅在 `cargo test` 时编译 | 站在真实用户视角验证模块协作、并发一致性与公共 API 的人体工学设计 |
| **3. 文档即测试（Doc-tests）** | `//!` 模块文档与 `///` 项文档中的 ```` ``` ```` 代码块 | **不可以**（按外部 crate 编译运行） | 运行 `cargo test` 或 `cargo test --doc` 时自动提取并执行 | **彻底消灭“代码改了、文档过时了”的顽疾**！文档里的示例代码如果编译不过或断言失败，CI 直接报错 |

> **小技巧**：在 `src/lib.rs`、`src/command.rs`、`src/store.rs` 中，我们都编写了带 `assert_eq!` 的文档示例。执行 `cargo test --doc` 时，Cargo 会把它们逐一编译成独立可执行程序并验证运行结果！

---

## 三、`MiniKV` 架构全景图与第 01~08 章特性对照表

### 1. 系统数据流与架构全景图

```text
  原始命令行 (&'a str)      例如: "SET session:otp 884210 EX 35"
           │
           ▼
  ┌──────────────────────────────────────────────────────────────────┐
  │  src/command.rs :: Command::parse(&'a str)                       │
  │  • split_whitespace() + let ... else + match guard               │
  │  • 全程零堆分配，生成借用原字符串的 AST: Command<'a>              │
  │  • 非法数字通过 `?` 自动经 From<ParseIntError> 转为 KvError       │
  └──────────────────────────┬───────────────────────────────────────┘
                             │ Result<Command<'a>, KvError>
                             ▼
  ┌──────────────────────────────────────────────────────────────────┐
  │  src/store.rs :: MiniKv::execute(&self, raw_cmd: &str)           │
  │                                                                  │
  │  MiniKv (可低成本 .clone() 跨线程共享)                             │
  │   └── Arc<Inner>                                                 │
  │        ├── data: RwLock<HashMap<String, Entry>>                  │
  │        │          └─ Entry { value: String, expires_at: Option } │
  │        │          • get(): 读锁快路径 + 过期双检惰性清理            │
  │        │          • scan_prefix(): filter_map 迭代器链 + 排序     │
  │        │          • purge_expired(): HashMap::retain 原地清理     │
  │        └── hits / misses / writes / deletes: AtomicU64           │
  │                   • 无锁原子计数，不争抢数据锁                      │
  └──────────────────────────┬───────────────────────────────────────┘
                             │ Result<KvResponse, KvError>
                             ▼
             Display 格式化输出给终端 (src/main.rs) 或调用方
```

### 2. 第 01~08 章核心特性落地对照表

| 章节 | 核心知识点 | 在 `MiniKV` 中的具体落地位置 |
| :--- | :--- | :--- |
| **第 01 章：基础语法** | 不可变优先、表达式返回值、数值类型与基本控制流 | `src/command.rs`、`src/store.rs` 中的 `u64` / `usize` 与块表达式求值（如锁作用域返回值） |
| **第 02 章：所有权与借用** | 切片 `&str`、借用检查、`impl Into<String>` 灵活接参 | `MiniKv::set(&self, key: impl Into<String>, ...)` 同时接受 `&str` 和 `String` |
| **第 03 章：结构体、枚举与模式匹配** | 代数数据类型（`Command<'a>`、`KvResponse`、`KvError`）、`Option<Instant>`、`let ... else`、match guard | `Command::parse` 用 `let ... else` 消灭嵌套缩进，用 `v if v.eq_ignore_ascii_case("SET")` 零拷贝分派 |
| **第 04 章：错误处理与集合** | 自定义 `KvError`、`Display` / `Error`、`From` + `?` 自动转换、`HashMap` 与 `Vec` | `src/error.rs` 中的 `From<ParseIntError>`；`raw_ms.parse()?` 一行完成解析与错误映射 |
| **第 05 章：泛型、Trait 与生命周期** | 显式生命周期参数 `'a`、标准库 Trait 实现（`Display`、`Error`、`Default`、`Debug`、`From`） | `Command<'a>` 零拷贝 AST；`impl<'a> Command<'a>` 绑定输入缓冲区生命周期 |
| **第 06 章：闭包与迭代器** | 惰性迭代器链 `filter_map` / `filter` / `collect`、闭包排序 `sort_by`、`HashMap::retain` | `MiniKv::scan_prefix` 一步过滤前缀与过期键；`purge_expired` 原地回收过期条目 |
| **第 07 章：智能指针** | `Arc<T>` 多线程引用计数共享、内部可变性（`RwLock<T>`） | `#[derive(Clone)] pub struct MiniKv { inner: Arc<Inner> }` 句柄零数据拷贝克隆 |
| **第 08 章：无畏并发** | `RwLock` 读写分离、`AtomicU64` 原子指标、`std::thread::scope` 结构化并发与 `Send + Sync` 编译期校验 | `src/main.rs` 阶段 3 与 `tests/minikv_integration.rs` 多线程并发读写一致性验证 |

### 3. 四大工程设计亮点拆解

#### 亮点 1：`Command<'a>` 零拷贝解析（生命周期的真实价值）
在垃圾回收语言中，把 `"SET user:1001 Alice EX 500"` 拆成命令对象通常要 `split()` 出一个 `Vec<String>`，在堆上分配 4~5 次小字符串。而在 `src/command.rs` 中：

```text
原始输入缓冲 (input: &'a str):
  "SET user:1001 Alice EX 500"
       ▲         ▲
       │         └─ value: &'a str (仅存 ptr + len，16 字节，0 次堆分配)
       └─────────── key:   &'a str (仅存 ptr + len，16 字节，0 次堆分配)
```

生命周期 `'a` 由编译器静态验证：只要 `Command<'a>` 还活着，底层 `input` 就绝不会被提前释放。`command.rs` 中的单元测试 `parse_is_truly_zero_copy` 甚至通过比对裸指针地址范围，直接证明了 `key` 与 `value` 确实落在原字符串内存区间内！

#### 亮点 2：`KvError` 与 `?` 运算符的丝滑协作
在 `src/error.rs` 中我们为 `KvError` 实现了 `From<ParseIntError>`。因此解析 TTL 时，只需写：
```rust
let ms: u64 = raw_ms.parse()?;
```
一旦用户输入 `SET k v EX abc`，`str::parse` 返回的 `ParseIntError` 会被 `?` 自动转换为 `KvError::InvalidTtl(...)` 并向上冒泡，业务主路径完全没有 `match` 错误的样板噪声。

#### 亮点 3：读多写少场景的 `RwLock` + 过期双检惰性清理（Double-Checked Eviction）
查看 `src/store.rs` 中的 `MiniKv::get`：
1. **快路径只拿读锁**：多个读线程可以真正并行查询 `HashMap`，互不阻塞；
2. **绝不在持有读锁时直接拿写锁**：如果发现键已过期，先用 `{ ... }` 代码块**显式释放读锁**（否则同一线程从读锁升级写锁会立刻**死锁**！）；
3. **写锁内二次检查（Re-check）**：在释放读锁到拿到写锁的极短时间窗口内，可能有另一个写线程刚刚用新值覆盖了这个键！因此拿到写锁后必须再次判断 `is_expired(recheck_now)`，确认仍已过期才执行 `map.remove(key)`。

#### 亮点 4：无锁指标统计（`AtomicU64`）与迭代器链
- 统计 `hits` / `misses` / `writes` / `deletes` 不必和核心数据争抢同一把 `RwLock`，直接用 `AtomicU64::fetch_add(1, Ordering::Relaxed)`，由 CPU 原子指令完成累加，极低开销。
  > **🔍 初学者小贴士：`Ordering::Relaxed` 是什么？**  
  > CPU 的原子操作需要指定一个“内存顺序”参数。对于这种**纯粹独立记数、不靠这个数字去指挥其他变量读写顺序**的统计指标，直接填最轻量的 `Ordering::Relaxed`（含义：“只要保证每次 +1 自身不丢数就行，不用额外拖慢 CPU 指令流水线”）就是标准答案，初级阶段完全不必深究底层的 CPU 内存屏障理论！
- `scan_prefix` 使用 `map.iter().filter_map(...).collect()` 将前缀匹配、过期过滤与值提取合并为一次遍历，逻辑清晰且编译器可充分内联优化。

---

## 四、常见工程化避坑指南

| 常见坑点 | 错误现象 / 原因剖析 | 正确做法 |
| :--- | :--- | :--- |
| 在 `src/main.rs` 里又写了一遍 `mod store;` | 编译器会把 `store.rs` 同时编译进 `lib` 和 `bin` 两个 crate，产生“类型不兼容”或重复的 dead-code 警告 | `src/main.rs` 直接 `use rust_playground::MiniKv;`，通过库名引用 |
| 持有 `RwLockReadGuard` 时调用 `.write()` | **单线程自我死锁**（程序永久卡死） | 用 `{ let map = self.read_map(); ... }` 缩小读锁作用域，释放后再获取写锁 |
| 把 `#[cfg(test)]` 写在 `tests/` 目录文件里 | `tests/` 下本身就是测试目标，不需要也不应该加外层 `#[cfg(test)]` | `#[cfg(test)] mod tests` 仅用于 `src/` 源码文件内部 |
| 文档测试中忘记 `use crate_name::...` | Doc-test 被视作外部 crate，不能用 `crate::MiniKv` | 在文档代码块里使用完整包名：`use rust_playground::MiniKv;` |

---

## 五、动手实践与进阶扩展挑战

### 1. 源码推荐阅读顺序（循序渐进不迷路）

第一次阅读多文件 Rust 项目时，建议按**“从底层积木到顶层组装”**的顺序打开源码：
1. **[src/error.rs](../src/error.rs)**（约 60 行）：最简单纯粹，看懂如何用 `enum` + `Display` + `From` 定义业务错误；
2. **[src/command.rs](../src/command.rs)**（约 130 行）：看懂生命周期 `'a` 和 `let ... else` 如何零拷贝切分命令行；
3. **[src/store.rs](../src/store.rs)**（核心引擎）：看懂 `Arc<Inner>` + `RwLock<HashMap>` + `AtomicU64` 如何配合；
4. **[src/lib.rs](../src/lib.rs)** → **[src/main.rs](../src/main.rs)** → **[tests/minikv_integration.rs](../tests/minikv_integration.rs)**：看模块如何组装导出与并发验证。

### 2. 立即运行与全维度验证

```bash
# 1. 运行 MiniKV 综合演示程序（文本命令 + TTL 过期 + 多线程并发读写 + STATS）
cargo run

# 2. 运行全部单元测试与集成测试
cargo test --lib --bins --test minikv_integration

# 3. 运行文档测试（验证 lib.rs / command.rs / store.rs 中的文档代码全部可执行）
cargo test --doc
```

### 3. 进阶扩展挑战（巩固并跃升至生产级 Rust 工程）

如果你已经吃透了当前的 `MiniKV`，非常推荐基于现有代码继续挑战以下 4 个纯标准库扩展方向：

1. **持久化预写日志（WAL, Write-Ahead Log）**：利用 `std::fs::OpenOptions` + `std::io::BufWriter` 将每条 `SET` / `DEL` 追加写入磁盘文件，启动时按行重放日志恢复内存状态。
2. **TCP 网络服务端**：用 `std::net::TcpListener` 监听 `127.0.0.1:6379`，每来一个客户端连接就 `let db = kv.clone(); thread::spawn(...)` 处理行协议请求，用 `nc 127.0.0.1 6379` 交互式体验你自己的迷你 Redis！
3. **后台定时清理线程（Background Reaper）**：启动一个守护线程，配合 `std::sync::mpsc` 通道与 `recv_timeout`，每隔 1 秒调用一次 `kv.purge_expired()`，并在 `MiniKv` 退出时优雅发送停机信号回收线程。
4. **容量上限与 LRU 淘汰策略**：为 `MiniKv` 增加 `max_entries` 上限，结合访问时间戳或双向链表索引，在写入超过容量时自动淘汰最久未使用的键。
