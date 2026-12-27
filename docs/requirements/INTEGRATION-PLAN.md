# Kế hoạch tích hợp Aryber

**Ngày khảo sát 26/12/2026 · Trạng thái đề xuất · Phạm vi ứng dụng desktop macOS**

Mục tiêu là chọn đúng vùng cần dọn, rút ngắn thời gian chờ khi nạp file, giữ cấu hình màn hình qua lần khóa máy và cho phép điều chỉnh quạt theo một chỉ số do người dùng chọn. Giữ nguyên CLI `scripts/cleanup.sh` trong đợt này.

Xem thêm [đề xuất nâng cấp phân tích dung lượng và Cleaner trên Overview](DISK-ANALYZER-PLAN.md), gồm các trường hợp cần bảo vệ dữ liệu dự án CapCut.

## Thứ tự triển khai

| Đợt | Công việc | Điều kiện hoàn tất |
| --- | --- | --- |
| 0 | Đo tốc độ hiện tại, ghi lại chuỗi sự kiện khóa máy, khảo sát cảm biến ở chế độ chỉ đọc | Có số liệu đối chiếu, nhật ký sự kiện và bảng khả năng của máy thử |
| 1 | Chọn và xóa nhiều pattern, chuyển đọc metadata sang tác vụ nền | Xóa toàn bộ tag bằng một thao tác, giao diện vẫn phản hồi khi nạp nhiều file |
| 2 | Chọn phạm vi thư mục, bảo vệ thao tác xóa, trả dần kết quả và dung lượng | Mọi mục bị loại đều được bảo vệ, kể cả khi thư mục cha khớp pattern |
| 3 | Tách logic DisplayOff, tích hợp vào Aryber và kiểm tra trên màn hình thật | Giữ lựa chọn sau mở khóa, khôi phục màn hình máy khi mất màn hình ngoài |
| 4 | Bảng cảm biến và biểu đồ xem trước tốc độ quạt | Ba loại đầu vào hoạt động với dữ liệu mô phỏng và hiển thị đúng khả năng thực tế |
| 5 | Điều khiển quạt thật trên từng mẫu máy đã kiểm chứng | Đạt các thử nghiệm trả quyền cho macOS, xác thực helper và xử lý lỗi ở mục 2 |

Đợt 3 có thể bắt đầu sau đợt 0. Đợt 4 chỉ cần kết quả khảo sát cảm biến. Phát hành riêng từng phần để việc kiểm thử quạt không làm chậm Cleaner và Inspector.

## 1. DisplayOff giữ cài đặt khi khóa và mở khóa máy

**Hiện trạng.** Trong `/Users/phucle/Projects/DisplayOff/main.swift`, `tick()` kiểm tra mỗi giây. Khi danh sách màn hình ngoài đang hoạt động trống, app gọi `restore()` và xóa `isOff` nếu khôi phục thành công. Nếu macOS tự bật lại màn hình tích hợp khi thức dậy mà màn hình ngoài vẫn hiện diện, app cũng chưa đối chiếu lại trạng thái thực. Cần ghi nhận cả hai trường hợp trên máy thật để xác định nguyên nhân.

**Thiết kế.** Tách phần Swift quản lý màn hình khỏi `NSApplicationDelegate`. Aryber gọi phần này qua cầu nối native trên macOS, dùng chung một bộ điều khiển cho trang Display và menu bar. Không chạy hai bản cùng điều khiển màn hình. Giữ nút bật lại khẩn cấp và chế độ thử 15 giây của DisplayOff.

