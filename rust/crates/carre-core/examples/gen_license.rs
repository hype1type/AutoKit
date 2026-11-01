//! 生成注册码：`cargo run -q -p carre-core --example gen_license -- 机器码`
//!
//! 开发者这边用：客户把「设置 → 注册」里显示的机器码抄给你，你跑一次这个
//! 命令，把打印出来的注册码发回去。不发源码、不联网也能办。

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        // 没给机器码：顺手把本机的列出来，自己试的时候方便
        println!("本机机器码：{}", carre_core::license::machine_code());
        println!("用法：cargo run -q -p carre-core --example gen_license -- <机器码>");
        return;
    }
    for machine in &args {
        println!(
            "{}  ->  {}",
            machine,
            carre_core::license::code_for(machine)
        );
    }
}
