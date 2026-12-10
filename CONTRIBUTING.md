# Đóng góp

1. Fork, tạo nhánh từ `main`.
2. `cargo test` và `cargo build --release` phải chạy được (CI chạy trên `windows-latest`).
3. Mỗi thay đổi người dùng nhìn thấy phải có dòng trong `CHANGELOG.md`, mục "Chưa phát hành".
4. Mã chỉ dành cho Windows nằm trong `src/winsys.rs` và `src/winshell.rs`; phần còn lại phải biên dịch được trên Linux để dễ kiểm thử.
5. Dự án dùng edition 2021, không dùng khối `extern` thô: gọi Win32 qua crate `windows-sys`.
