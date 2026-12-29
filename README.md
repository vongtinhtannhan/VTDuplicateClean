# VT Duplicate Clean

**VT Duplicate Clean** là ứng dụng desktop viết bằng Rust, giúp tìm, xem lại và xử lý tệp trùng lặp. Ứng dụng hỗ trợ so sánh tệp thông thường, ảnh, âm thanh, video; nhiều tiêu chí lọc; công cụ chọn bản cần giữ; và các thao tác dọn dẹp có bước xác nhận.

Phiên bản mã nguồn hiện tại: **1.5.1**.

## Tính năng

### Bốn chế độ quét

| Chế độ | Cách so sánh |
| --- | --- |
| **Thông thường** | Tìm tệp cùng nội dung bằng so sánh từng byte hoặc mã băm MD5, SHA-1, SHA-256, SHA-384, SHA-512, Blake2b-256/512, xxHash và CRC32. Có thể tìm nội dung tương tự theo ngưỡng phần trăm hoặc bỏ qua nội dung để so theo thuộc tính. |
| **Hình ảnh** | So độ tương đồng hình ảnh; hỗ trợ mức khớp từ chính xác đến lỏng, ngưỡng tùy chỉnh, ảnh xoay/lật, kích thước, tỉ lệ khung hình, màu sắc và thời điểm chụp EXIF. |
| **Âm thanh** | Tìm dữ liệu giống hệt hoặc so theo thời lượng cùng thẻ Title, Artist và Album. Có thể đặt cách khớp thẻ. |
| **Video** | Tìm dữ liệu giống hệt hoặc so theo thời lượng và thẻ tiêu đề. |

### Tiêu chí và bộ lọc

- So tên tệp, phần mở rộng, tên gần giống và hậu tố bản sao như `- Copy`.
- Lọc theo kích thước, ngày tạo/ngày sửa, ổ đĩa, tên thư mục và độ sâu thư mục.
- Đặt mẫu bao gồm hoặc loại trừ bằng ký tự đại diện, ví dụ `*.jpg;*.png`.
- Lọc tệp rỗng, khoảng kích thước/ngày, kích thước ảnh và tệp có nhiều hard link.
- Chọn bỏ qua các kết quả nằm trong cùng thư mục hoặc phân biệt chữ hoa/chữ thường.

### Chọn nơi quét và quản lý kết quả

- Thêm nhiều thư mục hoặc ổ đĩa; bật/tắt quét thư mục con, bao gồm/loại trừ cây thư mục và bỏ qua thư mục hệ thống hoặc thư mục ẩn.
- Đánh dấu thư mục **Bảo vệ** để Trợ lý chọn và các thao tác dọn dẹp bỏ qua tệp trong đó.
- Dùng thư mục **Gốc (Master)** để giữ bản thuộc vị trí ưu tiên; chọn phạm vi tìm trùng bên trong hoặc bên ngoài từng vị trí.
- Theo dõi tiến độ quét theo từng giai đoạn; tạm dừng, tiếp tục hoặc hủy.
- Xem tệp trùng, tệp còn lại và nhóm thư mục trùng; chuyển giữa dạng bảng và ảnh thu nhỏ, lọc theo đường dẫn/trạng thái/loại tệp và mở tệp để kiểm tra.
- Dùng **Trợ lý chọn** để đánh dấu theo nhóm, thư mục, thứ tự ưu tiên, mẫu văn bản hoặc biểu thức chính quy. Có thể hoàn tác và đảo trạng thái đánh dấu.

### Xử lý và bảo vệ dữ liệu

Với các tệp đã đánh dấu, ứng dụng có thể:

- Xóa (mặc định chuyển vào Thùng rác; có tùy chọn xóa vĩnh viễn), di chuyển, sao chép hoặc đổi tên.
- Tạo lối tắt Windows, symbolic link hoặc hard link.
- Xuất danh sách tệp trùng, tệp còn lại hoặc mục đã đánh dấu ra CSV; tạo tệp lệnh `.bat`.

Ứng dụng cảnh báo nếu toàn bộ tệp trong một nhóm bị đánh dấu và kiểm tra trạng thái tệp trước khi xử lý. Khi sao chép, bản đích được xác minh bằng SHA-256. Khi di chuyển giữa các ổ, nguồn chỉ bị xóa sau khi sao chép và xác minh thành công; di chuyển cùng ổ dùng đổi tên trực tiếp sau khi kiểm tra trạng thái tệp. Tệp trong vị trí được bảo vệ hoặc thư mục ảo không bị xử lý như tệp cục bộ.

### Công cụ, cấu hình và giao diện

