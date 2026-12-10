# FastExplorer

Trình quản lý tệp thay thế File Explorer của Windows, viết bằng Rust. Mở thư mục là hiện ngay, giao diện kiểu macOS với hiệu ứng **Liquid Glass**.

- Phiên bản: **0.45.0** · Lịch sử thay đổi: [CHANGELOG.md](CHANGELOG.md) · Kế hoạch: [ROADMAP.md](ROADMAP.md)
- Tạo repo GitHub từ thư mục này: xem [GITHUB_SETUP.md](GITHUB_SETUP.md)

## Cài đặt

**Cách 1 - tải bản dựng sẵn**: vào trang *Releases* của repo, tải `FastExplorer-Setup-x.y.z.exe` (trình cài đặt) hoặc file `.zip` (chỉ có `fastexplorer.exe`, chạy được ngay).

**Cách 2 - tự build** (Windows 10/11):
1. Cài Rust: https://rustup.rs (chọn bản MSVC; cần Visual Studio Build Tools)
2. Chạy `build.bat` hoặc `cargo build --release`
3. File chạy: `target\release\fastexplorer.exe` (một file duy nhất)

## Cách dùng

### Giao diện
| Thành phần | Việc làm được |
|---|---|
| Ba nút tròn góc trái | Đỏ = đóng, vàng = thu nhỏ, xanh = phóng to |
| Vùng trống trên thanh tab | Kéo để di chuyển cửa sổ; nhấp đôi để phóng to |
| Mép / góc cửa sổ | Kéo để đổi cỡ |
| Tab | `+` mở tab mới; nút giữa chuột đóng tab; kéo tệp thả lên tab để chuyển / sao chép |
| Thanh địa chỉ | Nhấp vào các đoạn đường dẫn để nhảy; nhấp vào vùng trống hoặc `Ctrl+L` để gõ (`%APPDATA%`, `~` đều dùng được) |
| Ô tìm kiếm | Gõ để lọc tức thì; `Enter` tìm cả thư mục con (hỗ trợ `*` và `?`) |
| Nút 2 ô vuông / danh sách | Chuyển giữa xem **Chi tiết** và **Biểu tượng** (có ảnh thu nhỏ) |
| Nút khung bên phải | Bật / tắt **khung xem trước** (Ctrl+P) |
| Nút ☰ | Cài đặt: chủ đề sáng / tối, màu nhấn, kính mờ, thanh tiêu đề macOS, icon Windows, dòng sọc, mật độ hàng, cỡ icon, ngôn ngữ |
| Sidebar | Truy cập nhanh, OneDrive, thư mục đã ghim, Gần đây, ổ đĩa |

