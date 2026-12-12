//! 通过正常链接使用同目录动态库。读取一行后退出。
fn main() {
    use std::io::Write;
    println!("{}", ws_dependency_sample::process_id());
    std::io::stdout().flush().unwrap();
    std::io::stdin().read_line(&mut String::new()).unwrap();
}
