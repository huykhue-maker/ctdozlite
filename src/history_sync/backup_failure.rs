//! Privacy boundary for V1 failures. Neither the UI nor the event log gets
//! the underlying HTTP, filesystem, parser or SQLite error text.

use crate::lifecycle_diagnostics::Event;

/// The failing step and, where relevant, the number of rows already committed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupFailure {
    Download,
    Decrypt,
    Directory,
    Decompress,
    Staging,
    Mapping(usize),
    Conversation(usize),
    Storage(usize),
}

impl BackupFailure {
    /// Only fixed, allowlisted event codes may reach the runtime log.
    pub fn event(self) -> Event {
        match self {
            Self::Download => Event::SyncV1DownloadFailed,
            Self::Decrypt => Event::SyncV1DecryptFailed,
            Self::Directory => Event::SyncV1DirectoryFailed,
            Self::Decompress => Event::SyncV1DecompressFailed,
            Self::Staging => Event::SyncV1StagingFailed,
            Self::Mapping(_) => Event::SyncV1MappingFailed,
            Self::Conversation(_) => Event::SyncV1ConversationFailed,
            Self::Storage(_) => Event::SyncV1StorageFailed,
        }
    }

    /// Count committed inserts even if a later batch failed.
    pub fn inserted(self) -> usize {
        match self {
            Self::Mapping(n) | Self::Conversation(n) | Self::Storage(n) => n,
            _ => 0,
        }
    }
}

impl std::fmt::Display for BackupFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::Download => "Không tải được gói đồng bộ V1.",
            Self::Decrypt => "Không giải mã được gói đồng bộ V1.",
            Self::Directory => "Không đọc được phần đầu hoặc danh mục gói V1.",
            Self::Decompress => "Dữ liệu XZ của gói V1 bị thiếu hoặc không hợp lệ.",
            Self::Staging => "Không tạo được dữ liệu tạm để đọc gói V1.",
            Self::Mapping(_) => "Không ghép được tất cả hội thoại trong gói V1.",
            Self::Conversation(_) => "Không đọc được đầy đủ dữ liệu hội thoại trong gói V1.",
            Self::Storage(_) => "Không ghi hoặc nạp lại được lịch sử V1 trong SQLite.",
        };
        f.write_str(message)?;
        if self.inserted() > 0 {
            write!(f, " Đã lưu {} tin mới.", self.inserted())?;
        }
        Ok(())
    }
}

impl std::error::Error for BackupFailure {}
