# Lộ trình FastExplorer

Trạng thái: ✅ xong · 🚧 đang làm · 🗓 dự kiến · 💡 ý tưởng
Mỗi phiên bản ghi ở [CHANGELOG.md](CHANGELOG.md) khi phát hành.

## Tổng quan theo nhóm chức năng

| Nhóm | Hiện có | Còn thiếu (phiên bản dự kiến) |
|---|---|---|
| Duyệt thư mục | Tab, breadcrumb, đọc nền, danh sách ảo hóa, sắp xếp tự nhiên, tự làm mới ✅ | Chia đôi cửa sổ ✅ v0.4, nhóm theo loại / ngày ✅ v0.5, xem Cột / Gallery v0.6 |
| Hiển thị | Chi tiết, Biểu tượng + thumbnail, Liquid Glass, màu nhấn ✅ | Mật độ hàng ✅ v0.3, theme tuỳ biến ✅ v0.7 |
| Thao tác tệp | Sao chép / di chuyển / xóa nền, Undo/Redo, zip ✅ | Đổi tên hàng loạt ✅ v0.3, tar.gz ✅ so sánh / đồng bộ thư mục ✅ v0.6, 7z v0.7 |
| Tìm kiếm | Lọc tức thì, tìm đệ quy ✅ | Chỉ mục NTFS ✅ (v0.16, chưa theo dõi USN) v0.6; lọc loại / cỡ / ngày ✅, tìm theo nội dung ✅, lưu tìm kiếm ✅ (v0.5) |
| Điều hướng nhanh | Ghim, OneDrive ✅ | Bảng lệnh Ctrl+K ✅ v0.3, Gần đây ✅ v0.3, thẻ màu ✅ v0.6, WSL ✅ v0.4, ổ mạng v0.6 |
| Xem trước | Thumbnail ✅ | Khung xem trước ✅ v0.3 (ảnh, văn bản, thông tin), PDF / video v0.6 |
| Tích hợp Windows | Menu hệ thống, kéo OLE, icon thật, Acrylic ✅ | Mặc định thay Explorer v1.0, chạy quyền Admin ✅ v0.6, ký số v1.0 |
| Chất lượng | Test lõi ✅ | Test GUI tự động, CI Windows, DPI cao, trợ năng v1.0 |

## Chức năng còn thiếu và cần thiết (rà soát 2026-12-07)

Đối chiếu với Explorer và các trình quản lý tệp chuyên nghiệp (Directory Opus, Total Commander, XYplorer, One Commander, Everything). Tiêu chí "cần thiết": người dùng hằng ngày sẽ vấp ngay nếu thiếu, hoặc liên quan đến an toàn dữ liệu / độ tin cậy. Mức: **P0** = chặn việc thay thế Explorer hằng ngày, **P1** = rất nên có, **P2** = nâng cao.

