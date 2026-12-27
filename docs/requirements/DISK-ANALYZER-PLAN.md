# Đề xuất nâng cấp Aryber Cleaner trên Overview

Ghi nhận ngày 27/12/2026. Đây là kế hoạch cho bản tiếp theo. Giữ chung một luồng quét Mac và dọn project trong Cleaner.

## Dung lượng ổ đĩa và khả năng dọn

- Hiển thị bản đồ dung lượng theo ổ và thư mục, có thể mở xuống cấp file và sắp xếp theo dung lượng, ngày sửa hoặc loại dữ liệu. Tổng hợp cả file dưới ngưỡng tìm file lớn.
- Tách các số đã dùng, còn trống, dung lượng đã phân loại, dung lượng đang chọn và ước tính có thể thu hồi. Cho biết phần chưa phân loại, thư mục thiếu quyền và sai số do APFS. Dùng GB thập phân nhất quán với macOS.
- Quét ổ khởi động mặc định. Cho phép chọn thêm ổ ngoài. Không cộng lặp ổ mô phỏng, mount lồng nhau, thư mục cha/con, hard link hoặc dữ liệu dùng chung. Với hard link, chỉ tính khả năng thu hồi khi đã chọn hết các liên kết và giải thích khi chưa thể ước tính.
- Đọc lại dung lượng khi mở Overview, khi quét xong, khi ứng dụng được kích hoạt lại và sau khi dọn. Phân biệt chuyển vào Trash với dung lượng thực đã được giải phóng.
- Nếu cần quyền bổ sung, giải thích một lần ở cấp ứng dụng, cho phép tiếp tục quét phần đọc được và xem danh sách bị bỏ qua.

## Nhóm kết quả và hành động

| Nhóm | Hành vi mong muốn |
| --- | --- |
| Developer Tools | Tách DerivedData, archive, dữ liệu thiết bị, runtime Simulator, SDK/NDK Android và Docker. Hiển thị phiên bản, hướng người dùng sang trình quản lý gốc khi gỡ thành phần. |
| Application Cache | Tách cache theo ứng dụng và loại dữ liệu. Ưu tiên công cụ dọn của ứng dụng cho CapCut, Telegram và trình duyệt. |
| In Use | Hiển thị tên ứng dụng, PID và đường dẫn liên quan, kể cả file bên trong thư mục. Kiểm tra lại ngay trước khi dọn. Bỏ qua mục vừa bận và tổng hợp một lần. |
| Review Required | Giữ mặc định bỏ chọn với media cá nhân, dự án, dữ liệu chưa đồng bộ, bản lưu và dữ liệu chưa xác định được quan hệ phụ thuộc. |
| Protected / Inaccessible | Ghi rõ lý do, không coi dung lượng chưa đo được là 0 hoặc có thể thu hồi. |

## Trường hợp CapCut cần kiểm thử

- Tách bản dựng, media, staging, bản sao metadata, thùng rác nội bộ và cache. Nhóm các phiên bản theo tên để xem xét. Không kết luận bản cũ có thể bỏ chỉ từ tên hoặc nội dung một số file trùng nhau.
- Phân biệt file đang mở với file dự án có thể cần khi mở lại. Kiểm tra tham chiếu trong thông tin dự án đọc được. Nếu thiếu quyền, không đọc được định dạng, hoặc chưa kiểm chứng khả năng tái tạo, giữ trạng thái cần xem lại.
- Bảo vệ media được tham chiếu cả khi nằm trong Cache. Không tự chọn thư mục cha có chứa mục được bảo vệ. Tách video SmartCrop để người dùng xem trước, ưu tiên dọn từ CapCut.
- Kiểm thử bằng dữ liệu giả có hai bản dựng dùng file trùng nội dung, một file ngoài thư mục dự án, một cache có tham chiếu, một dự án không đọc được và một file được mở sau khi quét. Thao tác chọn toàn bộ không được làm mất các file cần bảo vệ.

## Đã triển khai riêng cho CapCut

Từ Overview, chọn **CapCut** để đọc thư viện cục bộ tại `~/Movies/CapCut/User Data`. Luồng quét thông thường bỏ qua thư mục này. Thư viện đã đổi vị trí và dữ liệu chỉ có trên cloud chưa được hỗ trợ.

- **Projects** nhóm hậu tố `-rN` theo số. **Select older** giữ số cao nhất và bỏ qua bản có dấu hiệu rủi ro. Hãy kiểm tra lại bản cuối cùng muốn giữ. **Compare media** so sánh nội dung file cùng kích thước bằng SHA-256 trong các thư mục `media` của nhóm. Dung lượng trùng có thể chưa thu hồi được.
- **SmartCrop** cho xem trước MOV/MP4 qua Quick Look. **Caches & staging** chỉ hiển thị thông tin. Với file thiếu, liên kết ngoài hoặc tiến trình đang dùng, mở chi tiết trên từng dòng. Một số định dạng dự án và hiệu ứng không thể phân tích hết.
- Sau khi thoát CapCut, chọn **Rescan**. Dùng **Back up** để chép toàn bộ thư mục bản dựng hoặc video đã chọn. Xem danh sách và bật tùy chọn sao chép media bên ngoài nếu cần. File trên cloud có thể phải tải về. Chọn đích độc lập, tốt nhất trên ổ khác.
- Bản sao đã đối chiếu nội dung nằm trong `draft`, `render` và `sources`. Xem `restore.json` để đối chiếu đường dẫn gốc. Thư mục có hậu tố `incomplete` là bản chép dở. Bản sao file không bảo đảm có thể dựng lại mọi hiệu ứng. Hãy thử phục hồi trên bản sao độc lập và kiểm tra timeline, âm thanh và xuất thử.
- **Review** hiển thị mọi mục đã chọn, kể cả mục nằm ngoài bộ lọc. Aryber kiểm tra lại bản dựng, tham chiếu đã biết và file đang mở trước khi chuyển vào Trash. Aryber không sửa danh mục nội bộ của CapCut. CapCut có thể vẫn hiện bản dựng đã di chuyển. Giữ Trash cho đến khi kiểm tra xong.
