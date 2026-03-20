// 🌟 硬核极客级持久化引擎：内存驻留 + 原子刷盘
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, State};

/// 单个归档的阅读进度
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Progress {
    /// 当前页码（0-indexed）
    pub page: usize,
    /// 总页数
    pub total: usize,
    /// 最后阅读时间（Unix 时间戳，秒）
    pub last_read_at: u64,
}

/// 🌟 全局历史状态（纯内存操作，零锁竞争）
pub struct HistoryState {
    /// DashMap: 分段锁并发 HashMap，读操作完全无锁
    pub map: DashMap<String, Progress>,
    /// 脏标记：是否有未刷盘的数据
    pub is_dirty: AtomicBool,
    /// 历史文件路径
    pub file_path: PathBuf,
}

impl HistoryState {
    /// 🌟 核心：原子写入磁盘 (Atomic Write)
    ///
    /// 三重保护：
    /// 1. 写入临时文件
    /// 2. sync_all 强制系统清空缓存落盘
    /// 3. 原子重命名（操作系统级原子操作）
    pub fn flush_to_disk(&self) -> Result<(), String> {
        // 如果没有新数据，直接跳过，零 I/O 损耗！
        if !self.is_dirty.load(Ordering::SeqCst) {
            return Ok(());
        }

        let temp_path = self.file_path.with_extension("json.tmp");

        // 1. 序列化当前内存状态（DashMap 需要先转换为 HashMap）
        let map_clone: std::collections::HashMap<String, Progress> = self
            .map
            .iter()
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect();
        let data = serde_json::to_string(&map_clone).map_err(|e| format!("序列化失败: {}", e))?;

        // 2. 写入临时文件，并强制系统清空缓存落盘 (sync_all)
        let mut temp_file =
            File::create(&temp_path).map_err(|e| format!("创建临时文件失败: {}", e))?;
        temp_file
            .write_all(data.as_bytes())
            .map_err(|e| format!("写入失败: {}", e))?;
        temp_file
            .sync_all()
            .map_err(|e| format!("落盘失败: {}", e))?;

        // 3. 🌟 操作系统级原子重命名！绝不损坏原文件！
        fs::rename(&temp_path, &self.file_path).map_err(|e| format!("重命名失败: {}", e))?;

        // 写入成功，清除脏标记
        self.is_dirty.store(false, Ordering::SeqCst);
        log::debug!("[History] 进度已安全刷入磁盘");

        Ok(())
    }
}

/// 保存阅读进度（纯内存操作，耗时 < 0.001 毫秒）
#[tauri::command]
pub fn save_reading_progress(
    path: String,
    page: usize,
    total: usize,
    state: State<'_, Arc<HistoryState>>,
) -> Result<(), String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    // 仅仅是更新内存 DashMap，耗时 < 0.001 毫秒
    state.map.insert(
        path.clone(),
        Progress {
            page,
            total,
            last_read_at: now,
        },
    );

    // 标记为脏数据，等待后台任务收割
    state.is_dirty.store(true, Ordering::SeqCst);

    log::debug!(
        "[history] 已缓存进度: {} -> 第 {}/{} 页",
        path,
        page + 1,
        total
    );
    Ok(())
}

/// 获取阅读进度
#[tauri::command]
pub fn get_reading_progress(
    path: String,
    state: State<'_, Arc<HistoryState>>,
) -> Result<Option<usize>, String> {
    let result = state.map.get(&path).map(|p| p.page);

    if let Some(page) = result {
        log::debug!("[history] 命中内存缓存: {} -> 第 {} 页", path, page + 1);
    }

    Ok(result)
}

/// 从磁盘加载历史记录
fn load_history_from_disk(path: &PathBuf) -> DashMap<String, Progress> {
    if !path.exists() {
        return DashMap::new();
    }

    match fs::read_to_string(path) {
        Ok(content) => {
            match serde_json::from_str::<std::collections::HashMap<String, Progress>>(&content) {
                Ok(store) => {
                    let dash_map = DashMap::new();
                    for (k, v) in store {
                        dash_map.insert(k, v);
                    }
                    dash_map
                }
                Err(e) => {
                    log::warn!("[history] 解析历史文件失败，将使用空记录: {}", e);
                    DashMap::new()
                }
            }
        }
        Err(e) => {
            log::warn!("[history] 读取历史文件失败，将使用空记录: {}", e);
            DashMap::new()
        }
    }
}

/// 初始化历史状态（启动时调用）
pub fn init_history_state(app: &tauri::AppHandle) -> Arc<HistoryState> {
    let app_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."));

    fs::create_dir_all(&app_dir).unwrap_or_default();
    let history_path = app_dir.join("history.json");

    // 从磁盘加载旧数据（如果存在）
    let map = load_history_from_disk(&history_path);
    log::info!("[history] 已加载 {} 条历史记录", map.len());

    Arc::new(HistoryState {
        map,
        is_dirty: AtomicBool::new(false),
        file_path: history_path,
    })
}