- **Công cụ mã băm:** tính mã băm cho tệp và nhận diện mã trùng.
- **Thư mục rỗng:** tìm, chọn và xóa các thư mục rỗng.
- **Ổ đĩa:** xem dung lượng và trạng thái ổ đĩa.
- **Đổi tên hàng loạt:** tìm và thay (kể cả biểu thức chính quy), tiền tố/hậu tố, đổi hoa thường, bỏ dấu tiếng Việt, đánh số; xem trước, không ghi đè tệp đã có và hoàn tác được lần đổi gần nhất.
- **Liệt kê thư mục ra TXT:** dạng cây, chỉ tên, đường dẫn tương đối hoặc đầy đủ; sao chép hoặc lưu tệp.
- **Phân tích dung lượng:** xem thư mục con theo dung lượng, 200 tệp lớn nhất, thống kê theo loại; đưa vào Thùng rác (chỉ trên ổ cứng trong máy) và xuất báo cáo TXT.
- **Dọn rác Windows:** quét và dọn bộ nhớ đệm, tệp tạm của Windows, trình duyệt, ứng dụng AI và phần mềm phổ biến theo ba mức, luôn hỏi trước khi xoá.
- Các công cụ có lối tắt ngay ở thanh bên.
- Có các mẫu quét nhanh; lưu/nạp cấu hình quét và tùy chọn lưu kèm kết quả. Có thể nhập danh sách kết quả từ CSV.
- Tạo **thư mục ảo** làm chỉ mục ngoại tuyến cho thiết bị lưu trữ rời; các mục ảo chỉ dùng để đối chiếu, không thể xóa trực tiếp.
- Giao diện hỗ trợ tiếng Việt và English, các giao diện Cosmic Dark, Aurora Light và Classic, cùng tùy chỉnh thu phóng và giảm chuyển động.
- Bảy hiệu ứng nền khi quét, chọn trong **Cài đặt → Giao diện**: Radar HUD, Cầu hạt, Siêu tân tinh, Ma trận, Synthwave hoàng hôn, Mạng nơ-ron và Tối giản.

## Quy trình sử dụng nhanh

1. Chọn chế độ và tiêu chí ở **Tiêu chí quét**.
2. Thêm vị trí cần quét ở **Vị trí quét**; đặt thư mục bảo vệ hoặc gốc nếu cần.
3. Bắt đầu quét, theo dõi tiến độ và tạm dừng/tiếp tục khi cần.
4. Xem nhóm kết quả, kiểm tra nội dung và đánh dấu những bản cần xử lý.
5. Mở **Xử lý tệp**, chọn thao tác rồi xem lại xác nhận trước khi thực hiện.

> Hãy kiểm tra kỹ các mục đã đánh dấu trước khi xóa. Nên giữ chế độ chuyển vào Thùng rác khi dọn dữ liệu quan trọng và sao lưu dữ liệu định kỳ.

## Phím tắt trong danh sách kết quả

| Phím | Tác dụng |
| --- | --- |
| `Space` | Đánh dấu/bỏ đánh dấu các dòng đang chọn |
| `Ctrl + A` | Chọn tất cả dòng đang hiển thị |
| `Ctrl + F` / `F3` | Mở tìm kiếm / tìm kết quả tiếp theo |
| `Ctrl + Click` / `Shift + Click` | Chọn nhiều dòng hoặc một dải dòng |
| `Delete` | Xóa trực tiếp các dòng đang chọn khi bật tùy chọn tương ứng trong Cài đặt |
| Nhấp đúp | Mở tệp bằng ứng dụng mặc định |

## Cài đặt và dữ liệu ứng dụng

Trên Windows, cấu hình, hồ sơ quét, kết quả gần nhất, bộ nhớ đệm mã băm, nhật ký và dữ liệu thư mục ảo được lưu trong `%APPDATA%\VTDuplicateClean`. Có thể mở thư mục dữ liệu này từ trang **Cài đặt** trong ứng dụng.

Hướng dẫn sử dụng chi tiết nằm tại [`docs/huong-dan.html`](docs/huong-dan.html) và cũng được mở từ trang chủ ứng dụng.

## Chạy và đóng gói từ mã nguồn

Cần cài Rust toolchain. Tại thư mục gốc dự án:

```powershell
cargo run --release
```

Để chỉ tạo chương trình thực thi:

```powershell
cargo build --release
```

Trên Windows, sau khi build, có thể dùng Inno Setup để biên dịch [`installer/vt_duplicate_clean.iss`](installer/vt_duplicate_clean.iss) thành bộ cài. Script lấy chương trình từ `target/release/vt_duplicate_clean.exe` và ghi bộ cài vào thư mục `dist/`.

Bản portable (không cần cài đặt) được đóng gói bằng [`installer/build_portable.ps1`](installer/build_portable.ps1). Khi có tệp `portable.txt` cạnh chương trình, cấu hình được lưu trong thư mục `data` ngay đó thay vì `%APPDATA%`.

## Công nghệ

- Rust 2021
- `egui` / `eframe` cho giao diện desktop
- `image` và `kamadak-exif` cho xử lý thông tin ảnh
- `lofty` cho metadata âm thanh
- Các thư viện mã băm và `trash` cho các thao tác tệp