| Sự kiện | Hành vi dự kiến |
| --- | --- |
| Bật “Giữ tắt sau khi mở khóa” | Lưu lựa chọn riêng với trạng thái thực, ID phục hồi và cờ đang thử. Chỉ áp dụng tự động sau khi thử bật lại thành công |
| Khóa máy, màn hình ngủ hoặc đổi phiên | Tạm dừng lệnh tắt. Nếu cần bật lại để bảo đảm có màn hình sử dụng được, vẫn giữ lựa chọn |
| Mở khóa hoặc thức dậy | Chờ phiên người dùng hoạt động và danh sách màn hình ổn định. Xác định lại ID, chỉ tắt nếu màn hình ngoài hợp lệ đang hoạt động và màn hình tích hợp đang bật |
| Rút màn ngoài cuối cùng, kể cả trong lúc khóa | Ưu tiên bật màn hình tích hợp, kiểm tra kết quả và thử lại có giới hạn. Nếu xác nhận đã rút, chờ người dùng bật lại chế độ tắt |
| Người dùng chọn bật lại hoặc khôi phục khẩn cấp | Hủy lệnh chờ, xóa ý định tắt và bật màn hình tích hợp. Sự kiện đến muộn không được tắt lại |
| Thoát, mở lại sau sự cố hoặc API riêng không khả dụng | Ưu tiên phục hồi, báo rõ nếu chưa xác nhận được. Không tự tắt sau lần khởi động mới |