### Phím tắt
| Phím | Tác dụng |
|---|---|
| `Ctrl+T` / `Ctrl+W` / `Ctrl+Tab` | Tab mới / đóng / chuyển tab |
| `Alt+←` `Alt+→` `Alt+↑` | Lùi / tiến / lên thư mục cha |
| `Ctrl+L`, `F4` | Gõ đường dẫn |
| `Ctrl+F`, `Ctrl+E`, `F3` | Tìm kiếm |
| `Ctrl+A` | Chọn tất cả |
| `Ctrl+C` `Ctrl+X` `Ctrl+V` | Sao chép / cắt / dán (dùng clipboard Windows, dán qua lại với Explorer được) |
| `Ctrl+Z` / `Ctrl+Y` (hoặc `Ctrl+Shift+Z`) | Hoàn tác / làm lại |
| `Ctrl+K` | **Bảng lệnh**: gõ để chạy lệnh hoặc nhảy tới thư mục (↑ ↓ Enter, Esc để đóng) |
| `Ctrl+P` | Bật / tắt khung xem trước |
| `Ctrl+\` | Chia đôi cửa sổ (hai ngăn) |
| `F2` | Đổi tên; chọn nhiều mục thì mở **đổi tên hàng loạt** |
| `Del` / `Shift+Del` | Vào Thùng rác / xóa vĩnh viễn (có xác nhận) |
| `Ctrl+Shift+N` | Thư mục mới |
| `Alt+Enter` | Thuộc tính |
| `Enter` | Mở |
| Mũi tên, `Home`, `End`, `PageUp`, `PageDown` | Di chuyển vùng chọn (ở chế độ Biểu tượng, ←/→ đi theo ô) |
| Gõ chữ cái | Nhảy tới tệp bắt đầu bằng chữ đó |
| `F5` / `Ctrl+R` | Làm mới (khi chia đôi, `F5` = sao chép sang ngăn kia) |
| `Tab` | Đổi ngăn khi chia đôi |
| `F6` | Di chuyển sang ngăn kia (khi chia đôi) |

### Chuột phải
Menu của app có: Mở, Mở trong tab mới, Mở bằng…, Cắt / Sao chép / Dán, Sao chép đường dẫn, Đổi tên, Xóa, **Nén thành .zip**, **Giải nén tại đây**, Ghim, Thuộc tính.
Chọn **Thêm tùy chọn… (menu Windows)** để mở menu thật của Windows, có đủ mục của 7-Zip, Git, VS Code, Gửi tới… Giữ `Shift` khi chuột phải rồi chọn mục này để có menu mở rộng. Chuột phải vào vùng trống cũng có mục tương tự (Mới, Xem…).

### Kéo thả
- Giữa thư mục, tab, sidebar, breadcrumb: cùng ổ = di chuyển, khác ổ = sao chép; giữ `Ctrl` = sao chép, `Shift` = di chuyển.
- **Kéo tệp ra ngoài cửa sổ** để thả vào ứng dụng khác (trình duyệt, chat, Explorer…).
- Thả tệp từ Explorer vào cửa sổ để sao chép.

### Đổi tên hàng loạt
Chọn từ 2 mục trở lên, nhấn `F2`. Điền *Tìm / Thay bằng*, *Tiền tố*, *Hậu tố*, chọn kiểu chữ, bật *Đánh số* nếu cần; danh sách bên dưới cho thấy tên cũ → tên mới. Nút **Đổi tên** chỉ bật khi không có lỗi. Phần đuôi tệp (.jpg...) được giữ nguyên. Nhấn `Ctrl+Z` để hoàn tác cả loạt.

### Tìm kiếm và bộ lọc
Gõ vào ô tìm kiếm để lọc ngay trong thư mục; nhấn `Enter` để tìm cả thư mục con. Có thể thêm bộ lọc ngay trong ô (hoặc dùng nút bộ lọc cạnh ô):

| Bộ lọc | Ví dụ | Ý nghĩa |
|---|---|---|
| `kind:` | `kind:image` | image, video, audio, doc, archive, code, exe, folder |
| `ext:` | `ext:jpg,png` | theo đuôi tệp |
| `size:` | `size:>10mb`, `size:<1kb`, `size:1mb..5mb` | theo kích thước (kb, mb, gb) |
| `date:` | `date:7d`, `date:today`, `date:1y` | sửa trong khoảng thời gian (d ngày, w tuần, m tháng, y năm) |
| `content:` | `content:"xin chào"` | tệp văn bản chứa cụm từ (cần `Enter`) |
| `-từ` | `-draft` | loại các tên có chứa "draft" (`--x` để tìm đúng chữ `-x`) |
| `-ext:` | `-ext:tmp,bak` | loại các đuôi tệp |
| `path:` | `path:documents\2024` | đường dẫn đầy đủ phải chứa chuỗi này |
| `re:` | `re:^img_\d+\.jpe?g$` | tên khớp biểu thức chính quy (không phân biệt hoa thường; chạy tuyến tính nên không bị treo vì mẫu xấu; tối đa 256 ký tự) |
| `inside:` | `inside:hoadon` | file nén (zip, tar, tar.gz, tgz) có chứa mục tên khớp; chỉ đọc danh sách, không giải nén; bỏ qua file nén trên 512 MB (trừ zip) |
| `artist:` `album:` `title:` | `artist:beatles album:"abbey road"` | đọc thẻ ID3 (mp3), Vorbis (flac), iTunes (m4a, mp4); không phân biệt hoa thường, hỗ trợ `*` `?` |
| `camera:` | `camera:canon` | tên máy / hãng trong EXIF ảnh; phải chạy tìm kiếm (Enter), không dùng được ở lọc tức thời |
| `cloud:` | `cloud:only`, `cloud:pinned`, `cloud:local` | trạng thái OneDrive |

Kết hợp tự do: `báo cáo kind:doc date:30d`. Hỗ trợ `*` và `?` trong tên. Dùng "Lưu tìm kiếm này" trong menu bộ lọc để giữ lại ở sidebar. **Nhóm theo** loại / ngày / kích thước nằm trong menu *Sắp xếp*.

### Chia đôi cửa sổ
`Ctrl+\` mở ngăn thứ hai (một tab mới cùng thư mục). Ngăn có viền màu là ngăn đang dùng; thanh địa chỉ, thanh công cụ và phím tắt luôn tác động lên ngăn này. `F5` sao chép, `F6` di chuyển mục đã chọn sang thư mục của ngăn kia; cũng có thể kéo thả giữa hai ngăn. Nhấn `Ctrl+\` lần nữa (hoặc đóng một tab) để quay lại một ngăn.

### Hoàn tác
Ctrl+Z hoàn tác: sao chép / nén / giải nén (đưa tệp đã tạo vào Thùng rác), di chuyển và đổi tên (trả về chỗ cũ), xóa vào Thùng rác (khôi phục), tạo mới. **Xóa vĩnh viễn không hoàn tác được.**

### Dòng lệnh
`fastexplorer.exe <thư mục>`, `fastexplorer.exe /select,<tệp>`, `fastexplorer.exe /root,<thư mục>` (giống tham số của Explorer).

### Dùng làm trình mở thư mục mặc định (tùy chọn)
Sửa đường dẫn trong `extras\set_default_folder_handler.reg` rồi chạy; gỡ bằng `remove_default_folder_handler.reg`. Chỉ ghi vào HKCU. `Win+E` và thanh tác vụ vẫn mở Explorer gốc.

### Kính mờ không hiện?
- Windows 11 22H2+ dùng Acrylic của hệ thống. Windows 10 dùng blur-behind; nếu máy tắt hiệu ứng trong suốt (Settings → Personalization → Colors) hoặc đang bật tiết kiệm pin, app tự dùng nền gradient mô phỏng.
- Có thể tắt kính mờ trong ☰ nếu cần hiệu năng tối đa. Nếu card hiện nền đặc, bật "Transparency effects" trong cài đặt Windows.

### Thẻ màu, so sánh thư mục, tar.gz, quyền Admin (v0.6)
- **Thẻ màu**: chuột phải → *Gắn thẻ màu*. Lọc bằng `tag:red` (hoặc `tag:any`, `tag:none`) trong ô tìm kiếm.
- **So sánh thư mục**: bật chia đôi (`Ctrl+\`), mở mỗi thư mục một ngăn, `Ctrl+K` → *So sánh hai ngăn*. Chọn chiều chép để đồng bộ.
- **tar.gz**: chuột phải → *Nén thành .tar.gz*; *Giải nén tại đây* hỗ trợ `.tar`, `.tgz`, `.tar.gz`.
- **Quản trị**: chuột phải tệp exe/bat/cmd/msi → *Chạy với quyền Quản trị*; chuột phải vùng trống → *Mở Terminal (Admin) tại đây*.

### Công cụ tệp (v0.19)
- **Checksum**: chuột phải tệp, "Tính checksum…" (MD5, SHA-1, SHA-256); dán chuỗi để đối chiếu.
- **Tệp trùng lặp**: menu ☰, "Tìm tệp trùng lặp…" (quét thư mục hiện tại và thư mục con; xóa đi qua Thùng rác).
- **Xem phẳng**: menu ☰, "Xem phẳng" liệt kê mọi tệp trong thư mục con.

### Bảo mật tệp (v0.35)
- Chuột phải tệp, **Bảo mật: quyền & bỏ chặn…**: xem nguồn tải về, **Bỏ chặn** tệp tải từ Internet, xem quyền ACL.

### Thanh địa chỉ (v0.45)
- Bấm vào thanh địa chỉ rồi gõ: danh sách gợi ý thư mục hiện ra (Tab chèn, ↑↓ chọn). Bấm mũi tên `›` giữa các đoạn để nhảy sang thư mục anh em. Ctrl + lăn chuột đổi cỡ biểu tượng (kiểu lưới).

### Sao chép tới / Di chuyển tới (v0.44)
- Chuột phải → "Sao chép tới…" / "Di chuyển tới…": gõ đường dẫn hoặc chọn từ gợi ý, thư mục con. "Chọn cùng loại" chọn mọi tệp cùng đuôi.

### Chọn nhiều mục (v0.43)
- Kéo chuột trái ở vùng trống để vẽ khung chọn (Ctrl = thêm vào vùng chọn, kéo ra mép để tự cuộn).
- Ctrl+Shift+I: đảo vùng chọn. Ctrl+Shift+T: mở lại tab vừa đóng.

### Menu chuột phải, Phần mềm khác, Dòng lệnh, Thuộc tính (v0.42)
- Rê chuột lên mục menu: mục được tô màu nhấn.
- **Phần mềm khác**: mở nhanh bằng 7-Zip, Mp3tag, Notepad++, VS Code, quét Microsoft Defender; kèm các mục mà Bitdefender, Malwarebytes, 7-Zip, WinRAR… thêm vào menu Windows.
- **Dòng lệnh**: Windows Terminal / PowerShell / CMD tại thư mục, có bản Admin.
- **Thuộc tính**: thẻ Chung, Chi tiết (EXIF, thẻ nhạc, thông tin video), Bảo mật (nguồn tải về, ACL, checksum); bấm một giá trị để sao chép.

### Cột Thông tin (v0.39)
- ☰, **Cột Thông tin**: trong kiểu xem Chi tiết, nhạc hiện "Nghệ sĩ - Bài hát", ảnh hiện tên máy ảnh (đọc ngầm, chỉ các dòng đang hiện).

### Git (v0.34)
- Trong kho Git, thanh trạng thái hiện nhánh (`⎇ main`).
- ☰, **Hiện trạng thái Git trên tệp** (cần cài Git): `M` sửa, `?` chưa theo dõi, `A` mới, `D` xóa, `U` xung đột.

### Phân tích dung lượng (v0.33)
- Menu ☰, **Phân tích dung lượng thư mục…**: treemap, danh sách mục con có phần trăm, 30 tệp lớn nhất. Nhấp ô treemap để xem sâu hơn.

### Dấu trang và nhóm tab (v0.32)
- `Ctrl+D`: thêm / bỏ dấu trang thư mục hiện tại. Chuột phải dấu trang ở thanh bên để đổi tên hoặc xóa.
- Menu ☰, **Nhóm tab**: lưu bộ tab đang mở với một cái tên và mở lại sau.

### Duyệt file nén (v0.31)
- Nhấp đúp `.zip`, `.7z`, `.tar`, `.tar.gz`, `.tgz` để vào trong như thư mục (chỉ đọc). Chuột phải mục bên trong, **Trích xuất…**, hoặc kéo sang ngăn bên. Nhấp đúp một tệp để mở nó (giải ra thư mục tạm).
- Muốn mở file nén bằng ứng dụng khác: chuột phải, **Mở bằng ứng dụng mặc định**.

### Xem hex và EXIF (v0.30)
- Chuột phải tệp, **Xem hex**: xem từng trang, nhảy tới vị trí (`0x1F0`).
- Chọn một ảnh: khung xem trước hiện máy ảnh, ống kính, khẩu độ, ISO, ngày chụp, GPS (nếu có).

### Tệp mới theo mẫu, lối tắt, tháo USB (v0.29)
- Nút **Mới** (và chuột phải vùng trống): thư mục, `.txt`, `.md`, `.html`, `.json`, `.csv`, `.bat`, `.ps1` và các mẫu trong thư mục Templates của Windows.
- Chuột phải, **Tạo liên kết**, **Lối tắt (.lnk)** (Windows).
- Chuột phải ổ USB ở thanh bên, **Tháo thiết bị an toàn…**.

### Dung lượng thư mục và hàng đợi (v0.28)
- Menu ☰, "Hiện dung lượng thư mục": cột Kích thước của thư mục tự tính ở nền (xem "…" khi đang tính); `F5` tính lại.
- Sao chép / di chuyển chạy lần lượt (tắt trong ☰ nếu muốn chạy song song). Bảng tiến trình có **Tạm dừng / Tiếp tục**, tốc độ và thời gian còn lại.

### Chọn theo mẫu, liên kết, chuột lùi / tiến (v0.27)
- **Chọn theo mẫu**: `Ctrl+K`, "Chọn theo mẫu…", gõ `*.jpg;*.png` (dấu `;` ngăn cách mẫu); chọn, thêm hoặc bỏ khỏi vùng chọn.
- **Tạo liên kết**: chuột phải, "Tạo liên kết" (symlink, hardlink, junction). Symlink trên Windows cần Developer Mode hoặc Admin.
- Nút chuột bên hông = lùi / tiến.

### So sánh và tách / ghép tệp (v0.26)
- **So sánh nội dung hai tệp**: chọn đúng hai tệp văn bản, chuột phải, "So sánh nội dung hai tệp…". Hiện từng dòng thêm (xanh) / bớt (đỏ) kèm số dòng, có chế độ chỉ hiện chỗ khác. Tệp nhị phân chỉ báo là khác nhau; giới hạn 4 MB hoặc 100 000 dòng mỗi tệp.
- **Tách tệp**: chuột phải một tệp, "Tách tệp thành nhiều phần…", chọn dung lượng mỗi phần (có nút nhanh 10 / 100 / 700 MB / 1 GB / FAT32). Tạo `tên.001`, `tên.002`…; tối đa 9999 phần.
- **Ghép tệp**: chuột phải `tên.001`, "Ghép các phần…" tạo lại `tên`. Không bao giờ ghi đè; kiểm tra dung lượng trống trước; hủy hoặc lỗi giữa chừng thì xóa phần đã tạo.

### Quy tắc tô màu (v0.25)
- Menu ☰, "Quy tắc tô màu…": mỗi dòng là một truy vấn giống ô tìm kiếm kèm một màu, ví dụ `date:7d kind:file` (tệp sửa trong 7 ngày), `size:>1gb`, `ext:log ext:tmp`. Quy tắc đầu tiên khớp quyết định màu chữ của tên tệp trong cả ba kiểu xem. Tối đa 30 quy tắc; `content:` và `inside:` bị bỏ qua vì phải mở tệp.

### Gửi tới và sắp xếp tab (v0.24)
- **Gửi tới**: chuột phải tệp, "Gửi tới" liệt kê thư mục `shell:sendto` của bạn. Lối tắt trỏ tới thư mục thì tệp được **sao chép** vào đó; lối tắt trỏ tới chương trình thì chương trình được mở kèm các tệp; mục khác nhờ Windows xử lý.
- **Kéo tab sang trái / phải** để đổi thứ tự (có vạch chỉ vị trí thả). Vẫn dùng được "Chuyển sang trái / phải" trong menu chuột phải của tab.

### Regex và chế độ portable (v0.23)
- **Đổi tên hàng loạt bằng regex**: tích "Regex" cạnh ô Tìm. Dùng `$1`, `${tên}` ở ô "Thay bằng" (ví dụ tìm `^IMG_(\d+)$` thay `Ảnh-$1`). Phần đuôi tệp không bao giờ bị đổi; mẫu sai báo lỗi ngay, mẫu tối đa 256 ký tự và chạy tuyến tính nên không treo.
- **Portable**: đặt một tệp trống tên `portable.txt` cạnh `fastexplorer.exe`; cấu hình, nhật ký và dữ liệu sẽ nằm trong thư mục `data` cạnh đó thay vì `%APPDATA%`, mang được trên USB. Xóa `portable.txt` để quay lại bình thường (cấu hình cũ trong `%APPDATA%` vẫn còn nguyên).

### Ổ đĩa mạng (v0.22)
- Menu ☰, "Ánh xạ ổ đĩa mạng…": chọn chữ ổ, nhập `\\server\share` (SMB) hoặc `https://host/webdav` (WebDAV, cần dịch vụ WebClient của Windows), tên người dùng và mật khẩu nếu cần; có tùy chọn kết nối lại khi đăng nhập. Hộp thoại cũng liệt kê ổ mạng hiện có kèm nút "Ngắt kết nối". Mật khẩu chỉ chuyển cho Windows, không lưu, không ghi log.
- SFTP / FTP chưa có: dùng ổ mạng của Windows hoặc công cụ ngoài (ví dụ rclone mount) rồi mở như ổ thường.

