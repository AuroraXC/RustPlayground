# 04. 常用集合与错误处理哲学 —— 堆上数据结构与可恢复错误

> **配套可运行示例**：[04_collections_and_errors.rs](../examples/04_collections_and_errors.rs)  
> **运行命令**：`cargo run --example 04_collections_and_errors` ｜ **测试命令**：`cargo test --example 04_collections_and_errors`

---

## 一、本章核心直觉

前几章我们接触的定长数组 `[T; N]` 和元组大小都在**编译期固定**并放在栈上；而真实业务中的数据量几乎总是动态增减的。Rust 标准库提供了三大最常用的**堆分配集合**，直接对应你熟悉的其他语言容器：
- **`Vec<T>`**：动态扩容数组（对应 Java `ArrayList` / Python `list` / JS `Array` / Go `slice`）；
- **`String`**：可增长的 UTF-8 字符串（对应 Java `StringBuilder` / Go `strings.Builder` + `string`）；
- **`HashMap<K, V>`**：哈希键值对字典（对应 Java `HashMap` / Python `dict` / JS `Map` / Go `map`）。

与此同时，只要程序涉及动态数据、解析或 I/O，就必然面对“出错”。对比其他语言：
- **没有隐藏的 `try / catch` 异常暗道**（在 Java/Python/JS 中，看函数签名往往不知道它会不会突然抛异常炸掉调用栈）；
- **也没有 Go 语言满屏重复的 `if err != nil { return err }`**；
- Rust 把失败明确划分为**程序 Bug 级崩溃 `panic!`** 与 **业务可恢复错误 `Result<T, E>`**，把“可能出错”清清楚楚写在函数返回值里，再用**一个字符 `?`** 完成错误的自动转换与向上传递！

---

## 二、动态数组 `Vec<T>`：扩容、安全访问与借用保护

### 1. 内存布局与堆扩容机制

`Vec<T>` 在栈上占 24 字节（64 位平台：`{ ptr, len, capacity }`），实际元素连续存储在堆上：

```text
  栈 (Stack)                           堆 (Heap) —— 连续内存块
 +----------+--------+                +----+----+----+----+
 | ptr      | 0x1000 +--------------> | 10 | 20 | 30 | __ |  (len=3, cap=4)
 | len      | 3      |                +----+----+----+----+
 | capacity | 4      |                  ^
 +----------+--------+                  |
                                     first = &v[0]  (不可变借用指向旧地址 0x1000)

  ⚠️ 假设此时允许 v.push(40) 再 v.push(50) 触发扩容：
     1. 堆上重新申请 cap=8 的新块 (例如 0x9000)
     2. 把 10, 20, 30, 40 搬迁到 0x9000，并释放旧块 0x1000！
     3. 旧引用 first 瞬间变成指向已释放内存的【悬垂指针 (Use-After-Free)】！
```

- **为什么持有 `&v[0]` 时绝对不能 `v.push(...)`？**  
  正如图中所示，`push` 可能需要重新分配更大的堆缓冲区并释放旧内存。在 C++ 中往 `std::vector` 追加元素导致旧引用/迭代器静默失效是臭名昭著的崩溃元凶；而在 Rust 中，借用检查器直接通过“存在活跃不可变借用 `&v[0]` 时禁止可变借用 `&mut v`（`push` 需要 `&mut self`）”，在编译期以 `E0502` 彻底根除这一类漏洞！
- **性能提示 —— `Vec::with_capacity(n)`**：  
  当你提前知道大概需要装多少元素时，用 `Vec::with_capacity(n)` 一次性预分配足够容量，可以避免增长过程中多次 `realloc` 与整块内存拷贝。

### 2. 安全访问 `.get(i)` vs 下标 `v[i]`

| 访问方式 | 返回类型 | 越界行为 | 适用场景 |
| :--- | :--- | :--- | :--- |
| **`v.get(i)`** | `Option<&T>`（可变版 `.get_mut(i)` 返回 `Option<&mut T>`） | 返回 `None`，绝不崩溃 | 索引来自用户输入、外部数据或不确定长度时（**绝大多数场景首选**） |
| **`v[i]`** | `&T` | 触发越界检查并立即 **`panic!`** | 你在逻辑上 100% 确定索引合法，越界即代表程序严重 Bug 时 |

### 3. 用枚举在 `Vec` 中混装不同类型的数据

在 Python 或 JS 里你可以随手写 `[1, "hello", 3.14]`，但 Rust 的 `Vec<T>` 要求所有元素必须是同一种类型。如果你确实需要在一个列表里混装整数、浮点数和文本（例如电子表格的一行单元格），地道做法是**先定义一个 `enum` 把这几种形态包起来**，再存成 `Vec<SpreadsheetCell>`：
- 编译器在编译期就能算清每个单元格占多大空间，无需像 Java 装箱 `Object` 那样额外去堆上零散分配；
- 遍历时配合 `match`，编译器还会强制提醒你处理每一种单元格类型，绝不会出现类型强转崩溃（`ClassCastException`）！