Dùng [thông báo màn hình thức dậy](https://developer.apple.com/documentation/appkit/nsworkspace/screensdidwakenotification) và [callback thay đổi màn hình](https://developer.apple.com/documentation/coregraphics/cgdisplayregisterreconfigurationcallback(_:_:)) để kích hoạt kiểm tra. Kiểm chứng riêng tín hiệu khóa và mở khóa trên macOS mục tiêu vì màn hình thức có thể vẫn ở màn hình đăng nhập. Gộp sự kiện trùng, bỏ tác vụ cũ và giữ kiểm tra dự phòng khi đang tắt. Nếu không xác định được trạng thái phiên hoặc màn ngoài, giữ màn hình tích hợp bật.

**Nghiệm thu.** Thử 10 chu kỳ khóa và mở khóa với màn ngoài cắm liên tục, khóa ngắn không sleep, sleep dài, dock nhận chậm, rút cáp khi khóa, bật lại thủ công trong lúc chờ và thoát trong 15 giây thử. Kiểm tra cả lựa chọn bật lẫn tắt. Không có vòng lặp bật tắt hay tình huống người dùng mất toàn bộ màn hình sau mở khóa.

## 2. Fan Control theo nhiệt độ CPU, GPU hoặc mức dùng CPU

### Kết quả khảo sát

[MacFansControl của beyondthecode-bc](https://github.com/beyondthecode-bc/MacFansControl) công bố ứng dụng mã đóng. Repo chứa bản phát hành, bản dịch và nơi báo lỗi. README mô tả đường cong nhiệt độ theo cảm biến, các cấu hình lưu sẵn, helper XPC và cơ chế phục hồi. Chưa tìm thấy SDK, CLI hay API điều khiển công khai hoặc chế độ lấy % CPU làm đầu vào trong tài liệu đã xem.

Đề xuất xây tính năng tương đương trong Aryber, tách lớp đọc cảm biến và điều khiển quạt để có thể kết nối API chính thức nếu nhà phát triển cung cấp sau này. Không đóng gói lại ứng dụng hoặc gọi helper nội bộ của MacFansControl.

Ứng viên thử nghiệm là gói Swift `Packages/SMCKit` của [AutoFansMac](https://github.com/garyhooi/AutoFansMac) (MIT). Kiểm tra giấy phép, ghi công, phiên bản macOS tối thiểu và mã nguồn trước khi chọn phiên bản cố định. [Bảng tương thích](https://github.com/garyhooi/AutoFansMac/blob/main/Docs/COMPATIBILITY.md) ghi nhận Intel chưa được dự án này thử trực tiếp. Ưu tiên kiểm tra trên máy hiện tại `MacBookPro16,2` dùng Intel trước khi mở rộng sang Apple Silicon.

### Trải nghiệm và quy tắc tính

1. Trang **Fan Control** mặc định ở **System Auto**. Hiển thị RPM thực tế, khoảng phần cứng cho từng quạt, nhiệt độ hiện có và % CPU toàn máy chuẩn hóa về 0–100%.
2. Chọn một quạt hoặc tất cả, sau đó chọn **Focus** là nhiệt độ CPU, nhiệt độ GPU hoặc tải CPU. Với nhiệt độ, cho chọn cảm biến cụ thể đang đọc được. Nếu không có cảm biến GPU, vô hiệu hóa lựa chọn và nêu lý do.
3. Nhập **Input Min / Max** theo °C hoặc % và **Fan Min / Max** theo RPM. Tách ngưỡng theo từng đơn vị khi đổi Focus. Cấu hình nhiều quạt phải hợp lệ cho từng quạt. Hiển thị đường tuyến tính, điểm hiện tại, RPM yêu cầu và RPM đo được.
4. **Preview** tính thử mà không ghi phần cứng. **Apply** chỉ khả dụng khi đạt điều kiện bên dưới. Lưu cấu hình cục bộ theo máy và quạt. Nút **System Auto** luôn dễ truy cập.

```text
t = clamp((value - inputMin) / (inputMax - inputMin), 0, 1)
targetRPM = round(fanMin + t × (fanMax - fanMin))
```

Ví dụ mô phỏng với quạt hỗ trợ dải 2.000–5.000 RPM. Các mốc này chỉ dùng kiểm tra phép tính.

| Focus | Min → Max | Mẫu thấp | Mẫu giữa | Mẫu cao |
| --- | --- | --- | --- | --- |
| Nhiệt độ CPU | 50–80 °C | 45 °C → 2.000 | 65 °C → 3.500 | 85 °C → 5.000 |
| Nhiệt độ GPU | 45–75 °C | 45 °C → 2.000 | 60 °C → 3.500 | 75 °C → 5.000 |
| Tải CPU toàn máy | 20–80% | 10% → 2.000 | 50% → 3.500 | 95% → 5.000 |

Từ chối giá trị không hữu hạn, Min ≥ Max, % ngoài 0–100, RPM bằng 0 hoặc ngoài giới hạn đã xác minh. Lấy mẫu thử mỗi giây, làm mượt tải CPU và giảm tốc từ từ để tránh dao động quanh ngưỡng. Khi tải CPU giảm mà máy còn nóng, bảo vệ nhiệt phải ưu tiên hơn công thức.

### Điều kiện mở điều khiển thật

- Đợt 4 chỉ đọc. Kiểm tra số quạt, cảm biến, giới hạn, chế độ Auto và độ mới của mẫu. Máy không quạt hoặc chưa xác minh chỉ hiển thị dữ liệu khả dụng.
- Đợt 5 dùng helper riêng với [SMAppService từ macOS 13](https://developer.apple.com/documentation/servicemanagement/smappservice) và XPC xác thực chữ ký ứng dụng. Chỉ cấp quyền cho thao tác quạt đã định nghĩa, kiểm tra lại giới hạn trong helper. Không chạy cả Aryber bằng quyền quản trị. Bản hiện tại ký ad-hoc và đặt macOS 10.15 trong `src-tauri/tauri.conf.json`. Giữ tính năng cũ trên hệ điều hành cũ, tách điều kiện ký và hỗ trợ của phần mới.
- Vòng điều khiển và giám sát chạy ngoài WebView. Luôn theo dõi trạng thái nhiệt độc lập với Focus. Khi nhiệt vượt ngưỡng bảo vệ đã kiểm chứng cho máy, mất mẫu, mất kết nối, sleep, thoát hoặc app ngừng gửi tín hiệu, trả quyền cho macOS và đọc lại chế độ để xác nhận. Cảnh báo rõ nếu chưa xác nhận được. Sau wake cần dữ liệu mới trước khi cho áp dụng lại.
- Chặn điều khiển nếu có xung đột với tiện ích quạt khác hoặc máy cần vô hiệu hóa bảo vệ hệ thống. Kiểm thử mất quyền, dừng cưỡng bức app, helper khởi động lại, cảm biến lỗi, GPU nóng trong khi % CPU thấp và cấu hình nhiều quạt. Chỉ mở ghi cho mẫu máy đã thử phục hồi thành công.

## 3. Project Cleaner chọn thư mục cần quét và bỏ qua

**Luồng sử dụng.** Sau khi chọn thư mục gốc, mở **Scan scope**. Mặc định quét toàn bộ như hiện nay. Người dùng có thể chuyển sang **Chỉ quét thư mục đã chọn**, đánh dấu nhiều nhánh và loại trừ nhánh con. Cây thư mục có trạng thái chọn một phần, chỉ tải con khi mở nhánh. Ô tìm theo tên hoặc đường dẫn tương đối chạy nền, trả dần kết quả và có thể hủy. Hiển thị đường dẫn đầy đủ tương đối để phân biệt các thư mục trùng tên.

Ví dụ chọn gốc `Projects`, chỉ quét `AppA` và `AppB`, bỏ qua `AppA/archive`. Trước khi chạy, tóm tắt **2 nhánh được quét · 1 nhánh bỏ qua** và cho phép bỏ từng quy tắc. `AppA/archive-old` vẫn thuộc phạm vi. `AppC` không được quét. Rescan giữ lựa chọn, đổi gốc xóa phạm vi cũ. Chế độ chọn riêng mà chưa chọn gì sẽ khóa **Run scan**.

**Thay đổi tại** [CleanerPage.tsx](../../src/pages/CleanerPage.tsx) và [cleaner.rs](../../src-tauri/src/cleaner.rs).

1. Thêm `list_subdirectories` và `search_directories`. Ràng buộc mọi truy vấn trong gốc đã chọn. Dùng đường dẫn theo thành phần, từ chối thoát gốc, symlink và đường dẫn không thể xác thực. Tôn trọng quy tắc hiện có về việc không duyệt sâu vào `.git` và `node_modules`.
2. Gửi `root, mode, includes, excludes, patterns` khi bắt đầu. Rust tạo phiên quét, chuẩn hóa các nhánh chồng lặp và ưu tiên loại trừ trước khi so khớp pattern hoặc đọc nội dung. Gốc quét và gốc nhánh được chọn là ranh giới, không phải ứng viên xóa.
3. Nếu thư mục khớp chứa nhánh được bảo vệ, loại thư mục cha khỏi kết quả xóa và chỉ tìm các mục khớp độc lập trong phần được phép. Ví dụ `build/keep` được bảo vệ thì không đề xuất xóa `build`, vẫn có thể đề xuất `build/debug.log` nếu bật `*.log`. Không tự biến mọi file còn lại thành rác.
4. Thay `delete_items(paths)` bằng `delete_items(scanId, itemIds)`. Rust chỉ chấp nhận mục đã tìm thấy của phiên hợp lệ, kiểm tra lại ranh giới, quy tắc bỏ qua, danh tính file và từng thành phần đường dẫn ngay lúc xóa. Nếu cây đã thay đổi không thể xác minh, từ chối và yêu cầu quét lại. Giữ hộp xác nhận xóa vĩnh viễn.
5. Cố định phạm vi và pattern cho từng phiên. Khi sửa cấu hình từ Overview hoặc Cleaner, đánh dấu kết quả cũ hết hiệu lực và yêu cầu quét lại trước khi xóa. Báo các nhánh thiếu quyền đọc để tránh hiểu nhầm rằng đã quét hết.

**Nghiệm thu.** Kiểm thử trên cây tạm với nhánh trùng tên, tiền tố giống nhau, thư mục cha khớp, nhánh lồng nhiều cấp, đổi symlink sau quét, phiên cũ và thư mục thiếu quyền. Dùng **Select all** rồi xóa trên dữ liệu thử. Xác nhận các file được bảo vệ còn nguyên và không được tính vào dung lượng dọn.

## 4. Quản lý hàng loạt tag pattern

[ScanCategories](../../src/components/molecules/ScanCategories.tsx) đã bật và tắt được nhóm mặc định. [PatternEditor](../../src/components/molecules/PatternEditor.tsx) hiện chỉ có nút × cho từng tag. Bổ sung ngay trong hộp **Scan patterns** để xử lý cả tag tự thêm.

| Thao tác | Kết quả |
| --- | --- |
| Bấm tag, **Select all**, **Deselect all** | Đổi lựa chọn tạm thời, hiện số tag đã chọn. Khi đang lọc, ghi rõ **Select all visible** và chỉ chọn kết quả hiện ra |
| **Remove selected** hoặc phím Delete khi danh sách có focus | Gỡ các tag đang chọn khỏi bản nháp. Không bắt phím lúc gõ vào ô tìm kiếm hoặc thêm tag |
| **Clear all** | Xóa nhanh cả tag mặc định và tùy chỉnh trong bản nháp, ghi rõ tổng số và cho **Undo** |
| **Restore defaults** | Khôi phục 19 pattern mặc định từ [patterns.ts](../../src/config/patterns.ts) |
| **Done** hoặc **Cancel** | Áp dụng một lần cho cả Overview và Cleaner hoặc hủy toàn bộ chỉnh sửa |

Giữ nút ×, hỗ trợ dán nhiều dòng, loại trùng và giữ cú pháp tên chính xác hoặc `*.log`. Từ chối `*` đứng riêng vì hiện tại hậu tố rỗng sẽ khớp mọi tên. Khi không còn pattern thì vô hiệu hóa quét. Giữ thời hạn cấu hình trong phiên ứng dụng như hiện tại.

**Nghiệm thu.** Thử xóa 19 tag chỉ bằng **Clear all → Done**, hoàn tác, lọc rồi xóa đúng nhóm hiển thị, giữ tag tự thêm khi tắt nhóm mặc định và kiểm tra hai màn hình luôn đồng bộ. Việc xóa tag không tác động lên file.

## 5. Tăng tốc nạp file và hiển thị kết quả quét

### Metadata Inspector

- [InspectorPage.tsx](../../src/pages/InspectorPage.tsx) gửi yêu cầu cho từng file ngay khi thêm. [lib.rs](../../src-tauri/src/lib.rs) đang dùng lệnh đồng bộ trên luồng chính theo [cơ chế của Tauri](https://v2.tauri.app/develop/calling-rust/#async-commands). Chuyển đọc và lưu sang lệnh bất đồng bộ, đưa xử lý chặn vào `spawn_blocking`. Thử giới hạn hai tác vụ đọc đồng thời, giảm còn một với file lớn, ưu tiên file đang mở.
- Thêm mã yêu cầu cho mỗi lần nạp. Bỏ tác vụ đang chờ khi gỡ file, bỏ qua phản hồi cũ khi Refetch hoặc lưu. Giữ giới hạn số file và đọc lại bản đã lưu để kiểm tra.
- [image.rs](../../src-tauri/src/metadata/image.rs) đọc toàn bộ ảnh, sao chép buffer cho bộ phân tích và phân tích lại JPEG. Dùng chung vùng nhớ và kết quả phân tích. Đo riêng EXIF, XMP và C2PA. Nếu xác minh nguồn gốc tốn nhiều thời gian, hiển thị metadata cơ bản trước, ghi rõ phần đang kiểm tra và giữ nguyên kết quả xác minh cuối cùng.

### Project Cleaner

- Rust hiện duyệt và sắp xếp toàn bộ cây trước khi gửi từng mục. Chuyển sang gửi theo lô qua [Tauri Channel](https://v2.tauri.app/develop/calling-rust/#channels), thử 100 mục hoặc 50 ms tùy điều kiện đến trước. Mọi lô, kết quả dung lượng và tín hiệu hoàn tất phải thuộc đúng phiên. Nút **Stop** hủy cả duyệt cây và hàng đợi đo dung lượng.
- Hiện mỗi mục gọi một tiến trình `du -sh`, tối đa sáu yêu cầu từ giao diện cùng lúc. Đo thử phương án lấy số block đã cấp phát trực tiếp cho file thường và tính dung lượng thư mục theo nhóm trong Rust với số tác vụ giới hạn. Đối chiếu với `du` trên file thưa, hard link và lỗi quyền. Gửi số byte hoặc trạng thái chưa biết, chỉ định dạng khi hiển thị.
- Giữ danh sách ảo hiện có trong [ScanResultsList](../../src/components/organisms/ScanResultsList.tsx). Gom cập nhật theo ID, hạn chế sắp xếp và vẽ lại Size Map khi dung lượng về liên tục. Tách trạng thái đã duyệt xong và đã đo xong.

### Cách đo và tiêu chí đề xuất

Đo bản release trước và sau trên cùng máy và ổ đĩa. Ghi riêng lần đầu và trung vị của 5 lần chạy lại. Đây là mục tiêu ban đầu, chưa có kết quả đo.

| Bộ dữ liệu thử | Chỉ số theo dõi | Mục tiêu |
| --- | --- | --- |
| 10 file hỗn hợp gồm ảnh có và không có C2PA, PDF, Office và video | Thời gian đến metadata đầu tiên, hoàn tất cả lô, độ trễ thao tác | Giảm ít nhất 30% thời gian chờ file đầu tiên, độ trễ thao tác p95 dưới 100 ms |
| 10 ảnh lớn cùng định dạng | Bộ nhớ đỉnh của tiến trình, thời gian hoàn tất, kết quả metadata | Giảm ít nhất 20% bộ nhớ đỉnh, không mất trường hoặc cảnh báo |
| Cây 100.000 mục, 5.000 kết quả, có mục khớp gần gốc | Thời gian đến lô đầu, tổng thời gian, số tiến trình `du`, thời gian hủy | Lô đầu trong 1 giây trên SSD thử nghiệm, dừng cập nhật trong 500 ms sau khi hủy |

Đối chiếu tập kết quả, dung lượng và metadata với bản trước trên cùng phạm vi. Kiểm tra riêng thả file liên tiếp, gỡ file khi đang tải, Rescan liên tục và đổi trang. Trước khi phát hành chạy `cargo test --manifest-path src-tauri/Cargo.toml`, `yarn tsc --noEmit`, `yarn build`, kiểm thử Swift và chạy thử ứng dụng đóng gói trên macOS. Cập nhật hướng dẫn sử dụng khi từng đợt được phát hành.

## Kết quả kiểm tra khi triển khai ngày 26/12/2026

- Cleaner và Inspector qua 8 kiểm thử Rust. Bài đo riêng trên MacBookPro16,2 dùng cây tạm 100 thư mục, mỗi thư mục có 1.000 file rỗng và 50 file khớp. Một lượt chạy debug cho 5.000 kết quả trong 50 lô, lô đầu sau 21,4 ms, kết thúc duyệt sau 740,9 ms. Phép đo chỉ bao gồm backend, không tính tạo và dọn dữ liệu, IPC hay vẽ giao diện. Chạy lại bằng `cargo test --manifest-path src-tauri/Cargo.toml --lib benchmark_batch_latency -- --ignored --nocapture`.
- Kiểm tra giao diện với dữ liệu mô phỏng gồm chỉnh hàng loạt pattern, Undo, lọc và dán tag, chọn nhánh và bỏ qua thư mục, ba lựa chọn Focus, lưu và nạp lại đường cong. Chưa có số đo đối chiếu trước và sau về RAM hoặc độ trễ Inspector.
- `./scripts/test-native.sh --read-only` kiểm tra chính sách màn hình, đường cong và dịch vụ quạt giả lập. Máy thật đọc được hai màn hình ngoài, hai quạt, cảm biến CPU, GPU tích hợp và tải CPU. Không đổi cấu hình phần cứng trong kiểm thử.
- Cần kiểm tra khóa máy thực tế với dock, cách phục hồi màn hình và [điều khiển quạt trong bản ký riêng](../../src-tauri/native/README.md). Bản thông thường chỉ hỗ trợ giám sát, xem trước và lưu đường cong quạt.
