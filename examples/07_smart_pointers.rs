//! 第 07 章示例：智能指针（Box / Rc / Weak / Cow）与内部可变性（Cell / RefCell）
//! 运行方式：`cargo run --example 07_smart_pointers`
//! 测试方式：`cargo test --example 07_smart_pointers`

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::mem::size_of;
use std::ops::Deref;
use std::rc::{Rc, Weak};

fn main() {
    println!("============================================================");
    println!("🦀 第 07 章：智能指针与内部可变性");
    println!("============================================================\n");

    demo_deref_and_drop();
    demo_box_recursive_ast();
    demo_rc_shared_ownership();
    demo_interior_mutability_and_weak();
    demo_cow_zero_alloc();
}

// ============================================================
// 1. 自定义智能指针：亲手实现 Deref 与 Drop
// ============================================================

struct MyBox<T> {
    label: &'static str,
    value: T,
}

impl<T> MyBox<T> {
    fn new(label: &'static str, value: T) -> Self {
        Self { label, value }
    }
}

impl<T> Deref for MyBox<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl<T> Drop for MyBox<T> {
    fn drop(&mut self) {
        println!("  [Drop] 正在按 RAII 自动释放 MyBox({})", self.label);
    }
}

fn greet_str(s: &str) {
    println!("  解引用强制转换接收 &str: \"{s}\"");
}

fn demo_deref_and_drop() {
    println!("--- [1] 智能指针本质：Deref 自动解引用与 Drop RAII 析构 ---");

    {
        let first = MyBox::new("first", String::from("Rust Smart Pointer"));
        let second = MyBox::new("second", 42_i32);

        // Deref 解引用与强制转换：&MyBox<String> -> &String -> &str 自动串联！
        println!("解引用 MyBox<i32>: *second = {}", *second);
        greet_str(&first);

        // 🧪 [动手实验 1]：禁止手动调用析构方法！取消下一行注释观察 E0040 (explicit use of destructor method)
        // first.drop();

        // 若需要提前释放资源，应使用 std::mem::drop 转移所有权使其立即析构
        println!("提前调用 std::mem::drop(first):");
        drop(first);
        println!("准备离开内部作用域（剩余 second 将按 RAII 自动 Drop）...");
    }
    println!();
}

// ============================================================
// 2. Box<T>：堆分配与递归表达式 AST
// ============================================================

/// 递归算术表达式 AST：通过 Box<Expr> 让每个子节点固定占 8 字节指针大小
#[derive(Debug)]
enum Expr {
    Num(i64),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
}

impl Expr {
    fn eval(&self) -> i64 {
        match self {
            Expr::Num(n) => *n,
            Expr::Add(lhs, rhs) => lhs.eval() + rhs.eval(),
            Expr::Mul(lhs, rhs) => lhs.eval() * rhs.eval(),
            Expr::Neg(inner) => -inner.eval(),
        }
    }
}

fn demo_box_recursive_ast() {
    println!("--- [2] Box<T>：堆分配、大数据零栈拷贝与递归 AST ---");

    // 对比大数据结构本身 vs Box 指针的栈占用
    let huge_on_heap = Box::new([0_u8; 4096]);
    println!(
        "栈上大小对比: [u8; 4096] = {} 字节, Box<[u8; 4096]> 仅占 {} 字节 (Move 只复制指针！)",
        size_of::<[u8; 4096]>(),
        size_of::<Box<[u8; 4096]>>()
    );
    let moved_box = huge_on_heap;
    println!("大数据 Box 移动后首字节 = {}", moved_box[0]);

    // 构造表达 -((2 + 3) * 4) 的递归语法树
    let ast = Expr::Neg(Box::new(Expr::Mul(
        Box::new(Expr::Add(Box::new(Expr::Num(2)), Box::new(Expr::Num(3)))),
        Box::new(Expr::Num(4)),
    )));
    println!("递归 AST -((2 + 3) * 4) 求值结果 = {}\n", ast.eval());
}

// ============================================================
// 3. Rc<T>：单线程共享多所有权
// ============================================================

