# Baseline hiệu năng Windows

| Chỉ số | Phase 4 đã đối chiếu CSV | TestKit 2.0 do người dùng báo |
| --- | ---: | ---: |
| Private Bytes median idle | 81,48 MiB | 76,62 MiB |
| Private Working Set idle | 51,07 MiB | 45,23 MiB |
| CPU idle toàn máy | 0,3685% | khoảng 0,0176% |
| CPU thu nhỏ | Không dùng Real Usage để đối chiếu idle | khoảng 0,0036% |
| CPU ở khay | Chưa có ca vào khay đủ điều kiện | khoảng 0,0127% |
| Cửa sổ đầu tiên | 38–108 ms ở các lượt mở thành công | khoảng 37 ms |
| Thoát có kiểm soát | Ba timeout trong Full và Comparison | hai lần thành công |

Bảy ZIP hiện có ghi TestKit 1.0.0 và tổng cộng 892 mẫu. Chưa có bản gốc AI_HANDOFF_ALL.zip TestKit 2.0 trong workspace của phiên này. Cột phải là số do người dùng cung cấp, chưa đối chiếu mốc thời gian, chế độ nguồn, scope, SHA ứng dụng và cách tổng hợp. Giữ kết quả đăng nhập riêng với idle chưa đăng nhập, production riêng với fixture và Working Set riêng với Private Bytes. [Dữ liệu Phase 4 đã đối chiếu](docs/lite/phase-5-6.md)

Đo Standard trên cùng máy và cùng điều kiện nguồn/màn hình trước khi chọn tối ưu. Với RAM sau đăng nhập, dùng tài khoản thử nghiệm và giữ từng giai đoạn logged-in idle, post-media idle và post-call idle đủ dài. Mốc cửa sổ đầu tiên không xác minh trạng thái tương tác hay sẵn sàng sau đăng nhập.
