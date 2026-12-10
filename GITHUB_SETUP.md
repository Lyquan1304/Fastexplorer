# Đưa FastExplorer lên GitHub

## 1. Tạo repo
1. Vào https://github.com/new, đặt tên `fastexplorer`, chọn Public hoặc Private, **không** tick thêm README / .gitignore / license (đã có sẵn trong thư mục).
2. Giải nén gói này, mở terminal trong thư mục `fastexplorer`:

```
git init -b main
git add .
git commit -m "FastExplorer v0.40.1"
git remote add origin https://github.com/TEN-CUA-BAN/fastexplorer.git
git push -u origin main
```

3. Sửa `repository = "https://github.com/YOUR-USER/fastexplorer"` trong `Cargo.toml` thành địa chỉ repo của bạn.

## 2. CI tự chạy
Mỗi lần push, tab **Actions** chạy `.github/workflows/ci.yml`: build + test trên `windows-latest`, kiểm tra kiểu trên Linux, và lưu `fastexplorer.exe` ở mục Artifacts. Đây cũng là nơi biên dịch mã Windows lần đầu - nếu có lỗi, copy log gửi lại để sửa.

## 3. Phát hành phiên bản
```
git tag v0.45.0
git push origin v0.45.0
```
Workflow `release.yml` **chỉ chạy khi bạn đẩy tag** `v*` (nên tab Actions hiện "This workflow has no runs yet" cho tới lúc đó - đó không phải lỗi). Muốn thử mà chưa tạo Release: tab **Actions → Release → Run workflow** (dựng và đính kèm tệp ở mục Artifacts, không tạo Release). Workflow build, đóng gói `.zip` và trình cài đặt `.exe` (Inno Setup), rồi tạo trang Release. Trước khi gắn tag: cập nhật số phiên bản trong `Cargo.toml` và `installer/FastExplorer.iss` (mặc định), và chuyển mục "Chưa phát hành" của `CHANGELOG.md` thành số phiên bản mới.

## 4. Quy trình cho mỗi phiên bản
1. Làm việc trên nhánh, ghi thay đổi vào `CHANGELOG.md` (mục "Chưa phát hành").
2. Cập nhật trạng thái trong `ROADMAP.md`.
3. Merge vào `main`, đợi CI xanh.
4. Gắn tag `vX.Y.Z`.

## Gợi ý
- Bật *Settings → Branches → Branch protection* cho `main` và yêu cầu CI xanh.
- Bật *Discussions* nếu muốn nhận góp ý.
- Windows SmartScreen có thể cảnh báo file `.exe` chưa ký số; ký số nằm trong lộ trình v1.0.