---

## 三、`String` 深入：UTF-8 变长编码的真相

`String` 底层其实就是包了一层外壳的字节数组 `Vec<u8>`，外加一条由标准库死死守住的**铁律**：里面的字节永远是合法的 **UTF-8** 编码。

### 1. 为什么 Rust 拒绝 `s[0]` 直接下标索引？

以字符串 `"A中🦀"` 为例，看看它在内存中的真实字节排布：

```text
  逻辑字符 (char):   'A'       '中'                 '🦀'
  UTF-8 字节数:      1 字节     3 字节               4 字节
  内存字节 (u8):    [0x41]    [0xE4, 0xB8, 0xAD]   [0xF0, 0x9F, 0xA6, 0x80]
  字节索引:           0         1     2     3        4     5     6     7
```

Rust 故意不为 `String` 实现整数索引（`s[0]` 直接编译报错 `E0277`），核心有两个工程原因：
1. **语义歧义与安全性**：`"中"` 占 3 个字节（`0xE4, 0xB8, 0xAD`），单独取第 0 个字节 `0xE4` 既不是 `'中'` 也不是合法字符，极易产生乱码 Bug。
2. **违背 $O(1)$ 复杂度契约**：在编程直觉中，下标访问 `s[i]` 应当是 $O(1)$ 常数时间操作；而 UTF-8 是变长编码，想找第 `i` 个字符必须从头扫描计数（$O(n)$），Rust 拒绝把 $O(n)$ 操作伪装成廉价的 `[]`。

### 2. 正确的遍历与拼接方式

- **明确告知编译器你要按什么维度遍历**：
  - `s.bytes()`：逐个产出原始字节 `u8`（适合网络协议、校验和等字节级操作）。
  - `s.chars()`：逐个产出 Unicode 标量值 `char`（每个 `char` 固定 4 字节，适合字符计数、文本分析）。
- **字符串拼接：`+` 运算符 vs `format!` 宏**：

| 拼接方式 | 底层机制与所有权影响 | 适用场景 |
| :--- | :--- | :--- |
| **`s1 + &s2`** | 底层调用 `fn add(self, s: &str) -> String`：**会 Move 走 `s1` 的所有权**并直接复用 `s1` 的堆缓冲区追加 `s2` 内容，随后 `s1` 失效！ | 只需要把一小段 `&str` 接在已有 `String` 后面且不再需要原变量（零额外主缓冲区分配） |
| **`format!("{s1}-{s2}")`** | 只借用所有参数，**不转移任何变量的所有权**，构造并返回一个全新的 `String` | 多段复杂拼接、日志/报文拼装（**可读性最好，日常首选**） |

---

## 四、`HashMap<K, V>` 与极具 Rust 特色的 Entry API

`HashMap<K, V>` 存储在堆上，要求键 `K` 实现 `Eq + Hash`（基本类型、`String`、`&str`、常见派生结构体均已满足）。

### 1. 所有权规则与查询

- **所有权转移**：插入 `map.insert(key, val)` 时，实现了 `Copy` 的值（如 `i32`）会被按位复制，而拥有堆内存的类型（如 `String`）**所有权会被 Move 进 `HashMap`**，原变量立即失效。
- **安全查询**：`map.get(&key)` 返回 `Option<&V>`，常搭配 `.copied().unwrap_or(0)` 或模式匹配使用。

### 2. Entry API：一次哈希查找完成“查改插”

在传统语言中，实现“如果键存在就加 1，不存在就初始化为 1”通常需要先 `contains_key` 再 `get_mut` 或 `insert`（做**两次哈希查找**，还容易在 Rust 里撞上多次借用冲突）。  
Rust 提供了极为优雅的 **Entry API**：

```rust
// 一行实现词频统计（仅一次哈希定位！）
*counts.entry(word).or_insert(0) += 1;
```

> **🔍 新手必问：最前面那个星号 `*` 是干嘛的？**  
> `or_insert(0)` 返回的不是数字本身，而是指向 `HashMap` 内部那个格子的**可变引用 `&mut i32`**（相当于给了你格子的门牌号）。在门牌号前面加 `*`（解引用）就是打开格子直接修改里面的数字 `+= 1`！

你也可以用 `and_modify` + `or_insert` 把“键已存在怎么改”和“首次插入填什么”拆得更清晰：

```rust
scores
    .entry(team)
    .and_modify(|score| *score += 10)
    .or_insert(10);

// 若默认值的构造开销很大，用惰性版本避免无谓计算：
cache.entry(key).or_insert_with(|| expensive_default());
```

---

## 五、错误处理哲学：`panic!` vs `Result<T, E>` 与 `?` 运算符

### 1. 不可恢复错误 vs 可恢复错误

```rust
enum Result<T, E> {
    Ok(T),   // 操作成功，携带返回值 T
    Err(E),  // 操作失败，携带错误详情 E
}
```

