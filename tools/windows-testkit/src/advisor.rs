//! Turn observed counters into hypotheses and repeatable A/B checks.

use serde_json::Value;
use std::fmt::Write;

pub(crate) fn recommendations(hardware: &Value, measurements: &Value) -> String {
    let mut report = String::from("# Đề xuất tối ưu\n\nƯu tiên theo dữ liệu của lượt đo này. Mỗi thay đổi cần phép thử lặp cùng cấu hình.\n");
    if let Some(bytes) = measurements["idle_private_growth_bytes"].as_i64() {
        let _ = write!(report, "\n## Cache và bộ nhớ idle · ưu tiên cao\n\n- Căn cứ. Private Bytes trong pha idle thay đổi {bytes} byte.\n- Giả thuyết. Giới hạn cache ảnh hoặc rút ngắn vòng đời dữ liệu sau khi đóng media.\n- Lợi ích kỳ vọng. Giảm peak và phần bộ nhớ giữ lại khi chạy nền.\n- Rủi ro. Tăng giải mã lại, I/O và độ trễ khi mở lại.\n- Kiểm chứng. Chạy ba lượt Quick và Full, so peak, độ dốc idle và pha sau media.\n");
    }
    let classes = hardware["hybrid_classes"]["value"]["classes"].as_array();
    let idle = measurements["phases"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["phase"] == "idle");
    if let Some(p95) = idle.and_then(|p| p["cpu_machine"]["p95"].as_f64()) {
        let class_count =
            classes.map_or_else(|| "N/A".to_string(), |groups| groups.len().to_string());
        let _ = write!(report, "\n## Scheduler và polling · ưu tiên cao\n\n- Căn cứ. CPU idle P95 {p95:.3}% toàn máy, {class_count} lớp hiệu suất CPU được Windows báo cáo.\n- Giả thuyết. Giảm wakeup idle qua render theo sự kiện, backoff polling và thử giới hạn worker theo workload.\n- Lợi ích kỳ vọng. Giảm CPU nền và tranh chấp trên hệ thống hybrid.\n- Rủi ro. Tăng độ trễ nhận tin, khôi phục hoặc giải mã ảnh.\n- Kiểm chứng. Đo A/B idle và tray cùng thời lượng, rồi kiểm tra độ trễ nhận tin bằng tài khoản thử nghiệm.\n");
    }
    for candidate in hardware["media_benchmark"]["candidates"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let Some(backend) = candidate["backend"]
            .as_str()
            .filter(|name| ["QSV", "D3D11VA", "Media Foundation"].contains(name))
        else {
            continue;
        };
        let operation = match candidate["operation"].as_str() {
            Some("encode") => "mã hóa",
            Some("decode") => "giải mã",
            _ => continue,
        };
        let _ = write!(report, "\n## {backend} cho {operation} · ưu tiên trung bình\n\n- Căn cứ. Fixture H.264 xử lý đủ frame, throughput đạt mức phần mềm với CPU time thấp hơn trong lượt đo.\n- Giả thuyết. Ưu tiên thử backend này cho đúng tác vụ và cấu hình đã đo.\n- Lợi ích kỳ vọng. Hạ tải CPU lúc gọi video.\n- Rủi ro. Tăng tải GPU, độ trễ khởi động hoặc mức xả pin.\n- Kiểm chứng. Lặp fixture và cuộc gọi thử nghiệm trên máy đích. So frame, CPU, GPU và mức xả hệ thống trước khi đổi mặc định.\n");
    }
    let storage = &hardware["storage_probe"]["value"];
    if let Some(ms) = storage["write_and_flush_ms"].as_f64() {
        let _ = write!(report, "\n## SQLite và I/O · ưu tiên khảo sát\n\n- Căn cứ. Fixture ghi và flush 1 MiB mất {ms:.2} ms, gồm overhead filesystem.\n- Giả thuyết. Thử gom transaction và cân chỉnh cache SQLite khi Full cho thấy I/O trùng các đoạn khựng.\n- Lợi ích kỳ vọng. Hạn chế độ trễ do ghi lẻ.\n- Rủi ro. Cache lớn tăng commit, batching kéo dài thời gian chờ lưu.\n- Kiểm chứng. So thời gian đọc/truy vấn fixture, disk throughput và peak Private Bytes trước/sau.\n");
    }
    if hardware["simd"]["value"]["avx2"] == true {
        report.push_str("\n## SIMD và compiler · ưu tiên thấp\n\n- Căn cứ. Windows và CPU hỗ trợ AVX2 theo runtime detection.\n- Giả thuyết. Thử runtime dispatch cho đoạn xử lý ảnh hoặc media mà profiler xác nhận đang tốn CPU.\n- Lợi ích kỳ vọng. Tăng throughput ở đoạn xử lý nóng.\n- Rủi ro. Hạ xung khi vector hóa, thay đổi độ trễ hoặc lỗi tương thích trên CPU khác.\n- Kiểm chứng. Đo A/B cùng fixture, giữ target portable x64 và chạy fixture trên CPU không có AVX2.\n");
    }
    if let Some(rate) = hardware["battery_test"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|row| {
            (row["client"] == "lite" && row["reliability"] == "measurement_qualified")
                .then(|| row["mean_discharge_mw"].as_f64())
                .flatten()
        })
    {
        let _ = write!(report, "\n## Chế độ nền khi dùng pin · ưu tiên khảo sát\n\n- Căn cứ. Lượt Lite ghi {rate:.0} mW trung bình ở phạm vi toàn hệ thống.\n- Giả thuyết. Giảm tần suất công việc không khẩn cấp khi chạy nền.\n- Lợi ích kỳ vọng. Giảm mức xả hệ thống dưới cùng workload.\n- Rủi ro. Chậm thông báo hoặc đồng bộ lại khi bật màn hình.\n- Kiểm chứng. So baseline hệ thống và hai bản Lite với màn hình, nguồn điện và tải nền tương đương.\n");
    }
    if !report.contains("## ") {
        report.push_str("\nChưa có nguồn đo đủ để đưa ra đề xuất theo máy. Thu một lượt Quick và một lượt Media hoặc Full tùy mục tiêu.\n");
    }
    report
}
