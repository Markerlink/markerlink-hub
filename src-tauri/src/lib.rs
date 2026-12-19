use tauri_plugin_opener::OpenerExt;
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub category: String,
    pub latest_version: String,
    pub download_url: String,
    pub changelog: String,
    pub accent_color: String,
    pub status_tag: String, // "released", "coming_soon"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppCardView {
    pub entry: AppEntry,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub update_available: bool,
    pub binary_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HubConfig {
    pub manifest_url: String,
}

impl Default for HubConfig {
    fn default() -> Self {
        Self {
            // Сюда можно вставить ссылку на raw catalog.json из вашего GitHub репозитория
            manifest_url: String::new(),
        }
    }
}

fn hub_root_dir() -> PathBuf {
    if let Some(base) = BaseDirs::new() {
        let dir = base.data_local_dir().join("markerlink-hub");
        let _ = fs::create_dir_all(dir.join("apps"));
        dir
    } else {
        PathBuf::from(".markerlink-hub")
    }
}

fn default_catalog() -> Vec<AppEntry> {
    vec![
        AppEntry {
            id: "fluxwire".into(),
            name: "FluxWire".into(),
            tagline: "Мультистрим-чат, OBS-оверлей, донаты и TTS".into(),
            description: "Единый чат для 10 платформ (Twitch, YouTube, VK Video Live, Kick, Trovo, GoodGame и др.), 7TV-смайлы, 5 сервисов донатов, баллы канала, кастомные алерты, 20 тем и системная озвучка.".into(),
            category: "Стриминг".into(),
            latest_version: "0.1.0".into(),
            download_url: "".into(),
            changelog: "• Поддержка 10 стриминговых платформ и 5 сервисов донатов\n• Отдельное окно чата с магнитной стыковкой вровень\n• 20 тем оформления и ручная палитра цветов\n• Системный TTS на 4 голоса (мужские и женские)".into(),
            accent_color: "#38bdf8".into(),
            status_tag: "released".into(),
        },
        AppEntry {
            id: "next-app-slot".into(),
            name: "Следующий проект".into(),
            tagline: "Слот для вашей новой программы".into(),
            description: "Добавьте новую запись в catalog.json (локальный или на GitHub), укажите версию и ссылку на бинарник — программа автоматически появится здесь с кнопкой установки и обновления.".into(),
            category: "В разработке".into(),
            latest_version: "0.0.1".into(),
            download_url: "".into(),
            changelog: "Ожидается первый релиз.".into(),
            accent_color: "#a855f7".into(),
            status_tag: "coming_soon".into(),
        },
    ]
}

fn ensure_local_catalog() -> Vec<AppEntry> {
    let root = hub_root_dir();
    let cat_path = root.join("catalog.json");
    if !cat_path.exists() {
        let def = default_catalog();
        if let Ok(json) = serde_json::to_string_pretty(&def) {
            let _ = fs::write(&cat_path, json);
        }
        return def;
    }
    fs::read_to_string(&cat_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<AppEntry>>(&s).ok())
        .unwrap_or_else(default_catalog)
}