fn demo_rc_shared_ownership() {
    println!("--- [3] Rc<T>：单线程引用计数共享多所有权 ---");

    let shared_cfg = Rc::new(String::from("region=ap-east-1;timeout=30s"));
    println!("初始创建 shared_cfg，strong_count = {}", Rc::strong_count(&shared_cfg));

    // 使用 Rc::clone(&x) 显式表达“仅 O(1) 递增引用计数，非深拷贝”
    let service_a = Rc::clone(&shared_cfg);
    println!("service_a 共享后，strong_count = {}", Rc::strong_count(&shared_cfg));

    {
        let service_b = Rc::clone(&shared_cfg);
        println!(
            "内部作用域 service_b 共享后，strong_count = {} (内容: \"{service_b}\")",
            Rc::strong_count(&shared_cfg)
        );
        // 两者指向堆上同一个 String 地址
        println!(
            "同一份堆数据地址验证: service_a={:p}, service_b={:p}",
            service_a.as_ptr(),
            service_b.as_ptr()
        );
    } // service_b 离开作用域，强引用计数自动 -1

    println!(
        "service_b 销毁后，strong_count 回落至 = {}\n",
        Rc::strong_count(&shared_cfg)
    );

    // 🧪 [动手实验 2]：Rc<T> 默认只允许共享只读借用！取消下一行注释观察 E0596 (cannot borrow data in an `Rc` as mutable)
    // shared_cfg.push_str(";debug=true");
}

// ============================================================
// 4. 内部可变性（Cell / RefCell）、Rc<RefCell<T>> 与 Weak<T> 防泄漏
// ============================================================

/// 演示 Cell<T>：即使自身只提供 &self 不可变接口，也能零开销记录只读命中次数
struct ReadCounter {
    hits: Cell<usize>,
}

impl ReadCounter {
    fn new() -> Self {
        Self { hits: Cell::new(0) }
    }

    /// 注意接收者是不可变的 &self！
    fn record_hit(&self) {
        self.hits.set(self.hits.get() + 1);
    }

    fn total_hits(&self) -> usize {
        self.hits.get()
    }
}

/// 树节点：父 -> 子用强引用 Rc，子 -> 父用弱引用 Weak，彻底杜绝循环引用内存泄漏！
struct TreeNode {
    name: &'static str,
    parent: RefCell<Weak<TreeNode>>,
    children: RefCell<Vec<Rc<TreeNode>>>,
}

impl Drop for TreeNode {
    fn drop(&mut self) {
        println!("  [Drop] TreeNode(\"{}\") 已正常释放，无循环引用泄漏！", self.name);
    }
}

fn demo_interior_mutability_and_weak() {
    println!("--- [4] 内部可变性 (Cell / RefCell)、Rc<RefCell<T>> 与 Weak<T> ---");

    // (a) Cell<T>：对外不可变引用 &self，内部安全更新 Copy 计数器
    let counter = ReadCounter::new();
    counter.record_hit();
    counter.record_hit();
    println!("Cell<usize> 在不可变绑定下累计命中次数: {}", counter.total_hits());

    // (b) Rc<RefCell<T>>：多个所有者共享并原地修改同一份任务列表
    let shared_tasks = Rc::new(RefCell::new(vec!["初始化日志"]));
    let worker_a = Rc::clone(&shared_tasks);
    let worker_b = Rc::clone(&shared_tasks);

    worker_a.borrow_mut().push("加载词典");
    worker_b.borrow_mut().push("启动指标采集");
    println!("Rc<RefCell<Vec>> 多方共享修改结果: {:?}", shared_tasks.borrow());

    // 🧪 [动手实验 3]：RefCell 在运行期检查读写锁！
    // 取消下面三行注释并运行，会立刻触发运行时 panic: already borrowed: BorrowMutError
    // let _active_reader = shared_tasks.borrow();
    // let mut _conflict_writer = shared_tasks.borrow_mut();
    // _conflict_writer.push("这行永远不会执行到");

    // 生产环境不确定是否已被借用时，可用 try_borrow_mut() 安全试探而非 panic
    {
        let _reader = shared_tasks.borrow();
        let attempt = shared_tasks.try_borrow_mut();
        println!("已有活跃 borrow() 时调用 try_borrow_mut() -> 优雅返回 Err: {}", attempt.is_err());
    }

    // (c) Weak<T> 打破父子节点双向关联的循环引用
    let root = Rc::new(TreeNode {
        name: "root",
        parent: RefCell::new(Weak::new()),
        children: RefCell::new(vec![]),
    });
    let leaf = Rc::new(TreeNode {
        name: "leaf",
        parent: RefCell::new(Weak::new()),
        children: RefCell::new(vec![]),
    });

    // 建立双向连接：root 强拥有 leaf；leaf 仅弱指向 root
    root.children.borrow_mut().push(Rc::clone(&leaf));
    *leaf.parent.borrow_mut() = Rc::downgrade(&root);

    println!(
        "双向关联后计数 -> root: strong={}, weak={} | leaf: strong={}, weak={}",
        Rc::strong_count(&root),
        Rc::weak_count(&root),
        Rc::strong_count(&leaf),
        Rc::weak_count(&leaf),
    );
    // 通过 Weak::upgrade() 安全访问父节点
    if let Some(parent_rc) = leaf.parent.borrow().upgrade() {
        println!("leaf 通过 Weak::upgrade() 安全回溯父节点: \"{}\"", parent_rc.name);
    }

    // 离开本函数时，root 与 leaf 会干净地触发 Drop（如果改用 Rc 存 parent，则两行 Drop 都不会打印！）
    println!("准备释放树节点...");
    drop(leaf);
    drop(root);
    println!();
}