### Xem nhanh (v0.21)
- v0.40: văn bản đọc đến 96 KB, có số dòng và ô **Tìm trong tệp** (kết quả tô vàng, ▼ ▲ / Enter để nhảy).
- v0.38: tệp mã và cấu hình (rs, py, js, c, json, toml, html, sql, md…) được tô màu cú pháp; đọc tối đa 16 KB đầu.
- Nhấn **Space** để mở cửa sổ xem nhanh mục đang chọn (ảnh, PDF, video, văn bản, thư mục); Space hoặc Esc để đóng; phím mũi tên đổi sang tệp khác ngay trong lúc xem. Chọn / bỏ chọn mục hiện tại giờ là **Ctrl+Space**. Gõ tên để nhảy tới mục vẫn dùng được dấu cách giữa chừng.

### An toàn dữ liệu (v0.20)
- Menu ☰, "Xác minh sau khi chép": so SHA-256 bản gốc và bản chép, xóa bản chép hỏng.
- Thuộc tính có ô "Chỉ đọc" và "Ẩn" (Ẩn chỉ trên Windows).

### Bảo mật
Xem [SECURITY.md](SECURITY.md). Lệnh ngoài trong `user.json` chạy chương trình bạn liệt kê, nên chỉ để lệnh bạn tin cậy.