fn load_hub_config() -> HubConfig {
    let path = hub_root_dir().join("hub_config.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<HubConfig>(&s).ok())
        .unwrap_or_default()
}

fn save_hub_config_file(cfg: &HubConfig) {
    let path = hub_root_dir().join("hub_config.json");
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

#[tauri::command]
async fn get_hub_config() -> Result<HubConfig, String> {
    Ok(load_hub_config())
}

#[tauri::command]
async fn save_hub_config(manifest_url: String) -> Result<(), String> {
    let cfg = HubConfig {
        manifest_url: manifest_url.trim().to_string(),
    };
    save_hub_config_file(&cfg);
    Ok(())
}

#[tauri::command]
async fn fetch_apps_catalog() -> Result<Vec<AppCardView>, String> {
    let cfg = load_hub_config();
    let mut entries = ensure_local_catalog();

    // Если указан URL удалённого манифеста (например, на GitHub), обновляем каталог с сервера
    if !cfg.manifest_url.is_empty() {
        if let Ok(resp) = reqwest::get(&cfg.manifest_url).await {
            if resp.status().is_success() {
                if let Ok(remote_entries) = resp.json::<Vec<AppEntry>>().await {
                    if !remote_entries.is_empty() {
                        entries = remote_entries;
                        let cat_path = hub_root_dir().join("catalog.json");
                        if let Ok(json) = serde_json::to_string_pretty(&entries) {
                            let _ = fs::write(cat_path, json);
                        }
                    }
                }
            }
        }
    }

    let root = hub_root_dir();
    let mut result = Vec::new();

    for entry in entries {
        let app_dir = root.join("apps").join(&entry.id);
        let bin_path = app_dir.join(&entry.id);
        let ver_path = app_dir.join("version.txt");

        let installed = bin_path.exists();
        let installed_version = if installed {
            fs::read_to_string(&ver_path)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .or_else(|| Some("0.1.0".into()))
        } else {
            None
        };

        let update_available = match &installed_version {
            Some(cur) => cur.trim() != entry.latest_version.trim() && !entry.download_url.is_empty(),
            None => false,
        };

        result.push(AppCardView {
            entry,
            installed,
            installed_version,
            update_available,
            binary_path: bin_path.to_string_lossy().to_string(),
        });
    }

    Ok(result)
}

#[tauri::command]
async fn install_or_update_app(entry: AppEntry) -> Result<String, String> {
    if entry.download_url.trim().is_empty() {
        return Err("Для этого приложения не указан download_url в catalog.json".into());
    }

    let app_dir = hub_root_dir().join("apps").join(&entry.id);
    fs::create_dir_all(&app_dir).map_err(|e| format!("Ошибка создания папки: {}", e))?;

    let bin_path = app_dir.join(&entry.id);
    let tmp_path = app_dir.join(format!("{}.tmp", entry.id));

    let resp = reqwest::get(entry.download_url.trim())
        .await
        .map_err(|e| format!("Ошибка сети при скачивании: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Сервер вернул статус {}", resp.status()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения файла: {}", e))?;

    fs::write(&tmp_path, &bytes).map_err(|e| format!("Ошибка записи файла: {}", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&tmp_path)
            .map_err(|e| e.to_string())?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&tmp_path, perms).map_err(|e| e.to_string())?;
    }

    fs::rename(&tmp_path, &bin_path).map_err(|e| format!("Ошибка замены бинарника: {}", e))?;
    fs::write(app_dir.join("version.txt"), entry.latest_version.trim())
        .map_err(|e| format!("Ошибка записи версии: {}", e))?;

    Ok(format!("{} обновлён до версии {}", entry.name, entry.latest_version))
}

#[tauri::command]
async fn launch_app(app_id: String) -> Result<String, String> {
    let bin_path = hub_root_dir().join("apps").join(&app_id).join(&app_id);
    if !bin_path.exists() {
        return Err(format!("Исполняемый файл не найден: {:?}", bin_path));
    }

    let mut cmd = Command::new(&bin_path);
    cmd.env("WEBKIT_DISABLE_DMABUF_RENDERER", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    cmd.spawn()
        .map_err(|e| format!("Не удалось запустить {}: {}", app_id, e))?;

    Ok(format!("Запущено: {}", app_id))
}

#[tauri::command]
async fn add_custom_catalog_app(
    id: String,
    name: String,
    tagline: String,
    description: String,
    latest_version: String,
    download_url: String,
    accent_color: String,
) -> Result<(), String> {
    let clean_id = id.trim().to_lowercase().replace(' ', "-");
    if clean_id.is_empty() || name.trim().is_empty() {
        return Err("ID и название обязательны".into());
    }

    let mut entries = ensure_local_catalog();
    entries.retain(|e| e.id != clean_id);
    entries.push(AppEntry {
        id: clean_id,
        name: name.trim().to_string(),
        tagline: tagline.trim().to_string(),
        description: description.trim().to_string(),
        category: "Программа".into(),
        latest_version: if latest_version.trim().is_empty() { "0.1.0".into() } else { latest_version.trim().to_string() },
        download_url: download_url.trim().to_string(),
        changelog: "Добавлено в каталог MarkerLink Hub.".into(),
        accent_color: if accent_color.trim().is_empty() { "#38bdf8".into() } else { accent_color.trim().to_string() },
        status_tag: "released".into(),
    });

    let cat_path = hub_root_dir().join("catalog.json");
    let json = serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?;
    fs::write(cat_path, json).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn hub_install_app(app_id: String, url: String, version: String) -> Result<String, String> {
    let clean_id = app_id.trim();
    if clean_id.is_empty() {
        return Err("Не указан app_id".into());
    }
    if url.trim().is_empty() {
        return Err("Не указан URL для установки".into());
    }

    let entry = AppEntry {
        id: clean_id.to_string(),
        name: clean_id.to_string(),
        tagline: String::new(),
        description: String::new(),
        category: "Программа".into(),
        latest_version: if version.trim().is_empty() {
            "latest".into()
        } else {
            version.trim().to_string()
        },
        download_url: url.trim().to_string(),
        changelog: String::new(),
        accent_color: "#38bdf8".into(),
        status_tag: "released".into(),
    };

    install_or_update_app(entry).await
}

#[tauri::command]
async fn uninstall_app(app_id: String) -> Result<String, String> {
    let clean_id = app_id.trim();
    if clean_id.is_empty() || clean_id.contains('/') || clean_id.contains("..") {
        return Err("Некорректный app_id".into());
    }

    let app_dir = hub_root_dir().join("apps").join(clean_id);
    if !app_dir.exists() {
        return Ok(format!("{} уже удалён", clean_id));
    }

    fs::remove_dir_all(&app_dir)
        .map_err(|e| format!("Ошибка удаления {}: {}", clean_id, e))?;

    Ok(format!("Удалено: {}", clean_id))
}

#[tauri::command]
fn open_external_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Некорректная ссылка".into());
    }
    if app.opener().open_url(&url, None::<&str>).is_ok() {
        return Ok(());
    }
    Command::new("distrobox-host-exec")
        .args(["xdg-open", &url])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .or_else(|_| {
            Command::new("xdg-open")
                .arg(&url)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        })
        .map_err(|e| format!("Не удалось открыть браузер: {}", e))?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_hub_config,
            save_hub_config,
            fetch_apps_catalog,
            install_or_update_app,
            hub_install_app,
            uninstall_app,
            launch_app,
            add_custom_catalog_app,
            open_external_url
        ])
        .run(tauri::generate_context!())
        .expect("Ошибка запуска MarkerLink Hub");
}