// ============================================================
// 5. Cow<'a, str>：写时克隆，读多写少场景零分配优化
// ============================================================

/// 清洗字符串中的换行符：如果不含换行符则零分配直接借用；只有包含时才分配新 String
fn sanitize_single_line(input: &str) -> Cow<'_, str> {
    if input.contains('\n') {
        Cow::Owned(input.replace('\n', " "))
    } else {
        Cow::Borrowed(input)
    }
}

fn demo_cow_zero_alloc() {
    println!("--- [5] Cow<'a, str>：写时克隆（按需分配） ---");

    let clean = sanitize_single_line("hello rustacean");
    let dirty = sanitize_single_line("line1\nline2\nline3");

    println!(
        "干净输入 -> 形态: {}, 内容: \"{clean}\"",
        if matches!(clean, Cow::Borrowed(_)) { "Borrowed (0 堆分配)" } else { "Owned" }
    );
    println!(
        "脏数据输入 -> 形态: {}, 内容: \"{dirty}\"",
        if matches!(dirty, Cow::Owned(_)) { "Owned (按需克隆替换)" } else { "Borrowed" }
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_box_recursive_ast_eval() {
        // (10 + 5) * 3 = 45
        let expr = Expr::Mul(
            Box::new(Expr::Add(Box::new(Expr::Num(10)), Box::new(Expr::Num(5)))),
            Box::new(Expr::Num(3)),
        );
        assert_eq!(expr.eval(), 45);
        assert_eq!(Expr::Neg(Box::new(expr)).eval(), -45);
    }

    #[test]
    fn test_refcell_runtime_borrow_check() {
        let cell = RefCell::new(vec![1, 2]);
        let r1 = cell.borrow();
        let r2 = cell.borrow(); // 多个只读借用允许共存
        assert_eq!(r1.len() + r2.len(), 4);
        assert!(cell.try_borrow_mut().is_err(), "存在活跃读借用时可变借用必须失败");
        drop(r1);
        drop(r2);
        cell.borrow_mut().push(3);
        assert_eq!(*cell.borrow(), vec![1, 2, 3]);
    }

    #[test]
    fn test_weak_prevents_memory_leak() {
        let weak_ref: Weak<TreeNode>;
        {
            let parent = Rc::new(TreeNode {
                name: "p",
                parent: RefCell::new(Weak::new()),
                children: RefCell::new(vec![]),
            });
            let child = Rc::new(TreeNode {
                name: "c",
                parent: RefCell::new(Rc::downgrade(&parent)),
                children: RefCell::new(vec![]),
            });
            parent.children.borrow_mut().push(child);
            weak_ref = Rc::downgrade(&parent);
            assert!(weak_ref.upgrade().is_some());
        } // parent 与 child 离开作用域，因为子->父是弱引用，整个子树会被彻底回收
        assert!(weak_ref.upgrade().is_none(), "无循环引用时离开作用域后 Weak::upgrade 应为 None");
    }

    #[test]
    fn test_cow_zero_allocation_behavior() {
        let clean = sanitize_single_line("no-newline");
        assert!(matches!(clean, Cow::Borrowed("no-newline")));

        let dirty = sanitize_single_line("a\nb");
        assert!(matches!(dirty, Cow::Owned(_)));
        assert_eq!(dirty, "a b");
    }
}