### Tích hợp Windows (v0.12)
☰ → **Tích hợp Windows**: thêm mục "Mở bằng FastExplorer" vào menu chuột phải, hoặc đặt làm trình mở thư mục mặc định, hoặc gỡ ra. Không cần quyền Admin (chỉ ghi vào HKCU). Cửa sổ Explorer có sẵn và `Win+E` vẫn là Explorer gốc.

### Trợ năng & PDF (v0.11)
- **Tỉ lệ giao diện**: ☰ → thanh trượt, hoặc `Ctrl` + `+` / `-` / `0`. **Tương phản cao**: ☰ → ô chọn.
- Tệp PDF hiện ảnh trang đầu ở chế độ Biểu tượng / Gallery / ngăn xem trước.

### Mật khẩu cho zip, ổ mạng, cập nhật (v0.10)
- Chuột phải → **Nén .zip có mật khẩu…**; tệp `.zip` có mật khẩu: **Giải nén bằng mật khẩu…**.
- Ổ mạng ánh xạ hiện nhãn `share (\\server)`.
- ☰ → **Kiểm tra bản cập nhật** mở trang Releases (đặt `repository` trong `Cargo.toml` trước).

### Nén 7z & mật khẩu (v0.9)
- Chuột phải → **Nén thành .7z…** (nhập mật khẩu hoặc để trống). Tệp `.7z` có mật khẩu: chuột phải → **Giải nén bằng mật khẩu…**.

