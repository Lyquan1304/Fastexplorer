# Changelog

Mọi thay đổi đáng chú ý của FastExplorer được ghi ở đây.
Định dạng theo [Keep a Changelog](https://keepachangelog.com/vi/1.1.0/), đánh số phiên bản theo [SemVer](https://semver.org/lang/vi/).

## [Chưa phát hành]
Xem [ROADMAP.md](ROADMAP.md).

## [0.45.0] - 2026-12-10
### Thêm
- **Gợi ý đường dẫn khi gõ ở thanh địa chỉ**: gõ `C:\Users\Jo` sẽ hiện danh sách thư mục bắt đầu bằng "Jo" (tối đa 8). **Tab** chèn mục đang chọn (và thêm dấu `\` để gõ tiếp), **↑ ↓** chọn, bấm chuột để chèn, **Enter** đi tới đường dẫn đang gõ. Chỉ liệt kê tên thư mục, không đi theo liên kết; không liệt kê gốc mạng `\\máy-chủ\` khi chưa có tên chia sẻ (tránh treo).
- **Mũi tên giữa các đoạn đường dẫn** (`›`) bấm được: mở danh sách thư mục con của đoạn đó (đánh dấu thư mục đang ở), chọn để nhảy sang thư mục anh em mà không cần lên rồi vào.
- **Ctrl + lăn chuột** đổi cỡ biểu tượng ở kiểu lưới / ảnh nhỏ (48–160 px, đồng bộ với thanh trượt).
### Ghi chú
- Chưa chạy thử trên Windows thật. Tab trong thanh địa chỉ nay dành cho gợi ý (không chuyển tiêu điểm nữa).

## [0.44.0] - 2026-12-10
### Thêm
- **Sao chép tới… / Di chuyển tới…** (chuột phải mục, hoặc Ctrl+K): hộp thoại chọn thư mục đích mà không cần mở cửa sổ thứ hai. Gõ hoặc dán đường dẫn, bấm vào thư mục con để đi sâu (có ".." để lên), hoặc chọn nhanh từ gợi ý: tab khác, dấu trang, thư mục gần đây, ổ đĩa. Ô đường dẫn báo xanh / đỏ ngay khi gõ; Enter để thực hiện. Dùng chung hàng đợi sao chép / di chuyển (tạm dừng, tốc độ, hoàn tác) như bình thường.
- **Chọn cùng loại** (chuột phải một mục, hoặc Ctrl+K): chọn mọi tệp cùng đuôi (hoặc mọi thư mục) trong danh sách đang xem.
### Ghi chú
- Thanh trạng thái đã hiện dung lượng các mục đã chọn từ v0.28; mục đó trong ROADMAP được đánh dấu xong.
- Không ghi đè: nếu tên đã có ở thư mục đích, hàng đợi tự đặt tên mới như khi dán.

## [0.43.0] - 2026-12-10
### Thêm
- **Kéo chuột vẽ khung để chọn nhiều mục** (danh sách và lưới): nhấn giữ chuột trái ở vùng trống rồi kéo; khung màu nhấn hiện ra và các mục chạm khung được chọn ngay. Giữ **Ctrl** để thêm vào vùng chọn hiện có. Kéo ra sát mép trên / dưới thì danh sách tự cuộn. Kéo bắt đầu trên một mục vẫn là kéo thả tệp như cũ.
- **Đảo vùng chọn** (Ctrl+Shift+I, hoặc Ctrl+K → "Đảo vùng chọn").
- **Mở lại tab vừa đóng** (Ctrl+Shift+T, hoặc Ctrl+K → "Mở lại tab vừa đóng"); nhớ 20 tab gần nhất (không tính tab "Máy tính này" và tab trong tệp nén).
### Ghi chú
- Ở kiểu danh sách mỗi dòng rộng hết chiều ngang, nên chỉ bắt đầu kéo khung được ở vùng trống dưới dòng cuối (kiểu lưới và ảnh nhỏ có nhiều khoảng trống hơn). Chưa chạy thử trên Windows thật.

## [0.42.0] - 2026-12-10
### Thêm
- **Menu chuột phải có hiệu ứng khi rê chuột** (theo phản hồi): mục dưới con trỏ được tô màu nhấn với chữ trắng, con trỏ đổi thành bàn tay; áp dụng cho mọi menu (mục, nền thư mục, "Mới", menu ☰, menu con).
- **Phần mềm khác** (chuột phải mục): tự tìm chương trình đã cài và cho mở nhanh bằng **7-Zip File Manager, Mp3tag** (nhạc / thư mục), **Notepad++, Visual Studio Code**; **Quét bằng Microsoft Defender** (`MpCmdRun.exe`, cửa sổ lệnh giữ lại kết quả). Ngoài ra liệt kê các mục mà phần mềm khác tự thêm vào menu chuột phải của Windows (Bitdefender, Malwarebytes, 7-Zip, WinRAR, Mp3tag…, kể cả mục trong menu con) và chạy được ngay từ đây. Danh sách được tải khi mở lần đầu rồi nhớ 30 giây.
- **Dòng lệnh** (chuột phải mục hoặc vùng trống): Windows Terminal, PowerShell, CMD, và bản **Admin** của từng loại, mở đúng thư mục; thêm lệnh trong bảng lệnh (Ctrl+K): "Mở PowerShell tại đây", "Mở CMD tại đây".
- **Thuộc tính nâng cấp**, thành 3 thẻ:
  - *Chung*: thêm dòng thuộc tính đầy đủ (Chỉ đọc, Ẩn, Hệ thống, Lưu trữ, Nén NTFS, Mã hóa, Liên kết, Ngoại tuyến), đích của liên kết, bấm vào giá trị để sao chép, nút Sao chép đường dẫn / Mở thư mục chứa / **Thuộc tính của Windows…** (hộp thoại gốc có sửa quyền, phiên bản trước).
  - *Chi tiết*: kích thước ảnh và EXIF, thẻ nhạc (Title / Artist / Album), thời lượng / độ phân giải / codec của video và nhạc.
  - *Bảo mật*: nguồn tải về (Mark of the Web), nút mở cửa sổ ACL / Bỏ chặn và Checksum.
### Bảo mật
- Chương trình ngoài chỉ chạy bằng đường dẫn đầy đủ tìm trong Program Files / LocalAppData\Programs (không lấy từ PATH hay thư mục hiện tại); đối số được đặt trong dấu nháy và bị từ chối nếu tên tệp chứa `"`; dòng quét Defender còn từ chối `% ^ !`.
- Mục do phần mềm khác thêm chỉ được liệt kê và chạy khi bạn chọn; không chạy gì khi chỉ mở menu ngoài việc hỏi danh sách từ Windows.
### Ghi chú
- Phần này gọi COM của Windows nên **chưa chạy thử trên máy thật** (chỉ kiểm tra kiểu). Một phần mềm có tiện ích menu lỗi có thể làm menu "Phần mềm khác" mở chậm. Bộ lọc loại bỏ mục gốc của Windows dựa trên tên lệnh và nhãn tiếng Anh / Việt phổ biến nên có thể còn sót vài mục gốc. Bitdefender / Malwarebytes quét qua mục menu của chính họ, chưa có dòng lệnh riêng.
- ROADMAP có thêm checklist 31 tính năng nhỏ còn thiếu.

## [0.41.0] - 2026-12-10
### Thay đổi
- **Tương phản dễ nhìn hơn mặc định** (theo phản hồi "giao diện hơi mờ" trên máy thật). Nguyên nhân chính: chữ thân bài dùng màu xám mặc định của egui (xám 140 trên nền tối). Nay:
  - Chữ chính sáng hơn: xám 225 (tối) / 28 (sáng); chữ khi rê chuột / nhấn gần trắng hoặc đen; chữ phụ (ngày sửa, loại, kích thước, chú thích) xám 168 (tối) / 85 (sáng), trước là khoảng 70.
  - Thẻ kính đục hơn (tối: alpha 150 -> 205, sáng: 165 -> 215; có blur hệ thống: 170 / 185) nên chữ không bị hình nền xuyên qua.
  - Viền thẻ và đường kẻ rõ hơn, dòng so le (zebra), nền khi rê chuột và nền ô tìm / thanh địa chỉ đậm hơn, màu chọn mục rõ hơn.
  - Xem nhanh dùng chữ phụ sáng hơn.
- "Tương phản cao" (☰) vẫn có cho ai cần mạnh hơn nữa.
### Ghi chú
- Chỉnh theo ảnh chụp, chưa thử trên nhiều màn hình; nếu vẫn chưa vừa mắt, nói rõ phần nào (chữ phụ, viền, nền chọn…) để chỉnh tiếp. Có thể chỉnh độ đục thẻ kính trong `user.json` (`theme.card_opacity`).

## [0.40.3] - 2026-12-10
### Sửa lỗi
- **Hai thanh tiêu đề và chuột bấm lệch xuống dưới** (báo cáo đầu tiên từ máy Windows thật): trên Windows có thêm thanh tiêu đề gốc (nút thu nhỏ / phóng to / đóng) nằm trên thanh tiêu đề kiểu macOS của ứng dụng, đẩy nội dung xuống và làm vị trí chuột lệch so với hình vẽ. Ứng dụng nay kiểm tra kiểu cửa sổ ở những khung hình đầu và mỗi giây, nếu thấy `WS_CAPTION` / `WS_SYSMENU` thì gỡ ra và yêu cầu Windows tính lại khung (ghi một dòng vào nhật ký lỗi khi đã gỡ).
- Nguyên nhân chưa được xác nhận trên máy thật (nghi do hiệu ứng kính DWM làm hiện lại thanh gốc). Nếu vẫn còn: mở `config.json` (thư mục cấu hình của ứng dụng), đặt `"glass": false` hoặc `"titlebar": 0`, khởi động lại.

## [0.40.2] - 2026-12-10
### Sửa
- `release.yml`: thêm nút **Run workflow** (workflow_dispatch) để chạy thử bằng tay; chạy tay thì chỉ dựng và đính kèm `.zip` / `.exe` ở Artifacts, không tạo Release (chỉ tạo khi đẩy tag `v*`). Ghi rõ trong GITHUB_SETUP.md rằng "This workflow has no runs yet" là bình thường khi chưa có tag.

## [0.40.1] - 2026-12-10
### Sửa lỗi
- Lần chạy đầu tiên trên Windows thật (GitHub Actions) cho kết quả: **bản dựng Windows biên dịch thành công, 132 / 133 bài test đạt**. Bài test duy nhất hỏng là `tree::lists_only_folders_sorted`: nó giả định thư mục bắt đầu bằng dấu chấm là "ẩn" (đúng trên Linux / macOS), còn Windows chỉ coi là ẩn khi có thuộc tính Hidden. Chương trình đúng, bài test sai: test nay đặt thuộc tính Hidden bằng `attrib +h` trên Windows.

## [0.40.0] - 2026-12-10
### Thêm
- **Xem nhanh cho văn bản** (Space) được nâng cấp: đọc đến **96 KB** (trước 16 KB), **số dòng** (bật / tắt), cuộn ngang thay vì ngắt dòng, và **ô "Tìm trong tệp"**: các kết quả được tô vàng (kết quả hiện tại màu cam), `▼` / `▲` hoặc Enter để nhảy tới kết quả kế / trước, hiện "3 / 12". Tìm không phân biệt hoa thường (chữ không dấu ASCII), tối đa 5 000 kết quả.
### Bảo mật
- Chỉ đọc tệp thường cục bộ (không symlink, không OneDrive chưa tải); tệp có byte NUL hoặc không phải UTF-8 được coi là nhị phân và không hiện dạng văn bản; vượt 96 KB thì ghi rõ "chỉ 96 KB đầu".
### Ghi chú
- Tìm chỉ trong 96 KB đã tải. Chưa có tìm bằng biểu thức chính quy hay thay thế (Xem nhanh là chỉ đọc).

## [0.39.0] - 2026-12-10
### Thêm
- **Cột "Thông tin"** trong kiểu xem Chi tiết (tùy chọn, mặc định tắt: ☰, "Cột Thông tin"): nhạc hiện "Nghệ sĩ - Bài hát" (MP3, FLAC, M4A), ảnh hiện tên máy ảnh từ EXIF. Chỉ hiện khi danh sách rộng từ 760 px trở lên.
### Hiệu năng / Bảo mật
- Chỉ đọc các dòng đang hiện trên màn hình, trên một luồng nền riêng (giao diện không bị khựng); kết quả lưu theo đường dẫn + ngày sửa nên tự cập nhật khi tệp đổi; tối đa 300 yêu cầu chờ và 20 000 mục trong bộ nhớ đệm. Dùng lại các bộ đọc đã gia cố của v0.30 / v0.36; không đọc tệp OneDrive chưa tải về.
### Ghi chú
- Chưa sắp xếp được theo cột này; chưa có cột riêng cho Album / năm / độ dài.

## [0.38.0] - 2026-12-09
### Thêm
- **Tô màu cú pháp trong Xem nhanh** (Space): chú thích, chuỗi, số, từ khóa và thẻ HTML / XML có màu riêng (sáng và tối) cho `rs c cpp h java cs go js ts css py sh ps1 bat sql json yaml toml ini cfg html xml md`. Tự viết bộ tách từ nhỏ, không thêm thư viện.
- Xem nhanh và khung xem trước đọc tối đa 16 KB đầu tệp văn bản (trước là 6 KB).
### Bảo mật
- Bộ tô màu chỉ là bộ tách từ tuyến tính, không chạy mã, không biểu thức chính quy, chỉ quét 64 KB đầu; mọi đầu vào (UTF-8 lạ, chuỗi chưa đóng) đều an toàn, có test phủ kín văn bản.
### Ghi chú
- Chỉ tô trong Xem nhanh, chưa có trong khung xem trước bên cạnh. Là bộ tách từ nên có thể tô sai ở trường hợp lạ (chuỗi nhiều dòng trong Python `"""`, chuỗi thô của Rust `r#"…"#`, lifetime `'a` trong C-like). Chưa có số dòng hay tìm trong Xem nhanh.

## [0.37.0] - 2026-12-09
### Thêm
- **Duyệt `.7z` như thư mục** (chỉ đọc), giống zip / tar: vào trong, xem danh sách và ngày sửa, mở tệp bằng ứng dụng mặc định (giải ra thư mục tạm), "Trích xuất…" ra thư mục khác. Chỉ đọc phần tiêu đề nên mở rất nhanh kể cả với tệp lớn.
### Bảo mật
- Cùng các biện pháp như zip / tar: tên mục bị làm sạch (bỏ `..`, ổ đĩa, ký tự `:`), không bao giờ ghi đè, symlink / reparse point / mục xóa (anti-item) bị bỏ qua, chặn "bom giải nén" theo kích thước khai báo, giới hạn 200 000 mục, giới hạn bộ nhớ tiêu đề 256 MB, không mở tệp OneDrive chưa tải về.
### Ghi chú
- 7z có mật khẩu (mã hóa tiêu đề hoặc nội dung) báo lỗi khi duyệt; dùng "Giải nén 7z…" có nhập mật khẩu như trước. Tệp 7z "solid" phải giải nén cả khối khi lấy một tệp nên mở một tệp nhỏ trong tệp rất lớn có thể chậm. Chưa có `.rar`, và `inside:` trong tìm kiếm chưa đọc `.7z`.

## [0.36.0] - 2026-12-09
### Thêm
- **Thẻ nhạc** trong khung xem trước: Title / Artist / Album cho MP3 (ID3v2.2, 2.3, 2.4 và ID3v1), FLAC (Vorbis comment) và M4A / MP4 (atom iTunes).
- **Bộ lọc tìm kiếm mới:** `artist:`, `album:`, `title:` (đọc thẻ nhạc) và `camera:` (tên máy / hãng trong EXIF). Kết hợp được với các bộ lọc khác, ví dụ `ext:mp3 artist:beatles size:>5mb`. Bí danh tiếng Việt: `nghesi:`, `baihat:`, `tieude:`, `may-anh:`.
### Bảo mật
- Bộ đọc thẻ giới hạn chặt: tối đa 1 MB dữ liệu thẻ, 16 MB hộp `moov`, 64 khối / hộp mức trên cùng, 512 mục Vorbis; kích thước khai báo sai (tràn số, vượt tệp) bị bỏ qua, có test với dữ liệu độc hại. Không đọc tệp OneDrive chưa tải về, không đi theo symlink.
### Ghi chú
- Các bộ lọc này cần tìm kiếm đệ quy (Enter), không dùng được ở lọc tức thời, quy tắc tô màu hay bảng lọc tại chỗ. Các bộ lọc rẻ (ext:, size:…) chạy trước nên chỉ tệp còn lại mới bị mở. Chưa có cột Artist / Album / Camera trong danh sách, chưa đọc Ogg / Opus / WMA / APE, chưa hỗ trợ ID3 mã hóa không đồng bộ (unsynchronisation).

## [0.35.0] - 2026-12-09
### Thêm
- **Cửa sổ Bảo mật** (chuột phải tệp, "Bảo mật: quyền & bỏ chặn…", chỉ trên Windows):
  - Đọc *Mark of the Web* (luồng `Zone.Identifier`): vùng (Internet, mạng nội bộ…), địa chỉ tải về, trang nguồn. Nút **Bỏ chặn tệp** xóa luồng này để Windows không hiện cảnh báo SmartScreen khi mở.
  - Xem **quyền truy cập (ACL)** qua `icacls.exe` của hệ thống, kèm chú giải ký hiệu F / M / RX / R / (I) / (OI)(CI).
### Bảo mật
- Không đi theo symlink; chỉ tệp thường mới được đọc / bỏ chặn. Hành động ghi duy nhất là xóa luồng `Zone.Identifier` và chỉ khi bạn bấm nút.
- `icacls.exe` gọi bằng đường dẫn đầy đủ trong System32, không cửa sổ console, giới hạn 8 giây và 60 000 ký tự, bỏ ký tự điều khiển. Nội dung luồng giới hạn 8 KB, chuỗi hiển thị bỏ ký tự điều khiển và cắt 500 ký tự.
### Ghi chú
- Chỉ xem ACL, chưa sửa. Chưa bỏ chặn hàng loạt cho cả thư mục. Phần Windows chưa chạy thử trên Windows thật (chỉ kiểm tra kiểu); phần đọc Zone.Identifier có test.

## [0.34.0] - 2026-12-09
### Thêm
- **Nhánh Git** ở thanh trạng thái (`⎇ main`) khi thư mục đang xem nằm trong một kho Git (nhận cả worktree / submodule và HEAD tách rời, hiện 7 ký tự đầu của commit). Chỉ đọc tệp `.git/HEAD`, không chạy chương trình nào, không cần cài Git.
- **Trạng thái Git trên tệp** (tùy chọn, mặc định tắt: ☰, "Hiện trạng thái Git trên tệp"): chữ cái màu cạnh tên: `M` sửa (cam), `A` / `?` mới hoặc chưa theo dõi (xanh lá), `D` xóa (đỏ), `R` đổi tên (xanh dương), `U` xung đột (tím). Thư mục hiện trạng thái mạnh nhất bên trong. Tự làm mới khi đổi thư mục, khi nhấn `F5` và mỗi 20 giây.
### Bảo mật
- Trạng thái Git chạy `git status` đã gia cố: tắt `core.fsmonitor` (cấu hình của kho lạ không chạy được chương trình qua đường này), không khóa tùy chọn, không hỏi mật khẩu, không cửa sổ console, giới hạn 8 giây và 32 MB đầu ra, và chỉ chạy khi bạn bật tùy chọn. Tên nhánh có ký tự điều khiển bị bỏ qua.
### Ghi chú
- Cần cài Git và `git` nằm trong PATH; nếu Git từ chối kho (ví dụ lỗi `safe.directory`) thì không hiện chữ cái. Chỉ hiện ở chế độ Chi tiết (chưa có ở dạng biểu tượng / gallery). Chưa có: lọc theo trạng thái Git, ahead / behind, lệnh commit / pull.

## [0.33.0] - 2026-12-09
### Thêm
- **Phân tích dung lượng thư mục**: menu ☰ (hoặc `Ctrl+K`), "Phân tích dung lượng thư mục…". Quét ở luồng nền và hiện: tổng dung lượng và số tệp, **treemap** các mục con lớn nhất (tối đa 60 ô, phần còn lại gộp thành ô "Khác"), danh sách mục con kèm thanh phần trăm, và **30 tệp lớn nhất** bên trong.
- Nhấp ô treemap (hoặc nhấp đúp thư mục trong danh sách) để xem sâu hơn; nút ↑ lên thư mục cha, ⟳ quét lại, "Mở trong cửa sổ chính", "Dừng" khi đang quét; nhấp đúp tệp để mở.
### Bảo mật
- Không theo symlink / junction (không đếm trùng, không ra ngoài thư mục); tôn trọng cài đặt hiện tệp ẩn; đường dẫn dài được hỗ trợ; đóng cửa sổ thì dừng quét.
### Ghi chú
- Dung lượng là kích thước tệp (không phải dung lượng cấp phát trên đĩa, nên có thể lệch với hộp thoại Thuộc tính của Windows). Thư mục không đọc được (thiếu quyền) bị bỏ qua và không báo. Chưa có chế độ quét cả ổ nhanh bằng MFT cho tính năng này.

## [0.32.0] - 2026-12-09
### Thêm
- **Dấu trang có tên**: `Ctrl+D` thêm (hoặc bỏ) dấu trang cho thư mục đang xem; hiện ở mục "DẤU TRANG" của thanh bên. Nhấp để mở, nhấp giữa để mở tab mới, chuột phải để đổi tên hoặc xóa, kéo tệp thả lên để chép / di chuyển vào đó. Tối đa 100.
- **Nhóm tab**: menu ☰, "Nhóm tab", "Lưu các tab hiện tại…" đặt tên và lưu bộ tab; bấm tên nhóm để mở lại tất cả (thành các tab mới), biểu tượng thùng rác để xóa. Lưu trùng tên thì thay nhóm cũ. Tối đa 30 nhóm, mỗi nhóm 30 tab.
### Bảo mật
- Tệp cấu hình sửa tay hoặc hỏng: danh sách dấu trang / nhóm tab bị giới hạn kích thước, tên bị bỏ ký tự điều khiển (có kiểm thử).
### Ghi chú
- Dấu trang lưu đường dẫn; nếu thư mục bị đổi tên hoặc xóa, nhấp vào sẽ báo lỗi mở thư mục. Nhóm tab chỉ lưu đường dẫn các tab (không lưu kiểu xem, bộ lọc hay vị trí cuộn). Phiên làm việc cuối cùng vẫn tự khôi phục như trước.

## [0.31.0] - 2026-12-08
### Thêm
- **Duyệt file nén như thư mục** (zip, tar, tar.gz, tgz): nhấp đúp file nén để vào bên trong; thanh địa chỉ, nút lùi / lên, tab và tìm lọc hoạt động như thư mục thường. Chỉ đọc.
- **Trích xuất**: chuột phải mục bên trong file nén, "Trích xuất…" (vào ngăn bên kia nếu đang chia đôi, nếu không thì vào thư mục chứa file nén); hoặc kéo / `F5` / `F6` sang ngăn bên. Không bao giờ ghi đè (trùng tên thì thêm "(2)"); có thể hoàn tác.
- **Mở tệp trong file nén**: nhấp đúp một tệp (dưới 200 MB) để giải ra thư mục tạm rồi mở bằng ứng dụng mặc định; thư mục tạm xóa mỗi lần khởi động.
- Chuột phải file nén: "Mở bằng ứng dụng mặc định" (giữ cách mở cũ).
### Bảo mật
- Bỏ qua mục có `..`, đường dẫn tuyệt đối / ổ đĩa, symlink, hardlink; tạo tệp bằng `create_new`; chặn mục giải ra lớn hơn kích thước khai báo; file nén tar lớn hơn 512 MB không duyệt (dùng "Giải nén"); không đọc file nén OneDrive chưa tải về.
### Ghi chú
- Chưa hỗ trợ 7z và rar khi duyệt; zip có mật khẩu xem được danh sách nhưng không trích xuất được từng mục (dùng "Giải nén" có mật khẩu). Trong file nén, các lệnh ghi (dán, đổi tên, xóa, tạo mới) bị chặn kèm thông báo. Kéo mục ra ứng dụng khác (kéo thả ngoài app) chưa hỗ trợ cho mục trong file nén. Tar / tar.gz phải đọc lướt cả file để liệt kê nên file lớn mở chậm.

## [0.30.0] - 2026-12-08
### Thêm
- **Trình xem hex**: chuột phải một tệp, "Xem hex". Xem từng trang 384 byte (offset, 16 byte hex, ký tự ASCII), nút đầu / lùi / tiến / cuối, ô "Đến vị trí" (`0x1F0`, `1F0h` hoặc số thập phân). Chỉ đọc đúng trang đang xem, không nạp cả tệp; từ chối tệp OneDrive chưa tải về và không phải tệp thường.
- **Thông tin EXIF** trong khung xem trước ảnh (jpg, tiff, heic, png, webp): máy ảnh, hãng, ống kính, ngày chụp, phơi sáng, khẩu độ, ISO, tiêu cự, phần mềm, tọa độ GPS. Dùng thư viện Rust thuần `kamadak-exif`; chỉ đọc tệp dưới 64 MB và không đọc tệp OneDrive chưa tải về.
### Ghi chú
- Chưa có cột EXIF trong danh sách và chưa lọc theo `camera:`; chưa có tìm chuỗi trong trình xem hex; chưa sửa metadata.
- Tọa độ GPS chỉ hiển thị trong khung xem trước trên máy bạn, không gửi đi đâu.

## [0.29.0] - 2026-12-08
### Thêm
- **Tạo tệp mới theo mẫu**: nút "Mới" và chuột phải vùng trống có Markdown, HTML, JSON, CSV, Batch, PowerShell, kèm mọi tệp trong thư mục Templates của Windows (`%APPDATA%\Microsoft\Windows\Templates`, tối đa 40 tệp, bỏ qua tệp OneDrive chưa tải và tệp trên 50 MB). Không bao giờ ghi đè; có thể hoàn tác.
- **Tạo lối tắt `.lnk`**: chuột phải, "Tạo liên kết", "Lối tắt (.lnk)" (chỉ Windows). Dùng Windows Script Host qua PowerShell; đường dẫn truyền bằng biến môi trường nên không thể chèn lệnh. Có thể hoàn tác.
- **Tháo thiết bị an toàn**: chuột phải ổ USB ở thanh bên, hoặc `Ctrl+K`, mở hộp thoại "Safely Remove Hardware" của Windows.
### Ghi chú
- Lối tắt và hộp thoại tháo USB gọi chương trình của Windows nên chưa kiểm chứng trên máy thật; nếu lỗi, app hiện thông báo kèm nội dung lỗi. Tạo lối tắt chạy đồng bộ (khoảng nửa giây).
- Còn lại ở nhóm P0: kiểm thử trên Windows thật + CI Windows.

## [0.28.0] - 2026-12-08
### Thêm
- **Dung lượng thư mục** trong cột Kích thước (chế độ Chi tiết): bật ở menu ☰, "Hiện dung lượng thư mục". Tính ở luồng nền, từng thư mục một, hiện "…" cho tới khi xong; không theo symlink / junction; bỏ qua thư mục OneDrive chưa tải về; rời thư mục thì dừng tính; F5 tính lại.
- **Hàng đợi sao chép / di chuyển**: các việc chạy lần lượt (tắt được ở ☰, "Sao chép / di chuyển lần lượt"); việc đang chờ hiện "Đang chờ trong hàng đợi", hủy được.
- **Tạm dừng / tiếp tục** cho sao chép, di chuyển và xóa vĩnh viễn; hiện tốc độ và **thời gian còn lại** (không tính thời gian tạm dừng).
### Ghi chú
- Việc đang tạm dừng vẫn giữ lượt trong hàng đợi: muốn chạy việc khác thì hủy việc đó hoặc tắt hàng đợi.
- Chưa sắp xếp theo dung lượng thư mục (cột vẫn sắp theo kích thước tệp); chưa có giới hạn tốc độ / ưu tiên; chưa có hộp "tạo tệp mới theo mẫu", `.lnk`, tháo USB.

## [0.27.0] - 2026-12-08
### Thêm
- **Nút chuột lùi / tiến** (hai nút bên hông chuột) đi lùi / tiến trong lịch sử thư mục.
- **Chọn theo mẫu**: bảng lệnh (`Ctrl+K`) → "Chọn theo mẫu…". Nhiều mẫu cách nhau bằng `;` (ví dụ `*.jpg;*.png`, `IMG_??.*`), không phân biệt hoa thường; ba nút: chọn, thêm vào vùng chọn, bỏ khỏi vùng chọn.
- **Tạo liên kết**: chuột phải một mục → "Tạo liên kết": symlink, hardlink (chỉ tệp thường), junction (chỉ thư mục, chỉ Windows). Tên mới là "tên - link", không bao giờ ghi đè.
### Ghi chú
- Symlink trên Windows cần bật Developer Mode hoặc chạy với quyền Admin; nếu không, app báo lỗi của Windows. Đường dẫn chứa `%`, `"` hoặc `^` bị từ chối khi tạo symlink / junction (do dùng `mklink` của cmd).
- Chưa làm trong đợt này: tạo lối tắt `.lnk`, cột dung lượng thư mục, hàng đợi sao chép tạm dừng, tháo USB an toàn.

## [0.26.1] - 2026-12-08
### Bảo mật
- So sánh hai tệp: giới hạn thời gian 4 giây (hai tệp rất khác nhau không còn làm treo cửa sổ) và từ chối đọc tệp OneDrive chưa tải về (không kích hoạt tải ngầm).
- Tách / ghép tệp: bỏ qua tệp OneDrive chưa tải về; khi ghép chỉ nhận phần là tệp thật, không theo symlink / junction.
- Cấu hình: `Config::sanitize()` giới hạn kích thước các danh sách (quy tắc màu, ghim, tìm kiếm đã lưu…) khi nạp, để tệp cấu hình hỏng hoặc bị sửa không làm chậm mỗi khung hình.
- Hộp thoại ổ mạng: xóa mật khẩu khỏi bộ nhớ ngay khi đóng.
- `cargo audit`: không có lỗ hổng chưa vá; còn 3 cảnh báo "không còn được bảo trì" chỉ ở phần phụ thuộc dành cho Linux (không vào bản Windows).
### Thêm kiểm thử
- Tổng 79 kiểm thử (diff nặng, ghép phần bị liên kết, giới hạn cấu hình).

## [0.26.0] - 2026-12-08
### Thêm
- **So sánh nội dung hai tệp** (Myers diff, thư viện `similar`): cửa sổ hiện dòng thêm / bớt có số dòng cũ - mới, tổng +/−, bật tắt "chỉ hiện chỗ khác". Chạy ở luồng nền, hủy được khi đóng cửa sổ. Giới hạn: 4 MB và 100 000 dòng mỗi tệp; tệp có byte 0 trong 8 KB đầu coi là nhị phân.
- **Tách tệp** thành `.001`, `.002`… và **ghép lại**: không ghi đè, từ chối nếu thiếu chỗ trống (chừa 16 MB), từ chối nếu cần quá 9999 phần, hủy hoặc lỗi thì dọn sạch phần đã tạo, có tiến trình và nút hủy. Ghép chỉ nhận các phần liên tiếp bắt đầu từ `.001`.
### Ghi chú
- Phần ghép không kiểm tra tính toàn vẹn (không có tổng kiểm kèm theo); hãy dùng Tính checksum để đối chiếu với tệp gốc.
- Dời sang sau: duyệt file nén như thư mục, sửa metadata.

## [0.25.0] - 2026-12-08
### Thêm
- **Quy tắc tô màu tên tệp** (menu ☰ hoặc lệnh `colorrules`): dùng chính ngôn ngữ truy vấn của ô tìm kiếm, bảy màu như thẻ màu, quy tắc đầu tiên khớp thắng, áp dụng cho kiểu xem chi tiết, biểu tượng và lưới. Có cảnh báo khi quy tắc thiếu bộ lọc; nút "Thêm ví dụ". Mốc thời gian làm mới mỗi phút nên "date:7d" luôn đúng khi app chạy lâu. Quy tắc được phân tích một lần khi thay đổi, không phân tích lại mỗi khung hình.
### Ghi chú
- Màu chỉ đổi chữ của tên; tệp bị cắt hoặc ẩn vẫn mờ đi như cũ. Cấu hình cũ không có quy tắc vẫn đọc bình thường.
- Dời sang sau: duyệt file nén như thư mục, diff hai tệp, tách / ghép tệp, sửa metadata.

## [0.24.0] - 2026-12-07
### Thêm
- **Gửi tới** trong menu chuột phải, đọc từ thư mục SendTo của Windows. Đích của lối tắt .lnk được đọc trực tiếp từ khối LinkInfo (không dùng COM, kiểm tra biên đầy đủ, có test với dữ liệu bị phá hỏng): thư mục nhận bản sao tệp (qua hàng đợi sao chép có tiến trình), chương trình `.exe` được mở kèm tệp (không qua shell, tối đa 500 tệp), các mục đặc biệt (Mail, Bluetooth...) giao lại cho Windows.
- **Kéo thả đổi chỗ tab** có vạch chỉ vị trí; tab đang dùng vẫn giữ đúng sau khi đổi chỗ (có test).
### Ghi chú
- Chưa chạy trên Windows thật: các lối tắt chỉ có IDList (như Documents, Desktop mặc định của Windows) không đọc được đích nên đi đường "nhờ Windows xử lý" - cách này mình chưa kiểm chứng được tệp có thực sự được truyền kèm hay không.
- Dời sang sau: duyệt file nén như thư mục, tô màu theo quy tắc, diff, tách / ghép, metadata.

## [0.23.0] - 2026-12-07
### Thêm
- **Đổi tên hàng loạt bằng regex** (ô tích "Regex"): nhóm `$1` / `${tên}`, xem trước trực tiếp, báo lỗi mẫu sai, bộ nhớ đệm mẫu để xem trước nhanh với nhiều tệp.
- **Chế độ portable**: tệp `portable.txt` cạnh chương trình đưa toàn bộ cấu hình, nhật ký vào thư mục `data` bên cạnh.
### Sửa lỗi / bảo mật
- Đổi tên hàng loạt: tên mới chứa `/` hoặc `\` (ví dụ thay `-` bằng `..\`) bị `with_file_name` tách thành đường dẫn nên bước kiểm tra tên không thấy dấu phân cách; trên Windows có thể đổi tệp ra ngoài thư mục đang mở. Nay kế hoạch bị chặn và báo "tên không hợp lệ". Có test.
### Ghi chú
- Dời sang sau: quy tắc tô màu theo điều kiện / tuổi tệp, so sánh nội dung hai tệp (diff), tách / ghép tệp, sửa metadata, trường động (ngày, EXIF) trong đổi tên.

## [0.22.0] - 2026-12-07
### Thêm
- **Ánh xạ / ngắt ổ đĩa mạng** (menu ☰ hoặc lệnh `netdrive`): chữ ổ chọn từ các chữ còn trống, đường dẫn SMB `\\server\share` hoặc WebDAV `https://...`, tên người dùng và mật khẩu tùy chọn, tùy chọn nhớ qua lần đăng nhập. Dùng API `WNetAddConnection2W` / `WNetCancelConnection2W` của Windows; chạy trên luồng riêng nên không treo giao diện khi mạng chậm. Đường dẫn được kiểm tra trước (từ chối `ftp://`, thiếu tên chia sẻ, ký tự điều khiển). Mã lỗi thường gặp được dịch (sai mật khẩu, không thấy máy chủ, đã có kết nối bằng tài khoản khác...).
- Mật khẩu: chỉ nằm trong bộ nhớ đến khi gọi Windows, bộ đệm được ghi đè 0 ngay sau đó; không lưu vào cấu hình, không ghi log.
### Ghi chú
- **Chưa có SFTP / FTP**: duyệt trực tiếp máy chủ từ xa cần thêm lớp nguồn tệp ảo cho toàn bộ ứng dụng (liệt kê, sao chép, xem trước) - dời sang sau v1.0 hoặc làm theo hướng gắn ổ qua rclone. Phần ánh xạ ổ mới chỉ được type-check, chưa chạy trên Windows thật.

## [0.21.0] - 2026-12-07
### Thêm
- **Xem nhanh bằng Space**: cửa sổ xem lớn cho ảnh, PDF, video (khung hình), văn bản (6000 ký tự đầu), thư mục, kèm kích thước, ngày, độ phân giải, thời lượng. Esc hoặc Space để đóng, mũi tên để đổi tệp. Không đọc tệp OneDrive chưa tải về. Chọn / bỏ chọn mục hiện tại chuyển sang Ctrl+Space.
- **Tìm trong file nén**: bộ lọc `inside:` (hoặc `zip:`) tìm tên tệp nằm trong zip, tar, tar.gz, tgz mà không giải nén. Giới hạn 200 000 mục mỗi file; tar / tar.gz trên 512 MB bị bỏ qua; gzip chỉ giải nén tối đa 2 GB để chặn bom nén.
### Ghi chú
- Dời sang sau: chỉ mục NTFS tự cập nhật bằng USN journal và lưu cache ra đĩa (phần này chỉ kiểm thử được trên Windows thật), tìm trong 7z, tìm nội dung bên trong file nén.

## [0.20.1] - 2026-12-07
### Bảo mật
- Nâng `serde_json` lên 1.0.157: vá RUSTSEC-2026-0650 (tràn stack khi phân tích JSON lồng sâu) và RUSTSEC-2026-0649. `cargo audit` hết lỗ hổng, còn 3 cảnh báo "không còn bảo trì" (zbus / zvariant, chỉ trên Linux qua AccessKit).
- Bỏ chọn "Chỉ đọc" trên Unix không còn mở quyền ghi cho mọi người (trước đây `set_readonly(false)` thêm quyền ghi cho nhóm và người khác); nay chỉ đổi bit ghi của chủ sở hữu. Áp dụng cả cho việc gỡ chỉ đọc khi xóa / ghi đè.
- Tìm tệp trùng: trước khi chuyển vào Thùng rác, kiểm tra lại từng tệp còn tồn tại và còn đúng kích thước; tệp đã đổi từ lúc quét bị bỏ qua và báo.
### Sửa lỗi
- Dòng lệnh: tham số `/select,` `/root,` `--select=` cắt chuỗi theo độ dài của bản chữ thường, có thể sai vị trí hoặc làm app sập với tên chứa ký tự như `İ`. Nay so sánh trên chuỗi gốc.
- Bộ lọc truy vấn (`get_token`) mắc lỗi cắt chuỗi tương tự; đã sửa. Thêm test cho cả hai.

## [0.20.0] - 2026-12-07
### Thêm
- **Xác minh sau khi chép** (menu ☰, mặc định tắt): sau mỗi tệp chép xong, đọc lại cả bản gốc và bản chép rồi so SHA-256. Nếu khác, bản chép hỏng bị xóa và báo lỗi; khi di chuyển giữa hai ổ, tệp gốc không bị xóa nếu xác minh thất bại. Chậm hơn khoảng gấp đôi đến gấp ba.
- **Đường dẫn dài** trên Windows: sao chép, di chuyển, xóa dùng tiền tố `\\?\` khi đường dẫn từ 240 ký tự trở lên (kể cả ổ mạng UNC).
- **Sửa thuộc tính** trong Thuộc tính: ô "Chỉ đọc" (mọi hệ điều hành) và "Ẩn" (Windows). Chỉ áp dụng cho chính mục đã chọn, không đệ quy.
### Ghi chú
- Dời sang sau: hàng đợi thao tác tệp (chạy lần lượt, tạm dừng), tiếp tục khi gặp lỗi từng tệp theo dạng danh sách thử lại, xem quyền (ACL).
- Đường dẫn dài mới áp dụng cho thao tác chép / di chuyển / xóa, chưa phủ liệt kê thư mục, xem trước, tìm kiếm.

## [0.19.0] - 2026-12-07
### Thêm
- **Checksum**: chuột phải một tệp, "Tính checksum…" (hoặc lệnh `checksum` trong bảng lệnh). Tính MD5, SHA-1 và SHA-256 cùng một lượt đọc, có thanh tiến trình, hủy được. Dán chuỗi checksum (hoặc cả dòng `sha256sum` / `md5sum`) để đối chiếu, báo khớp loại nào. Tệp OneDrive chưa tải về bị từ chối để không kích hoạt tải xuống.
- **Tìm tệp trùng lặp** (menu ☰ hoặc lệnh `duplicates`): quét thư mục hiện tại và mọi thư mục con theo ba bước (kích thước, SHA-256 của 64 KiB đầu, SHA-256 toàn bộ). Bỏ qua liên kết, tệp rỗng và tệp OneDrive chưa tải. Kết quả xếp theo dung lượng lãng phí; nút "Chọn tất cả trừ bản cũ nhất"; không cho đánh dấu hết mọi bản của một nhóm; xóa đi qua Thùng rác (có xác nhận như thường lệ).
- **Xem phẳng** (menu ☰ hoặc lệnh `flatview`): liệt kê mọi tệp của thư mục con trong một danh sách (dùng bộ tìm kiếm `kind:file *`).
### Ghi chú
- Dời sang sau: duyệt file nén như thư mục, "Gửi tới", kéo thả đổi chỗ tab, BLAKE3, thẻ Hash trong Thuộc tính (hiện là cửa sổ riêng).

## [0.18.0] - 2026-12-07
### Thêm
- **Cây thư mục** trong thanh bên (mục "Cây thư mục" dưới các ổ đĩa): bấm mũi tên để mở / thu gọn, bấm tên để đi tới, giữa chuột mở tab mới, kéo thả tệp vào thư mục như thanh bên cũ. Tự mở theo đường dẫn hiện tại. Tôn trọng tùy chọn hiện thư mục ẩn.
- **Nhớ kiểu xem và sắp xếp theo từng thư mục** (tối đa 500 thư mục gần nhất). Thư mục chưa chỉnh dùng kiểu xem chung.
- **Menu chuột phải trên tab**: nhân đôi, mở trong cửa sổ mới, chuyển trái / phải, đóng các tab khác, đóng tab.
- **Cửa sổ mới** (menu ☰): mở thêm một tiến trình FastExplorer.
- **Nhật ký lỗi**: `fastexplorer.log` cạnh `config.json` ghi thời điểm khởi động, mọi thông báo của ứng dụng và **panic kèm backtrace**; tự cắt khi vượt 1 MB. Menu ☰ có "Sao chép thông tin lỗi" (phiên bản + 60 dòng log gần nhất) và "Mở tệp nhật ký lỗi". Khi gặp lỗi, hãy dán nội dung này thay cho ảnh chụp màn hình.

### Lưu ý
- Cây thư mục đọc thư mục con ngay trên luồng giao diện khi bạn mở một nút; trên ổ mạng chậm có thể khựng ngắn.
- Chưa có: menu "Gửi tới" và kéo thả đổi chỗ tab (dời sang v0.19). Chưa thử trên Windows thật.
- Không thêm tùy chọn hiện / ẩn đuôi tệp vì FastExplorer luôn hiện đầy đủ tên.

## [0.17.0] - 2026-12-07
### Tìm kiếm
- **Loại trừ**: `-draft` (bỏ tên chứa "draft"), `-ext:tmp,bak`; `--x` để tìm đúng chữ `-x`.
- **Regex**: `re:^img_\d+` (không phân biệt hoa thường). Dùng bộ máy tuyến tính, giới hạn 256 ký tự và 1 MB nên không có ReDoS; mẫu sai chạy như chữ thường.
- **Theo đường dẫn**: `path:documents\2024`.
- Tất cả dùng được cùng chỉ mục NTFS và các bộ lọc sẵn có.

### Bảo mật
- **So sánh / đồng bộ thư mục**: bỏ qua symlink và junction; từ chối đọc / ghi xuyên qua liên kết xuất hiện sau khi quét (trước đây có thể ghi ra ngoài thư mục đích).
- **Giải nén zip** kiểm tra dung lượng trống trước khi bắt đầu (cần cả 5 % dự phòng).
- **Ảnh thu nhỏ PDF** có giới hạn 6 giây trên luồng riêng: một PDF độc hại không còn làm treo cả hàng đợi ảnh thu nhỏ.

### Sửa lỗi
- Dọn các cảnh báo mã thừa; thêm kiểm thử liên kết (Unix) và kiểm thử cú pháp tìm kiếm.

### Lưu ý
- Kiểm tra dung lượng chỉ chạy trên Windows; tar.gz và 7z chưa kiểm tra trước (zip là loại khai báo kích thước tổng trước khi giải).
- Một luồng vẽ PDF chạy quá hạn vẫn chiếm một nhân CPU cho tới khi tự xong.

## [0.16.1] - 2026-12-07
Bản vá: rà soát lỗi và bảo mật cho 0.13 – 0.16.

### Sửa lỗi
- **Thông tin âm thanh MP4/M4A sai**: đọc nhầm vị trí số kênh / tần số trong `stsd` (nên hiện sai hoặc không hiện). Đã sửa và thêm kiểm thử.
- **Chỉ mục NTFS có thể cho đường dẫn sai**: tệp có thư mục cha đã bị xoá bị gắn vào gốc ổ (`C:\tên-tệp`), có thể trùng với một tệp khác đang tồn tại. Nay chỉ chấp nhận chuỗi cha-con kết thúc ở thư mục gốc NTFS.
- Chỉ mục NTFS dùng ít RAM hơn (~một nửa): không còn lưu thêm bản chữ thường của mọi tên.

### Bảo mật
- "Luôn giữ trên thiết bị" / "Giải phóng dung lượng" gọi `attrib.exe` bằng đường dẫn đầy đủ trong `System32`, không tìm trong thư mục chương trình / thư mục hiện tại.
- Thêm kiểm thử "đột biến" cho bộ đọc MP4 / MKV / FLAC (hàng nghìn đầu vào ngẫu nhiên và bị cắt): không panic, không treo.
- `cargo audit`: không có lỗ hổng. Có 3 cảnh báo "không còn được bảo trì" (`zbus_names`, `zvariant`, `zvariant_derive`) đến từ AccessKit trên Linux; không được biên dịch vào bản Windows.

### Lưu ý
- Chỉ mục NTFS cần quyền Quản trị: khi đó cả FastExplorer chạy với quyền cao, hãy chỉ mở thư mục / tệp bạn tin cậy. Chỉ mục liệt kê tên tệp của mọi người dùng trên máy (đúng với quyền Quản trị), nhưng chỉ nằm trong RAM, không ghi ra đĩa.

## [0.16.0] - 2026-12-07
### Thêm
- **Chỉ mục NTFS**: menu ☰ → "Lập chỉ mục NTFS cho ổ này" (hoặc Ctrl+K → "index") đọc toàn bộ bảng MFT của ổ qua `FSCTL_ENUM_USN_DATA` một lần, rồi mọi tìm kiếm tên trong ổ đó được trả lời từ bộ nhớ gần như tức thì (kể cả bộ lọc `ext:`, `size:`, `date:`, `tag:`, `cloud:`...).
- "Xoá chỉ mục NTFS của ổ này" để giải phóng bộ nhớ.

### Lưu ý
- **Cần chạy FastExplorer với quyền Quản trị** để mở ổ đĩa; nếu không, ứng dụng báo lỗi và vẫn tìm bằng cách duyệt thư mục như cũ.
- Chỉ mục là ảnh chụp tại thời điểm lập: tệp mới tạo sau đó chưa xuất hiện cho tới khi lập lại; tệp đã xoá không hiện vì mỗi kết quả được kiểm tra lại trên đĩa.
- Chỉ mục nằm trong RAM (khoảng 100–150 byte mỗi tệp), mất khi đóng ứng dụng; chưa theo dõi USN journal để tự cập nhật.
- Phần đọc ổ đĩa là code Windows, mới được type-check và build CI, **chưa chạy thử trên Windows thật**. Phần dựng đường dẫn và tìm kiếm có kiểm thử tự động.

## [0.15.0] - 2026-12-07
### Thêm
- **Hỗ trợ trình đọc màn hình** (Narrator, NVDA): bật AccessKit trên Windows (UI Automation). Các hàng tệp, ô lưới, thẻ, nút đóng thẻ và nút chế độ xem nay có tên và vai trò; mỗi tệp được đọc kèm loại, kích thước, trạng thái OneDrive, "ẩn" và trạng thái đang chọn.

### Lưu ý
- Chưa thử với Narrator / NVDA thật; thanh địa chỉ, menu và hộp thoại dùng điều khiển chuẩn của egui nên có tên sẵn, còn vùng tự vẽ khác (Miller, Gallery, so sánh thư mục) chưa gắn nhãn.
- Chỉ bật trên Windows để bản dev Linux không cần thêm thư viện hệ thống.

## [0.14.0] - 2026-12-07
### Thêm
- **Thông tin video / nhạc trong ngăn xem trước**: thời lượng, độ phân giải, codec; với nhạc có thêm tần số, số kênh (FLAC hiện cả độ sâu bit). Hỗ trợ MP4, M4V, MOV, M4A, MKV, WebM, FLAC.
- Đọc bằng bộ phân tích Rust thuần, chỉ đọc phần đầu / hộp `moov` (tối đa 8 MB), có giới hạn biên và kiểm thử với tệp bị cắt / rác. Không giải mã hình, không tải tệp OneDrive chỉ có trên mạng.
- Khung hình xem trước của video vẫn lấy từ Windows (cần codec của hệ thống).

### Chưa làm
- Phát video ngay trong ứng dụng (cần thư viện giải mã lớn); để dành sau 1.0.

## [0.13.0] - 2026-12-07
### Thêm
- **Trạng thái OneDrive chi tiết**: biểu tượng đám mây = chỉ có trên mạng, **dấu ✓ xanh = luôn giữ trên thiết bị này**.
- Menu chuột phải (trong thư mục OneDrive): **Luôn giữ trên thiết bị này** / **Giải phóng dung lượng** (áp dụng cả thư mục, nhiều mục cùng lúc).
- Bộ lọc tìm kiếm `cloud:only`, `cloud:pinned`, `cloud:local` (hoặc `onedrive:...`).

### Lưu ý
- Việc ghim/giải phóng dùng `attrib +p/+u` của Windows (cần Windows 10 1809+ và OneDrive Files On-Demand); chưa thử trên Windows thật.

## [0.12.1] - 2026-12-06
Bản vá: rà soát lỗi và bảo mật.

### Sửa lỗi
- **Tệp OneDrive chỉ có trên đám mây bị tải về chỉ vì duyệt qua** (ảnh thu nhỏ, ngăn xem trước, tìm theo nội dung đều mở tệp): nay bỏ qua các tệp này.
- **Mở thư mục từ ổ đĩa gốc qua menu Windows** (`"D:\"` bị hiểu thành `D:"` hoặc "thư mục hiện tại của ổ D"): đã chuẩn hóa đường dẫn dòng lệnh.
- **Cấu hình có thể bị mất**: ghi tệp không nguyên tử nên mất điện / sập giữa chừng làm hỏng `config.json` rồi bị ghi đè bằng mặc định (mất thẻ màu, ghim, tìm kiếm đã lưu). Nay ghi qua tệp tạm + đổi tên, và tệp hỏng được giữ lại thành `config.json.bad`.
- **Đổi tên** (và đổi tên hàng loạt) từ chối tên Windows dành riêng (`CON`, `NUL`, `COM1`...) và tên kết thúc bằng dấu chấm / khoảng trắng.
- Lệnh trong `user.json` không để lại tiến trình con "zombie" sau khi chạy xong (Linux / macOS).
- Cập nhật `pin-project-lite` (bản cũ bị gỡ khỏi crates.io).

### Bảo mật
- Giải nén zip: dừng và xóa tệp nếu một mục nở ra lớn hơn kích thước nó khai báo (chống zip bomb).
- Thêm kiểm thử với **archive độc hại**: zip và tar có `../` và đường dẫn tuyệt đối, tar ghi xuyên qua symlink, 7z có `../` — tất cả bị chặn.
- Thêm `SECURITY.md` (mô hình tin cậy, giới hạn đã biết) và workflow `security.yml` chạy `cargo audit` hằng tuần.
- `cargo audit` (1617 advisory): không có lỗ hổng; `cargo clippy`: chỉ cảnh báo phong cách.

### Lưu ý
- Lệnh ngoài trong `user.json` chạy chương trình bạn chỉ định: chỉ để lệnh bạn tin cậy. Trên Windows, tệp `.cmd` / `.bat` cần gọi qua `cmd` (`"program": "cmd", "args": ["/c", "tool", "{path}"]`).

## [0.12.0] - 2026-12-06
Tích hợp Windows.

### Thêm
- **Tích hợp Windows** (menu ☰ → "Tích hợp Windows" hoặc bảng lệnh), chỉ ghi vào `HKEY_CURRENT_USER` nên **không cần quyền Admin** và gỡ được hoàn toàn:
  - **Thêm "Mở bằng FastExplorer"** vào menu chuột phải của thư mục, nền thư mục và ổ đĩa.
  - **Đặt làm trình mở thư mục mặc định**: bấm đúp thư mục từ nơi khác (Desktop, hộp thoại Chạy, ứng dụng khác) sẽ mở bằng FastExplorer.
  - **Gỡ tích hợp**: xóa mọi thứ đã thêm; chỉ bỏ lựa chọn mặc định nếu nó vẫn là của FastExplorer.
- Kiểm thử mới: nội dung các khóa registry (trích dẫn đường dẫn có dấu cách, `%1` / `%V`, không đụng vào lựa chọn mặc định khi chỉ thêm menu).

### Lưu ý
- Cửa sổ File Explorer có sẵn và phím `Win+E` vẫn mở Explorer gốc của Windows: Windows không cho thay thế hai thứ đó bằng cách đơn giản và an toàn.
- Nếu di chuyển thư mục chứa `fastexplorer.exe`, hãy chạy lại "Gỡ tích hợp" rồi thêm lại.
- Phần ghi registry đã kiểm tra kiểu và kiểm thử nội dung, **chưa chạy trên máy Windows thật**.

## [0.11.0] - 2026-12-06
Trợ năng & xem trước PDF.

### Thêm
- **Xem trước PDF**: trang đầu của tệp PDF hiện thành ảnh thu nhỏ (chế độ Biểu tượng, Gallery, ngăn xem trước), vẽ bằng thư viện Rust thuần `hayro` nên không cần cài thêm gì. PDF hỏng không làm sập ứng dụng; tệp trên 60 MB bị bỏ qua.
- **Tỉ lệ giao diện (DPI)**: thanh trượt 70–200% trong menu ☰, hoặc `Ctrl` + `+` / `-` / `0`, hoặc bảng lệnh ("Phóng to / Thu nhỏ giao diện"). Được nhớ cho lần mở sau.
- **Chế độ tương phản cao** (menu ☰ hoặc bảng lệnh): chữ trắng / đen thuần, viền rõ hơn, màu chọn đậm.
- Kiểm thử mới: vẽ trang đầu PDF, PDF hỏng và tên không phải PDF.

### Lưu ý
- PDF có mật khẩu chưa xem trước được; font ngoài chuẩn có thể hiển thị khác bản gốc.
- Bản tạo ảnh thu nhỏ PDF chỉ vẽ trang đầu. Xem trước video, chỉ mục NTFS, OneDrive chi tiết vẫn chuyển sang sau.

## [0.10.0] - 2026-12-06
Hoàn thiện: zip mật khẩu, nhãn ổ mạng, kiểm tra cập nhật.

### Thêm
- **Nén .zip có mật khẩu** (AES-256) và **Giải nén bằng mật khẩu…** cho `.zip` (chuột phải). Thiếu hoặc sai mật khẩu báo lỗi và không ghi tệp nào ra. Hộp thoại mật khẩu dùng chung với 7z.
- **Nhãn ổ đĩa mạng** (Windows): ổ ánh xạ hiển thị dạng `share (\\server)` thay vì nhãn trống.
- **Kiểm tra bản cập nhật** (menu ☰ và bảng lệnh): mở trang Releases của repository trong `Cargo.toml`; nếu bạn chưa đặt repository thật sẽ nhắc đặt (xem GITHUB_SETUP.md).
- Kiểm thử mới: zip mật khẩu (đúng / sai / thiếu), định dạng nhãn UNC.

### Lưu ý
- Lấy tên ổ mạng dùng `WNetGetConnectionW`, đã kiểm tra kiểu nhưng chưa chạy trên máy Windows thật.
- Tên zip mã hóa AES vẫn lộ tên tệp bên trong (đặc điểm của định dạng zip); dùng 7z nếu cần giấu cả tên tệp.
- Chưa tự cập nhật trong ứng dụng; chưa có xem trước PDF / video, chỉ mục NTFS, OneDrive chi tiết.

## [0.9.0] - 2026-12-06
Lưu trữ: nén 7z và mật khẩu.

### Thêm
- **Nén thành .7z** (LZMA2) cho một hoặc nhiều mục đã chọn, có thanh tiến độ và hủy được. Hộp thoại hỏi mật khẩu: để trống là không mã hóa; có mật khẩu thì dùng AES-256 và mã hóa luôn cả tên tệp.
- **Giải nén bằng mật khẩu…** cho tệp `.7z` (chuột phải). Sai mật khẩu báo lỗi và không ghi tệp nào ra.
- Kiểm thử mới: nén 7z có / không mật khẩu, giải nén lại, sai mật khẩu.

### Lưu ý
- "Giải nén tại đây" cho `.7z` vẫn dùng khi không có mật khẩu. Mật khẩu chỉ giữ trong bộ nhớ, không lưu vào cấu hình.
- Chưa mã hóa / mật khẩu cho `.zip`. Xem trước PDF / video, chỉ mục NTFS, OneDrive chi tiết, nhãn ổ mạng vẫn chuyển sang sau.

## [0.8.0] - 2026-12-06
Góc nhìn mới: Gallery, Cột (Miller), giải nén 7z.

### Thêm
- **Chế độ xem Gallery**: ảnh / biểu tượng lớn của mục hiện tại ở trên, dải ảnh thu nhỏ cuộn ngang ở dưới; `←` `→` chuyển mục, bấm vào ảnh nhỏ để chọn, nhấp đúp để mở, kéo thả và menu chuột phải như các chế độ khác.
- **Chế độ xem Cột (kiểu Finder)**: cột thư mục cha bên trái, danh sách chi tiết đầy đủ ở giữa, nội dung thư mục đang chọn ở cột bên phải. `←` lên thư mục cha, `→` vào thư mục đang chọn. Cột tự thu gọn khi cửa sổ hẹp.
- Bộ chuyển chế độ xem có 4 nút (Chi tiết / Biểu tượng / Gallery / Cột); bảng lệnh có "Xem dạng Gallery" và "Xem dạng Cột".
- **Giải nén 7z** ("Giải nén tại đây" cho tệp `.7z`), bỏ qua mục có đường dẫn thoát ra ngoài thư mục đích. Tệp 7z có mật khẩu báo lỗi, chưa hỏi mật khẩu.
- Kiểm thử mới: giải nén 7z.

### Lưu ý
- Chưa có **nén** 7z (chỉ giải nén). Gallery hiện chỉ xem trước ảnh / biểu tượng, chưa có PDF / video.
- Chuyển sang sau: xem trước PDF / video, chỉ mục NTFS, OneDrive chi tiết, nhãn ổ mạng.

## [0.7.0] - 2026-12-06
Tuỳ biến: theme, phím tắt, lệnh ngoài.

### Thêm
- **Tệp tuỳ biến `user.json`** (cùng thư mục với `config.json`): bảng lệnh `Ctrl+K` → "Sửa tuỳ biến" tạo tệp mẫu và mở nó; "Tải lại tuỳ biến" áp dụng ngay không cần khởi động lại. Lỗi trong tệp được báo bằng thông báo, không làm hỏng ứng dụng.
- **Theme tuỳ chỉnh**: `theme.accent` (mã `#RRGGBB`, thay cho các màu nhấn có sẵn) và `theme.card_opacity` (0-100, độ đậm của các thẻ kính).
- **Phím tắt tuỳ chỉnh**: `shortcuts` gán `"Ctrl+Shift+T"` (Ctrl / Shift / Alt + phím, ví dụ `F5`, `Alt+Left`, `Ctrl+\\`) cho bất kỳ lệnh nào trong bảng lệnh hoặc lệnh của bạn (`"user:Tên lệnh"`).
- **Lệnh ngoài (plugin dạng script)**: `commands` khai báo chương trình + tham số, có `{path}` `{dir}` `{name}` `{stem}` `{ext}`; `on: "selection"` chạy cho từng mục đã chọn, `on: "folder"` chạy một lần trong thư mục hiện tại. Hiện trong bảng lệnh và menu chuột phải ("Lệnh của bạn"). Không qua shell nên không lo lỗi dấu cách / ngoặc kép.
- Kiểm thử mới cho phím tắt, mã màu, thay thế tham số, nạp / kiểm tra `user.json`.

### Lưu ý
- Lệnh ngoài chạy ẩn cửa sổ console trên Windows (`CREATE_NO_WINDOW`); muốn hiện cửa sổ hãy dùng `cmd /c start ...`.
- Plugin Lua / WASM **chưa có**: v0.7 chỉ hỗ trợ lệnh ngoài. Phần chạy lệnh trên Windows chưa thử trên máy thật.

## [0.6.0] - 2026-12-05
Chuyên sâu: thẻ màu, so sánh thư mục, tar.gz, quyền Admin.

### Thêm
- **Thẻ màu** (7 màu): chuột phải → "Gắn thẻ màu"; chấm màu hiện cạnh biểu tượng ở cả chế độ Chi tiết và Biểu tượng. Thẻ được lưu trong cấu hình và đi theo tệp khi đổi tên trong ứng dụng. Lọc bằng `tag:red|orange|yellow|green|blue|purple|gray|any|none` trong ô tìm kiếm.
- **So sánh thư mục** (bật chia đôi Ctrl+\, rồi bảng lệnh → "So sánh hai ngăn"): liệt kê tệp chỉ có một bên, bên nào mới hơn, khác kích thước; nút "Chép trái → phải" / "Chép phải → trái" để đồng bộ, có thanh tiến độ, tự quét lại sau khi chép.
- **Nén .tar.gz** và **giải nén .tar / .tgz / .tar.gz** (chống ghi ra ngoài thư mục đích).
- **Chạy với quyền Quản trị** (exe / bat / cmd / msi) và **Mở Terminal (Admin) tại đây** (Windows, dùng ShellExecute "runas").
- Kiểm thử mới: tar.gz, thẻ màu, so sánh/đồng bộ thư mục, bộ lọc `tag:`.

### Lưu ý
- Phần quyền Admin chỉ chạy trên Windows; đã kiểm tra kiểu bằng `--cfg fe_wincheck` và CI windows-latest, chưa chạy thử trên máy Windows thật.
- Chuyển sang bản sau: 7z, xem trước PDF / video, chế độ Cột / Gallery, chỉ mục NTFS USN, trạng thái OneDrive chi tiết, nhãn ổ mạng.

## [0.5.0] - 2026-12-05
Tìm kiếm mạnh và nhóm tệp.

### Thêm
- **Bộ lọc trong ô tìm kiếm**: `kind:image|video|audio|doc|archive|code|exe|folder`, `ext:jpg,png`, `size:>10mb` / `size:<1mb` / `size:1mb..10mb`, `date:today|7d|30d|1y`, `content:từ khóa` (dùng "ngoặc kép" cho cụm từ). Kết hợp tự do với từ khóa tên, ví dụ `báo cáo kind:doc date:30d`. Nhiều từ khóa tên phải cùng khớp. Bộ lọc áp dụng ngay khi gõ; `Enter` tìm cả thư mục con.
- **Menu bộ lọc** (nút cạnh ô tìm kiếm): chọn loại / kích thước / ngày bằng chuột, không cần nhớ cú pháp.
- **Tìm theo nội dung** tệp văn bản (`content:`): đọc từng tệp ở luồng nền, bỏ qua tệp nhị phân và tệp trên 8 MB, hủy được bất cứ lúc nào.
- **Lưu tìm kiếm**: mục "TÌM KIẾM ĐÃ LƯU" ở sidebar (nhấp để chạy trong thư mục hiện tại, chuột phải để xóa), lệnh "Lưu tìm kiếm hiện tại" trong bảng lệnh.
- **Nhóm theo** loại / ngày sửa / kích thước (menu Sắp xếp hoặc bảng lệnh) với tiêu đề nhóm màu nhấn; kiểu sắp xếp vẫn giữ trong từng nhóm, phím mũi tên cuộn đúng khi có tiêu đề nhóm.
- Kiểm thử mới cho cú pháp truy vấn, khớp bộ lọc, chỉnh token và tìm nội dung.

### Thay đổi
- Tìm đệ quy kiểm tra tên trước khi đọc metadata nên nhanh hơn khi có từ khóa tên.

### Ghi chú
- Nhóm chưa áp dụng ở chế độ Biểu tượng và khi đang hiển thị kết quả tìm đệ quy.
- Chỉ mục tìm kiếm tức thì cho cả ổ (NTFS USN) cần quyền Admin và chỉ chạy trên Windows, chuyển sang v0.6.

## [0.4.0] - 2026-12-05
Bố cục hai ngăn và các mục mạng / đám mây.

### Thêm
- **Chia đôi cửa sổ**: Ctrl+\ (hoặc ☰, hoặc bảng lệnh) mở ngăn thứ hai bên cạnh. Mỗi ngăn là một tab riêng, ngăn đang dùng có viền màu nhấn; nhấp vào ngăn hoặc nhấn **Tab** để đổi ngăn. **F5** sao chép và **F6** di chuyển mục đã chọn sang thư mục của ngăn kia (khi chia đôi, làm mới dùng Ctrl+R). Kéo thả giữa hai ngăn hoạt động như giữa các thư mục.
- **Mục WSL** trong Truy cập nhanh nếu máy có WSL; dò ở luồng nền nên không làm chậm lúc mở app.
- **Biểu tượng đám mây** cạnh tệp OneDrive chỉ có trên mạng (chưa tải về máy).

### Thay đổi
- Danh sách tự ẩn cột *Loại* khi ngăn hẹp hơn 560 px và cột *Ngày sửa* khi hẹp hơn 400 px, để tên tệp luôn đọc được.
- Các mã định danh của tiêu đề cột tách theo từng tab (tránh xung đột khi hiển thị hai ngăn).
- Phím tắt F5 làm mới khi không chia đôi; Ctrl+R luôn là làm mới.

### Ghi chú
- Thanh dung lượng ổ đĩa (đỏ khi đầy trên 90%) đã có từ trước và được liệt kê trong lộ trình v0.4.
- Nhóm theo loại / ngày / kích thước chuyển sang v0.5.

## [0.3.0] - 2026-12-05
Làm việc nhanh hơn: bảng lệnh, đổi tên hàng loạt, xem trước, gần đây.

### Thêm
- **Bảng lệnh (Ctrl+K)**: gõ để chạy lệnh (tab mới, đổi view, bật/tắt kính mờ, nén, đổi tên hàng loạt, giao diện sáng/tối...) hoặc nhảy tới thư mục Truy cập nhanh / đã ghim / gần đây / ổ đĩa; gõ đường dẫn đầy đủ để mở thẳng. Kết quả xếp theo độ khớp, ↑ ↓ Enter Esc.
- **Đổi tên hàng loạt**: chọn nhiều mục rồi nhấn F2 (hoặc chuột phải, hoặc bảng lệnh). Tìm / thay, tiền tố, hậu tố, chữ thường / HOA / Title Case, đánh số có chọn số bắt đầu và số chữ số; phần mở rộng không bị đụng tới. Xem trước từng tên mới, báo lỗi trước khi đổi (tên trùng, ký tự cấm, trùng tệp đã có). Đổi qua tên tạm nên hoán đổi a↔b hoạt động; lỗi giữa chừng sẽ khôi phục. Hoàn tác được bằng Ctrl+Z.
- **Khung xem trước** (nút trên thanh công cụ hoặc Ctrl+P): thumbnail lớn, tên, loại, kích thước, ngày sửa, kích thước ảnh, số mục của thư mục, vị trí; tệp văn bản / mã nguồn hiện nội dung đầu tệp. Kéo mép để đổi độ rộng.
- **Gần đây** trong sidebar: 5 thư mục vừa mở; lưu 12 thư mục gần nhất cho bảng lệnh.
- **Mật độ hàng** (Gọn / Thường / Rộng) và **dòng sọc xen kẽ** trong menu ☰.
- Kiểm thử mới cho đổi tên hàng loạt (đặt tên, hoán đổi, xung đột).

### Thay đổi
- F2 khi chọn nhiều mục mở hộp thoại đổi tên hàng loạt (một mục vẫn đổi tên tại chỗ).
- ROADMAP viết lại đầy đủ theo nhóm chức năng và từng phiên bản đến v1.0.

## [0.2.0] - 2026-12-05
Nâng cấp toàn diện: giao diện macOS + Liquid Glass và gỡ các giới hạn của v0.1.

### Thêm
- **Giao diện kiểu macOS**: thanh tiêu đề tự vẽ với 3 nút đèn giao thông (đóng / thu nhỏ / phóng to), kéo cửa sổ bằng vùng trống, nhấp đôi để phóng to, kéo mép để đổi cỡ; tab dạng viên thuốc; thanh địa chỉ và ô tìm kiếm bo tròn; sidebar và vùng tệp là các thẻ nổi bo góc.
- **Liquid Glass**: cửa sổ trong suốt; Windows 11 dùng Acrylic (DWM system backdrop), Windows 10 dùng blur-behind (SetWindowCompositionAttribute); nếu hệ thống không hỗ trợ thì dùng nền gradient mô phỏng. Bật/tắt ngay trong menu ☰.
- **Màu nhấn**: 7 màu theo bảng màu Apple, đổi trong menu ☰.
- **Phông Inter** nhúng sẵn (kèm giấy phép OFL), Segoe UI / Microsoft YaHei / Malgun / Yu Gothic làm phông dự phòng cho tiếng Việt, Trung, Hàn, Nhật.
- **Chế độ xem Biểu tượng (lưới)** với ảnh thu nhỏ: ảnh (jpg, png, gif, webp, bmp, ico, tiff) giải mã ở luồng nền; video / tài liệu lấy thumbnail của Windows. Thanh trượt đổi cỡ icon; phím mũi tên di chuyển theo cột.
- **Nút chuyển view** Chi tiết / Biểu tượng trên thanh công cụ.
- **Icon thật của Windows** cho từng loại tệp (tùy chọn, bật mặc định) qua `IShellItemImageFactory`, có cache và hàng đợi để cuộn không giật.
- **Menu chuột phải của Windows** ("Thêm tùy chọn…"): hiện đúng các mục 7-Zip, Git, VS Code, Gửi tới, Mở bằng... (IContextMenu2/3, cả menu cho vùng trống thư mục). Giữ Shift để có menu mở rộng. "Đổi tên" và "Xóa" từ menu này được app xử lý bằng chức năng riêng.
- **Kéo tệp ra ngoài** sang ứng dụng khác (kéo OLE thật): kéo con trỏ ra khỏi cửa sổ là bắt đầu kéo tệp.
- **Hoàn tác / Làm lại** (Ctrl+Z / Ctrl+Y hoặc Ctrl+Shift+Z) cho sao chép, di chuyển, xóa vào Thùng rác, đổi tên, tạo mới, nén và giải nén; có nút trên thanh công cụ.
- **Nén .zip** và **Giải nén tại đây** chạy nền có tiến độ và nút Hủy; chặn đường dẫn nguy hiểm (zip-slip) khi giải nén.
- Mục **OneDrive** trong Truy cập nhanh khi máy có OneDrive.
- Bộ kiểm thử mới cho nén / giải nén; nhật ký thao tác dùng cho Undo.

### Thay đổi
- Menu chuột phải của app dùng chung cho cả hai chế độ xem; thêm "Nén thành .zip", "Giải nén tại đây".
- Thanh công cụ tách thành các thẻ; không còn đường kẻ phân chia panel.
- Cấu hình mới: `glass`, `accent`, `titlebar`, `view_mode`, `icon_size`, `sys_icons` (cấu hình cũ vẫn đọc được).
- Phiên bản gói: 0.2.0; thêm metadata cho Cargo và GitHub.

### Sửa
- Phím tắt Ctrl+phím đọc modifier từ chính sự kiện phím nên không còn bị bỏ sót.

### Lưu ý
- Phần tích hợp Windows mới (menu hệ thống, kéo OLE, icon/thumbnail, Acrylic) được kiểm tra kiểu dữ liệu và build trên CI `windows-latest`, nhưng tác giả chưa chạy thử trên máy Windows thật. Nếu gặp lỗi, mở Issue kèm ảnh chụp.

## [0.1.0] - 2026-12-02
Bản đầu tiên.

### Thêm
- Tab (Ctrl+T / Ctrl+W / Ctrl+Tab), khôi phục tab và kích thước cửa sổ.
- Thanh địa chỉ breadcrumb, Ctrl+L gõ đường dẫn (hỗ trợ `%BIEN%`, `~`).
- Danh sách ảo hóa; đọc thư mục ở luồng nền, hiện lô đầu tiên ngay; sắp xếp tự nhiên, thư mục lên đầu, kéo cột đổi độ rộng.
- Lọc tức thì, Enter = tìm đệ quy (hỗ trợ `*` và `?`).
- Tự làm mới khi thư mục thay đổi.
- Sao chép / di chuyển / xóa chạy nền, tiến độ, tốc độ, Hủy, hỏi khi trùng tên.
- Clipboard Windows (CF_HDROP), Thùng rác, xóa vĩnh viễn.
- Kéo thả giữa thư mục / tab / sidebar / breadcrumb; thả tệp từ Explorer vào app.
- Đổi tên tại chỗ, thư mục / tệp mới, thuộc tính, ghim thư mục.
- Giao diện sáng / tối / theo hệ thống, tiếng Việt / English.
- Tham số kiểu Explorer: `<thư mục>`, `/select,`, `/root,`.