| Mức | Chức năng còn thiếu | Vì sao cần | Phiên bản |
|---|---|---|---|
| P0 | Cây thư mục trong thanh bên ✅ | Điều hướng cốt lõi của Explorer, nhiều người không dùng được nếu thiếu | v0.18 ✅ |
| P0 | Cửa sổ mới ✅, menu chuột phải trên tab (nhân đôi, chuyển trái / phải, đóng các tab khác) ✅; còn lại: menu "Gửi tới" (cần COM) và kéo thả đổi chỗ tab | Thói quen cơ bản của Explorer / trình duyệt | v0.18 ✅ một phần, phần còn lại v0.19 |
| P0 | ~~Bật / tắt hiện đuôi tệp~~ | Không cần: FastExplorer luôn hiện đầy đủ tên tệp kèm đuôi nên không dính lỗi giả mạo `hoadon.pdf.exe` | bỏ |
| P0 | Nhớ kiểu xem, sắp xếp theo từng thư mục ✅ | Explorer làm vậy | v0.18 ✅ |
| P0 | Sao chép có xác minh (so sánh hash) và tiếp tục khi gặp lỗi từng tệp | Chống hỏng dữ liệu âm thầm khi chép sang USB / ổ mạng | v0.20 |
| P0 | Hỗ trợ đường dẫn dài trên 260 ký tự mọi thao tác (tiền tố `\\?\`) | Tránh lỗi khó hiểu với cây thư mục sâu | v0.20 |
| P0 | Nhật ký lỗi ra tệp + nút "Sao chép thông tin lỗi" ✅ | Gỡ lỗi bằng dữ liệu thật từ Windows thay vì ảnh chụp | v0.18 ✅ |
| P0 | Trình cài đặt có chữ ký số + tự cập nhật | Không có thì SmartScreen cảnh báo và người dùng không nhận bản vá bảo mật | v1.0 (cần chứng chỉ) |
| P0 | Kiểm thử trên Windows thật + CI chạy test trên Windows | Phần lớn mã Windows mới chỉ type-check | v1.0 |
| P1 | Tạo / kiểm tra checksum (SHA-256, MD5, BLAKE3), thẻ Hash trong Thuộc tính | Xác minh tải về, chống tệp bị sửa | v0.19 ✅ (trừ BLAKE3, thẻ Hash) |
| P1 | Tìm tệp trùng lặp (kích thước, hash một phần, hash đầy đủ) | Dọn ổ đĩa, nhu cầu rất phổ biến | v0.19 ✅ |
| P1 | Flat view (mọi tệp trong thư mục con, một danh sách) | Opus, Total Commander, XYplorer đều có; trả lời "tệp này nằm đâu" | v0.19 ✅ |
| P1 | Duyệt file nén như thư mục (đọc, kéo ra) | Không phải giải nén cả kho để lấy một tệp | v0.19 |
| P1 | Sửa thuộc tính (chỉ đọc, ẩn) và xem quyền trong Thuộc tính | Explorer có; thiếu là phải quay lại Explorer | v0.20 |
| P1 | Hàng đợi thao tác tệp (chạy lần lượt, tạm dừng) | Nhiều thao tác lớn chạy song song làm chậm đĩa | v0.20 |
| P1 | Chỉ mục NTFS tự cập nhật qua USN journal + lưu cache ra đĩa | Hiện là ảnh chụp, mở lại app phải lập lại, cần quyền Quản trị | v0.21 |
| P1 | Xem nhanh bằng Space (Quick Look) | Duyệt ảnh / tài liệu nhanh, Finder và One Commander có | v0.21 |
| P1 | Tìm trong file nén | Total Commander có | v0.21 |
| P1 | Ánh xạ / ngắt ổ mạng, SFTP, FTP, WebDAV | Công việc với NAS và máy chủ | v0.22: ánh xạ ổ SMB / WebDAV ✅; SFTP, FTP chưa |
| P2 | Đổi tên hàng loạt bằng regex và trường động (ngày, EXIF) | Nhu cầu nâng cao | v0.23 |
| P2 | Quy tắc tô màu theo điều kiện, màu theo tuổi tệp | XYplorer, One Commander | v0.23 |
| P2 | Chế độ portable | Mang theo USB | v0.23 |
| P2 | So sánh nội dung hai tệp (diff), tách / ghép tệp, sửa metadata | Chuyên sâu | v0.23 |
| P2 | Plugin (Lua / WASM) và ngôn ngữ script | Mở rộng cộng đồng | sau 1.0 |

### Rà soát 2026-12-08: còn thiếu so với Explorer, Total Commander, Directory Opus, XYplorer, Files, Finder
Chi tiết (bảng so sánh cơ bản và nâng cao) nằm trong tài liệu "FastExplorer: checklist tính năng và lộ trình". Tóm tắt thứ tự làm:

| Mức | Chức năng còn thiếu | Dự kiến |
|---|---|---|
| P0 | ~~Nút chuột lùi / tiến~~ ✅ v0.27, ~~tạo symlink / hardlink / junction~~ ✅ v0.27, ~~chọn theo mẫu~~ ✅ v0.27; ~~cột dung lượng thư mục~~ ✅ v0.28; ~~hàng đợi sao chép tạm dừng / tiếp tục, tốc độ, thời gian còn lại~~ ✅ v0.28; còn: giới hạn tốc độ / ưu tiên; ~~tạo lối tắt `.lnk`~~ ✅ v0.29; ~~tạo tệp mới theo mẫu~~ ✅ v0.29; ~~tháo USB an toàn~~ ✅ v0.29 (mở hộp thoại hệ thống); kiểm thử trên Windows thật + CI Windows | v0.27 - v0.29 |
| P1 | ~~Duyệt file nén như thư mục~~ ✅ v0.31 (zip, tar, tar.gz; 7z ✅ v0.37; còn rar); ~~trình xem hex~~ ✅ v0.30; ~~tô màu cú pháp trong Xem nhanh~~ ✅ v0.38 (+ số dòng, tìm ✅ v0.40); ~~đọc EXIF trong khung xem trước~~ ✅ v0.30; ~~ID3 + lọc `camera:` `artist:` `album:`~~ ✅ v0.36 (cột Thông tin ✅ v0.39); chỉ mục NTFS theo dõi USN + cache đĩa; ~~dấu trang có tên + nhóm tab~~ ✅ v0.32; ~~phân tích dung lượng thư mục (treemap)~~ ✅ v0.33; ~~Git (nhánh, trạng thái)~~ ✅ v0.34; xem ACL + gỡ chặn "Unblock" ✅ v0.35 (còn: sửa ACL)| v0.30 - v0.34 |
| P2 | SFTP / FTP / S3 qua lớp nguồn tệp ảo; nhiều hơn hai ngăn, lưu bố cục, thư mục ảo; sửa metadata, đổi tên theo EXIF / ID3; plugin WASM / Lua; phát video / nhạc trong xem trước; trình cài đặt ký số + tự cập nhật (v1.0, cần chứng chỉ); đồng bộ cấu hình / thẻ giữa các máy | v0.35+ |

### Rà soát 2026-12-10: tính năng nhỏ nhưng cần thiết còn thiếu (so với Explorer, Total Commander, Directory Opus, XYplorer, Files, One Commander, Finder)
Đã kiểm tra mã nguồn: các mục dưới đây **chưa có**. Đánh dấu ☐ = chưa làm, ✅ = đã làm.

| Mức | ☐ Chức năng nhỏ | Ai có | Vì sao cần |
|---|---|---|---|
| P0 | ✅ **Kéo chuột vẽ khung để chọn nhiều mục** (rubber-band) ở vùng trống: Ctrl = thêm, Shift = đổi, tự cuộn khi kéo ra mép; dùng được ở danh sách, lưới, ảnh nhỏ | Explorer, TC, Opus, Finder, Files | Cách chọn nhiều mục quen thuộc nhất; hiện chỉ chọn bằng Ctrl/Shift + bấm |
| P0 | ✅ Đảo vùng chọn (Ctrl+Shift+I) (v0.43); ✅ chọn cùng loại (v0.44) | Explorer, TC, Opus | Thao tác chọn hàng ngày |
| P0 | ✅ Mở lại tab vừa đóng (Ctrl+Shift+T) (v0.43) | Trình duyệt, Files, One Commander | Lỡ tay đóng tab là mất vị trí |
| P0 | ✅ "Sao chép tới… / Di chuyển tới…" (v0.44) (chọn thư mục đích bằng hộp thoại) | Explorer (tab Home), TC (F5 / F6) | Không cần kéo thả giữa hai cửa sổ |
| P0 | ✅ Tự hoàn thành đường dẫn khi gõ trong thanh địa chỉ (v0.45; ☐ gợi ý theo lịch sử) | Explorer, Opus | Gõ nhanh, tránh sai |
| P0 | ✅ Mũi tên cạnh từng đoạn đường dẫn (v0.45): chọn thư mục anh em / con | Explorer, Files | Nhảy sang thư mục bên cạnh không cần lên rồi vào |
| P0 | ✅ Tổng dung lượng các mục đã chọn trên thanh trạng thái (đã có từ v0.28) | Explorer, TC | Biết nhanh sẽ chép bao nhiêu |
| P1 | ☐ Nhân đôi tệp / thư mục tại chỗ ("bản sao (2)") | Finder, Files | Sao lưu trước khi sửa |
| P1 | ☐ "Thư mục mới từ mục đã chọn" (gom vào thư mục mới) | Finder, Opus | Dọn dẹp nhanh |
| P1 | ☐ Sao chép chỉ tên tệp / tên không đuôi / đường dẫn dạng `/`, UNC, `file:///` | Opus, XYplorer | Dán vào tài liệu, mã nguồn, trò chuyện |
| P1 | ☐ Bỏ dấu tiếng Việt và ký tự cấm trong tên (đổi tên hàng loạt, một nút) | (đặc thù Việt Nam; Opus có "sạch tên") | Nhạc, tài liệu tải về hay lỗi dấu |
| P1 | ☐ Xóa thư mục rỗng (quét cây thư mục), "làm phẳng" thư mục (kéo hết tệp con lên) | Opus, XYplorer | Dọn dẹp sau giải nén |
| P1 | ✅ Ctrl + lăn chuột đổi cỡ biểu tượng (v0.45, kiểu lưới; ☐ kiểu danh sách) | Explorer, Files | Quen tay; hiện chỉ có thanh trượt trong menu |
| P1 | ☐ Quét virus một nút cho cả thư mục đang xem (Defender, hoặc phần mềm đã cài) | Explorer + AV | Hiện chỉ quét mục đã chọn (v0.42) |
| P1 | ☐ Mở bằng chương trình khác: nhớ lựa chọn, danh sách "Mở bằng" tự gợi ý theo đuôi, thêm chương trình tự chọn vào menu (cấu hình trong `user.json`) | Explorer, Opus | v0.42 chỉ dò sẵn 7-Zip, Mp3tag, Notepad++, VS Code, Defender |
| P1 | ☐ Sửa quyền ACL (thêm / bớt người dùng, đổi chủ sở hữu) và áp dụng thuộc tính cho thư mục con | Explorer | Hiện chỉ xem ACL và mở hộp thoại Windows |
| P1 | ☐ Xem luồng dữ liệu thay thế (ADS), xóa từng luồng | Opus, Process Explorer | Phát hiện dữ liệu ẩn; liên quan Mark of the Web |
| P1 | ☐ Kích thước trên đĩa (kể cả nén NTFS, tệp thưa) và dung lượng ổ đĩa trong Thuộc tính | Explorer | Hiểu vì sao ổ đầy |
| P1 | ☐ Thuộc tính nhiều mục: gộp thuộc tính chung, đổi ngày tạo / sửa / truy cập hàng loạt ("touch") | Opus, TC, Attribute Changer | Chỉnh ngày cho ảnh / nhạc |
| P1 | ☐ Thùng rác dạng thư mục ảo (xem, khôi phục từng mục, dọn) | Explorer | Hiện chỉ hoàn tác ngay sau khi xóa |
| P1 | ☐ Xóa an toàn (ghi đè rồi xóa) | Opus, Eraser | Dữ liệu nhạy cảm |
| P1 | ☐ Ngăn thứ hai: đồng bộ cuộn, "cùng thư mục", hoán đổi hai ngăn, mở thư mục ngăn kia | TC, Opus, XYplorer | Làm việc hai ngăn trơn tru hơn |
| P1 | ☐ Menu "Mới" mở rộng: tệp văn bản / sổ tính từ mẫu trong `ShellNew` của Windows, thư mục theo ngày | Explorer | Mẫu Office của người dùng |
| P2 | ☐ Cột tùy chọn: Ngày tạo, Ngày truy cập, Thuộc tính, Đường dẫn, Kích thước trên đĩa; chuột phải tiêu đề để bật / tắt | Explorer, TC | Xem đủ thông tin |
| P2 | ☐ Định dạng ngày, đơn vị KB / KiB, ngôn ngữ số tùy chỉnh | Opus, XYplorer | Quen mắt |
| P2 | ☐ Mở thư mục khi rê tệp lên (spring-loaded) và kéo thả vào thẻ tab | Finder, Files | Kéo thả giữa nhiều thư mục sâu |
| P2 | ☐ Biểu tượng / màu thư mục tùy chỉnh | XYplorer, Folder Marker | Nhận diện nhanh |
| P2 | ☐ Xem trước tài liệu Office / PDF (chữ), xem trước trong Xem nhanh | Quick Look, Seer | Đọc nhanh không mở ứng dụng |
| P2 | ☐ In, gửi email, chia sẻ (Share) từ menu | Explorer | Thao tác hàng ngày |
| P2 | ☐ Mở bằng dòng lệnh: `fastexplorer.exe --select tệp`, `--new-tab`, `--search "…"` | Opus, XYplorer | Tích hợp với phần mềm khác |
| P2 | ☐ Cài đặt gom một cửa sổ (giao diện, phím tắt, chương trình ngoài, kiểu xem) thay vì rải ở menu ☰ | Mọi trình duyệt tệp | Dễ tìm; hiện cấu hình bằng `user.json` khó với người dùng thường |

Bản v0.42 đã làm: menu chuột phải có hiệu ứng rê chuột; **Phần mềm khác** (7-Zip, Mp3tag, Notepad++, VS Code, Microsoft Defender dò sẵn; Bitdefender, Malwarebytes, WinRAR… lấy từ menu Windows) ✅; **Dòng lệnh** (Windows Terminal / PowerShell / CMD, kèm Admin) ✅; Thuộc tính 3 thẻ (Chung, Chi tiết, Bảo mật) + nút mở thuộc tính Windows ✅.

### v0.18 - Điều hướng chuẩn Explorer ✅
- ✅ Cây thư mục trong thanh bên (mở rộng theo yêu cầu, tự mở theo đường dẫn hiện tại)
- ✅ Cửa sổ mới, menu chuột phải trên tab (nhân đôi, chuyển trái / phải, đóng các tab khác)
- ✅ Nhớ kiểu xem và sắp xếp theo từng thư mục
- ✅ Nhật ký lỗi ra tệp, nút sao chép thông tin lỗi
- 🗓 Dời sang v0.19: "Gửi tới" (đọc `shell:sendto`, cần COM) và kéo thả đổi chỗ tab

### v0.19 - Công cụ tệp ✅ một phần
- ✅ Checksum MD5 / SHA-1 / SHA-256 với đối chiếu bằng cách dán; tìm tệp trùng lặp; Flat view
- 🗓 Dời sang v0.19.x / v0.20: duyệt zip / 7z / tar.gz như thư mục (chỉ đọc), "Gửi tới", kéo thả đổi chỗ tab, BLAKE3, xác minh từ tệp `.sha256`

### v0.20 - An toàn dữ liệu ✅ một phần (xác minh chép, đường dẫn dài ở thao tác tệp, sửa thuộc tính; còn hàng đợi, xem quyền)
- 🗓 Sao chép có xác minh, tiếp tục khi lỗi từng tệp, hàng đợi thao tác
- 🗓 Đường dẫn dài trên 260 ký tự cho mọi thao tác
- 🗓 Sửa thuộc tính chỉ đọc / ẩn, xem quyền

### v0.21 - Tìm kiếm sống ✅ một phần (Quick Look, tìm trong file nén; còn USN journal + cache chỉ mục)
- 🗓 USN journal cập nhật chỉ mục NTFS theo thời gian thực, lưu cache ra đĩa
- 🗓 Quick Look bằng Space, tìm trong file nén

### v0.22 - Mạng ✅ một phần (ánh xạ / ngắt ổ đĩa; SFTP, FTP dời sau)
- 🗓 Ánh xạ / ngắt ổ mạng, SFTP, FTP / FTPS, WebDAV

### v0.23 - Nâng cao ✅ một phần (regex đổi tên, portable, tô màu quy tắc, Gửi tới, kéo tab; diff hai tệp, tách / ghép; còn sửa metadata)
- 🗓 Regex trong đổi tên hàng loạt, quy tắc tô màu, màu theo tuổi tệp, chế độ portable, diff / tách / ghép tệp, sửa metadata

## v0.1 - Nền tảng ✅
Tab, breadcrumb, danh sách ảo hóa, đọc nền, lọc / tìm đệ quy, tự làm mới, sao chép / di chuyển / xóa nền, clipboard, kéo thả, đổi tên, thuộc tính, ghim, đa ngôn ngữ.

## v0.2 - Giao diện macOS + tích hợp Windows ✅
Liquid Glass, thanh tiêu đề macOS, màu nhấn, phông Inter, chế độ lưới + thumbnail, icon thật, menu chuột phải Windows, kéo ra ngoài, Undo / Redo, nén / giải nén zip, OneDrive.

## v0.3 - Làm việc nhanh hơn ✅
- ✅ Bảng lệnh (Ctrl+K): gõ để chạy lệnh hoặc nhảy tới thư mục đã ghim / gần đây / ổ đĩa
- ✅ Đổi tên hàng loạt (tìm / thay, tiền tố, hậu tố, đánh số, chữ hoa / thường) có xem trước kết quả và Undo
- ✅ Danh sách "Gần đây" trong sidebar
- ✅ Khung xem trước bên phải (ảnh, văn bản, thông tin tệp / thư mục), bật bằng nút trên thanh công cụ hoặc Ctrl+P
- ✅ Mật độ hàng (gọn / thường / rộng) và dòng sọc (zebra)

## v0.4 - Bố cục và mạng ✅
- ✅ Chia đôi cửa sổ (Ctrl+\), Tab đổi ngăn, F5 / F6 sao chép / di chuyển sang ngăn kia, kéo thả giữa hai ngăn
- ✅ Cột tự ẩn (Loại, rồi Ngày sửa) khi ngăn hẹp để tên không bị cắt
- ✅ Mục WSL trong sidebar (dò ở luồng nền, không làm chậm khởi động)
- ✅ Biểu tượng đám mây cho tệp OneDrive chỉ có trên mạng (chưa tải về máy)
- ✅ Thanh dung lượng ổ đĩa, chuyển đỏ khi đầy trên 90%
- 🗓 Chuyển sang v0.5: nhóm theo loại / ngày / kích thước; trạng thái đồng bộ OneDrive chi tiết ✅ (v0.13) (đang đồng bộ, luôn giữ trên máy); ổ mạng ánh xạ có nhãn riêng

## v0.5 - Tìm kiếm mạnh ✅
- ✅ Ngôn ngữ truy vấn: `kind:` `ext:` `size:` `date:` `content:` kết hợp với từ khóa tên; nhiều từ = tất cả phải khớp
- ✅ Menu bộ lọc cạnh ô tìm kiếm (chọn loại / kích thước / ngày bằng chuột)
- ✅ Tìm theo nội dung tệp văn bản (đệ quy, bỏ qua tệp nhị phân và tệp trên 8 MB)
- ✅ Lưu tìm kiếm (sidebar "Tìm kiếm đã lưu", bảng lệnh)
- ✅ Nhóm theo loại / ngày sửa / kích thước (chế độ Chi tiết)
- 🗓 Chuyển sang v0.6: chỉ mục tìm kiếm tức thì cho cả ổ (NTFS USN/MFT, cần quyền Admin), trạng thái đồng bộ OneDrive chi tiết ✅ (v0.13), ổ mạng có nhãn riêng, nhóm trong chế độ Biểu tượng

## v0.6 - Chuyên sâu ✅
- ✅ Nén / giải nén tar.gz
- ✅ So sánh thư mục + đồng bộ hai chiều (chia đôi cửa sổ)
- ✅ Thẻ màu (7 màu, lọc `tag:`)
- ✅ Chạy với quyền Admin, Terminal Admin
- 🗓 Chuyển sang v0.7: chỉ mục NTFS USN / MFT, OneDrive chi tiết ✅ (v0.13), nhãn ổ mạng, 7z, xem trước PDF / video, chế độ Cột (Miller) và Gallery, ghi chú cho tệp

## v0.12 - Tích hợp Windows ✅
- ✅ Thêm menu "Mở bằng FastExplorer", đặt làm trình mở thư mục mặc định, gỡ tích hợp (HKCU)
- 🗓 Còn lại trước v1.0: trình cài đặt có ký số + tự cập nhật, xem trước video, chỉ mục NTFS, OneDrive chi tiết ✅ (v0.13), kiểm thử trợ năng với trình đọc màn hình

## v0.11 - Trợ năng & PDF ✅
- ✅ Xem trước PDF (trang đầu), tỉ lệ giao diện, tương phản cao
- 🗓 Còn lại trước v1.0: ứng dụng mặc định cho thư mục, trình cài đặt có ký số + tự cập nhật, xem trước video, chỉ mục NTFS, OneDrive chi tiết ✅ (v0.13), kiểm thử trợ năng với trình đọc màn hình

## v0.10 - Hoàn thiện ✅
- ✅ Zip mật khẩu (AES-256), nhãn ổ mạng, kiểm tra cập nhật (mở trang Releases)
- 🗓 Còn lại trước v1.0: ứng dụng mặc định cho thư mục, trình cài đặt có ký số + tự cập nhật, DPI / trợ năng, xem trước PDF / video, chỉ mục NTFS, OneDrive chi tiết ✅ (v0.13)

## v0.9 - Lưu trữ ✅
- ✅ Nén 7z (có mật khẩu AES-256), giải nén 7z có mật khẩu
- 🗓 Chuyển sang sau: mật khẩu cho zip, xem trước PDF / video

## v0.8 - Góc nhìn mới ✅
- ✅ Chế độ xem Gallery, chế độ xem Cột (Miller)
- ✅ Giải nén 7z
- 🗓 Chuyển sang sau: nén 7z, mật khẩu 7z / zip, xem trước PDF / video

## v0.7 - Tuỳ biến ✅
- ✅ `user.json`: màu nhấn tuỳ chỉnh, độ đậm thẻ kính
- ✅ Phím tắt tuỳ chỉnh
- ✅ Lệnh ngoài (script) trong bảng lệnh và menu chuột phải
- 🗓 Chuyển sang sau: plugin Lua / WASM, ảnh nền tuỳ chỉnh, giao diện cài đặt đồ hoạ cho `user.json`

## v1.0 - Ổn định 🗓
- Đặt làm trình mở thư mục mặc định ngay trong app
- Trình cài đặt `.exe` ký số, tự cập nhật
- Màn hình DPI cao nhiều màn hình, trợ năng (screen reader)
- Bộ kiểm thử tự động trên Windows trong CI

## Ý tưởng 💡
- Đồng bộ cấu hình qua tài khoản
- Chia sẻ nhanh qua mạng LAN
- Giao diện cho màn hình cảm ứng

Đóng góp ý kiến: mở Issue theo mẫu "Đề xuất tính năng".