### Chế độ xem & 7z (v0.8)
- Bốn nút ở thanh trên: **Chi tiết**, **Biểu tượng**, **Gallery** (ảnh lớn + dải ảnh nhỏ, dùng `←` `→`) và **Cột** (kiểu Finder, `←` lên thư mục cha, `→` vào thư mục đang chọn).
- Chuột phải tệp `.7z` → **Giải nén tại đây** .

### Tuỳ biến (v0.7)
`Ctrl+K` → **Sửa tuỳ biến** mở `user.json` (tạo mẫu nếu chưa có); sửa xong chọn **Tải lại tuỳ biến**.
```json
{
  "theme": { "accent": "#FF6B35", "card_opacity": 70 },
  "shortcuts": { "Ctrl+Shift+T": "terminal", "Ctrl+Alt+C": "user:Mở bằng VS Code" },
  "commands": [
    { "name": "Mở bằng VS Code", "program": "code", "args": ["{path}"], "on": "selection" }
  ]
}
```
- Tham số: `{path}` `{dir}` `{name}` `{stem}` `{ext}`. `on` là `selection` (cho từng mục đã chọn) hoặc `folder` (một lần ở thư mục hiện tại).
- Phím tắt gán được cho mọi lệnh trong bảng lệnh (xem `Ctrl+K`) và cho lệnh của bạn bằng `user:Tên lệnh`.

## Hạn chế đã biết
- Các phần tích hợp Windows (menu hệ thống, kéo OLE ra ngoài, icon / thumbnail thật, Acrylic) được biên dịch và kiểm tra kiểu dữ liệu trên CI nhưng tác giả chưa thử trên máy Windows thật; hãy báo lỗi qua Issues.
- Chưa có: chỉ mục tìm kiếm cả ổ, ổ mạng có nhãn riêng, nhóm trong chế độ Biểu tượng, xem trước PDF / video (xem [ROADMAP.md](ROADMAP.md)).

## Cấu hình
Lưu ở `%APPDATA%\FastExplorer\config.json`. Xóa file này để về mặc định.

## Phát triển
```
cargo test            # kiểm thử lõi (chạy được trên Linux và Windows)
cargo build --release
```
Mã chỉ dành cho Windows nằm ở `src/winsys.rs` và `src/winshell.rs`. Xem [CONTRIBUTING.md](CONTRIBUTING.md).

## Giấy phép
MIT. Phông Inter theo SIL OFL 1.1 (`assets/Inter-LICENSE.txt`).