| 手段 | 语义与行为 | 工程实践中何时使用？ |
| :--- | :--- | :--- |
| **`panic!`** / **`unwrap()`** / **`expect("原因")`** | 立即终止当前线程（展开栈或直接 Abort），无法被常规调用者捕获恢复 | 1. 快速写原型与**单元测试**；<br>2. 逻辑上 **100% 确定绝不会失败的不变量**（例如解析硬编码的 `"127.0.0.1"`，此时优先用 `.expect("硬编码 IP 必合法")` 说明理由）；<br>3. 检测到程序自身不可恢复的严重逻辑 Bug |
| **返回 `Result<T, E>`** | 将错误作为普通返回值显式交给调用方决定（重试、降级、记录日志或继续向上传播） | **几乎所有生产代码与库代码**：文件/网络 I/O、解析外部不可信输入、配置加载、业务规则校验 |

### 2. `?` 运算符的底层魔法

在返回 `Result<T, E>`（或 `Option<T>`）的函数中，表达式末尾的 `?` 绝不是黑魔法，它等价于一段极简的 `match` 展开：

```rust
// 写法：let port: u16 = raw_port.parse()?;
// 编译器展开后的等价逻辑：
let port: u16 = match raw_port.parse() {
    Ok(val) => val,
    Err(err) => return Err(From::from(err)), // <-- 关键！自动调用 From::from 做错误类型转换！
};
```

> **💡 为什么 `?` 能把 `ParseIntError` 自动变成自定义 `ConfigError`？**  
> 正是因为展开式中的 `From::from(err)`！只要你为自定义错误枚举实现了 `From<ParseIntError>`，在返回 `Result<_, ConfigError>` 的函数里对任何返回 `Result<_, ParseIntError>` 的操作直接写 `?`，编译器就能自动完成包装并提前返回！

### 3. 零第三方依赖手写优雅的自定义业务错误

无需引入 `thiserror` 或 `anyhow`，仅靠标准库 30 行代码就能写出专业级错误类型：
1. 定义 `#[derive(Debug, PartialEq)] enum ConfigError { ... }` 覆盖所有业务失败分支；
2. 实现 `std::fmt::Display`：面向用户/日志输出清晰可读的错误文案；
3. 实现 `std::error::Error`：融入标准库错误生态（可覆写 `source(&self)` 暴露底层根因错误）；
4. 按需实现 `From<底层错误>`（如 `From<std::num::ParseIntError>`）：解锁 `?` 运算符的无痛自动转换！

---

## 六、常见编译器报错与避坑指南

| 报错代码 / 现象 | 经典错误信息 | 原因与修复策略 |
| :--- | :--- | :--- |
| `E0502` | `cannot borrow v as mutable because it is also borrowed as immutable` | 持有 `let first = &v[0];` 期间又调用了 `v.push(...)`（可能导致扩容使 `first` 悬垂）。**修复**：先拷贝出所需的值（如 `let first = v[0];`）或在修改前结束对 `first` 的使用 |
| `E0277`（字符串索引） | `the type str cannot be indexed by {integer}` | 试图对 `String`/`&str` 使用整数下标 `s[0]`。**修复**：按业务意图改用 `.bytes().nth(0)` 或 `.chars().nth(0)` |
| `E0277`（`?` 转换失败） | `` `?` couldn't convert the error to `MyError` `` | 用 `?` 传播底层错误，但目标错误未实现 `From<SourceErr>`（或在返回 `()` 的 `main` 里直接用了 `?`）。**修复**：实现 `From<SourceErr> for MyError`，或用 `.map_err(...)` 手动映射 |
| `E0382` | `borrow of moved value` | 用 `s1 + &s2` 拼接后继续读取 `s1`，或向 `HashMap::insert(k, v)` 移入 `String` 后再次使用原变量。**修复**：改用 `format!` 拼接，或在确实需要保留副本时显式 `.clone()` |
| 运行时 Panic | `byte index 1 is not a char boundary` | 对包含多字节 UTF-8 字符的字符串做字节切片 `&"你好"[0..1]` 切在了汉字中间。**修复**：使用 `.chars().take(n)` 或先通过 `.is_char_boundary(idx)` 校验 |

---

## 七、动手实践

1. 运行示例，观察 `Vec` 扩容地址变化、UTF-8 字节解剖、`HashMap` Entry API 词频统计以及带 `?` 自动转换的自定义错误链：
   ```bash
   cargo run --example 04_collections_and_errors
   ```
2. 在 [04_collections_and_errors.rs](../examples/04_collections_and_errors.rs) 中依次取消 `🧪 [动手实验 1~3]` 的注释，亲自体验编译器如何拦截 `Vec` 扩容悬垂引用、`String` 非法下标和错误转换缺失。
3. 运行单元测试验证全部逻辑与错误分支：
   ```bash
   cargo test --example 04_collections_and_errors
   ```
