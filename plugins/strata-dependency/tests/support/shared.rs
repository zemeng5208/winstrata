//! 在受测程序的私有目录编译为真实的动态库。
pub fn process_id() -> u32 {
    std::process::id()
}
