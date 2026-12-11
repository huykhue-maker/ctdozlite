# Bàn giao kiểm toán độc lập

Nhánh `review/independent` lấy mốc `f2eb1b567060f5c3262f24cc24bc6af1172feab2` từ `lite/implementation`. Các commit vá và commit workflow độc lập để người phát triển chọn tích hợp theo thứ tự phù hợp. [Kết quả và bằng chứng](INDEPENDENT_REVIEW.md)

| Commit | Nội dung |
| --- | --- |
| `c9ff571` | Workflow GitHub Actions, bộ lập kế hoạch theo diff và test planner |
| `0fec916` | Đề xuất rollback khi lưu snapshot SQLite lỗi, kèm regression |
| `338f549` | Đề xuất lọc peak RAM theo độ phủ tiến trình, kèm regression |

## Kích hoạt trên nhánh sản phẩm

Workflow đã được đưa lên `review/independent`. GitHub dùng file workflow ở commit nhận push. Vì vậy `lite/implementation` bắt đầu được kiểm tra khi commit workflow có mặt trên nhánh đó. Chủ nhánh có thể cherry-pick riêng commit tự động hóa, giải quyết xung đột nếu có và push theo quy trình nhánh sản phẩm.

```bash
git fetch origin review/independent
git switch lite/implementation
git cherry-pick c9ff571
# Kiểm tra diff trước khi chủ nhánh push lite/implementation.
```

Kiểm tra Actions của repository và tìm **Independent Rust audit** ở SHA được push. Workflow cần quyền đọc nội dung repo và quyền mặc định của GitHub để upload artifact. Nếu chính sách repo vô hiệu Actions hoặc chặn một action được ghim, chủ repo cần bật GitHub Actions hoặc cho phép các action tương ứng. Tuỳ chọn Run workflow trên web phụ thuộc vào việc GitHub đăng ký file workflow từ nhánh mặc định. Push hợp lệ vào hai nhánh đã cấu hình là đường kích hoạt chính. [Lịch sử kiểm toán tự động](https://github.com/huykhue-maker/ctdozlite/actions/workflows/independent-audit.yml)

Lượt GitHub đầu tại `c9ff571` thành công. CI đã xác minh tải công cụ theo SHA-256, quét cả hai lockfile, chạy invariant và test planner, sau đó upload báo cáo. Phần cài toolchain và build được bỏ qua vì push chỉ đưa vào cơ chế audit. [Lượt kiểm chứng](https://github.com/huykhue-maker/ctdozlite/actions/runs/48816095002) · [Artifact theo SHA](https://github.com/huykhue-maker/ctdozlite/actions/runs/48816095002/artifacts/16537999724)

## Phạm vi và tiết kiệm phút

- Kế hoạch dùng toàn bộ khoảng `before..head` của push. Push docs vẫn qua kiểm tra khoảng diff và invariant nhưng bỏ cài Rust và build. Mô-đun đã ánh xạ chạy nhóm regression liên quan. Thay đổi Cargo, vendor hoặc mô-đun chia sẻ chưa ánh xạ dùng fallback rộng. Push thiếu base kiểm tra cả hai edition và TestKit.
- Kiểm tra dependency chạy khi lockfile, manifest hoặc cơ chế audit thay đổi. Mỗi lượt liên quan ghi SHA của RustSec DB, dùng công cụ tải từ release đã ghim checksum. Phát hiện mới từ RustSec trong thời gian lockfile đứng yên cần lượt full có chủ đích. Lượt mặc định bỏ kiểm tra yanked.
- Native Windows build đã nằm trong pipeline sản phẩm. Audit dùng runner Linux với cache Cargo theo workspace và thêm cross-check MSVC cho TestKit khi cần. Không có cron, polling, tác vụ tự commit hoặc bước kích hoạt workflow khác.
- Mỗi lượt lưu `audit.json`, `plan.json`, `SUMMARY.md` theo SHA và attempt. Báo cáo giữ exit code, tên test, rule và mã chẩn đoán Rust khi có. Dữ liệu phản hồi, command log thô và đoạn mã lỗi không được đưa vào artifact.
- **P0** yêu cầu xử lý ngay khi invariant nhận diện tệp nhạy cảm được theo dõi. **P1** là regression, advisory vulnerability hoặc lỗi quy tắc session. **P2** là lỗi lint/build static, invariant chung hoặc setup audit. **P3** là cảnh báo, định dạng hoặc dấu hiệu cần dọn. Đây là mức điều phối, cần triage chuyên sâu nếu bằng chứng chưa đủ.

## Chạy lại cục bộ

Dùng Rust 1.100.1 theo [hướng dẫn Cloud](docs/lite/CODEX_CLOUD.md) và thay `BASE_SHA` bằng SHA trước push. Script `plan` in các cờ scope vào GitHub Outputs khi chạy trong Actions. Script `run` từ chối kế hoạch của checkout sai SHA. Nếu kế hoạch có RustSec, truyền binary cargo-audit đã kiểm checksum và bản clone DB.

```bash
python3 -m unittest discover -s tests -p test_independent_audit.py
python3 scripts/independent_audit.py plan --base BASE_SHA --plan /tmp/nhevio-audit-plan.json
python3 scripts/independent_audit.py run --plan /tmp/nhevio-audit-plan.json --report /tmp/nhevio-audit \
  --audit-binary cargo-audit --advisory-db /path/to/advisory-db
```

Khi triage, đọc run của đúng SHA. Ưu tiên P0/P1 và các vấn đề kiến trúc cần suy luận ở báo cáo. Hai bản vá minh họa là cherry-pick riêng, không phải điều kiện để bật pipeline.
