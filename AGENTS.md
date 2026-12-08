# Правила проекта и память для ИИ-агентов (`w1zardz/goxlr-utility`)

Обязательно прочитать этот файл перед любыми изменениями кода, конфигов, CI или деплоем.

## 1. Статус форка и граница с upstream

- Этот репозиторий (`https://github.com/w1zardz/goxlr-utility`) — публичный MIT-форк [`GoXLR-on-Linux/goxlr-utility`](https://github.com/GoXLR-on-Linux/goxlr-utility) (`upstream`), сфокусированный на производительности, стабильности USB/KVM, безопасности и качестве Windows-демона (при сохранении совместимости со всеми 11 крейтами workspace, `goxlr-utility-ui`, `goxlr-client` и `MSI DeskSwitch`).
- **Жёсткий запрет на PR/issue в upstream с участием ИИ:** в `GoXLR-on-Linux/goxlr-utility` действует строгий `AI_POLICY.md`, запрещающий код и тексты, созданные с участием ИИ. **НИКОГДА** не открывать PR и не писать комментарии от ИИ в репозиториях организации `GoXLR-on-Linux`. Всю разработку вести в `w1zardz/goxlr-utility`, сохраняя лицензию `MIT` и атрибуцию оригинальных авторов.
- **Приватность и гигиена публичного репозитория:**
  - Никогда не коммитить личные пути с именем пользователя Windows/macOS, реальные серийные номера устройств, токены, логи, `.env`, дампы и временные файлы. В тестах использовать только фиктивные serial (например, `S190900000ABC`).
  - В коммитах, коде и описаниях **ноль публичного ИИ-авторства** и служебных трейлеров ИИ (репозиторий публичный). Автор коммитов — только `w1zardz`.
  - Коммитить строго явными путями (`git add -- <paths>`, `git commit -m "..." -- <paths>`).

## 2. Архитектура и граница ядерного драйвера Windows

- **Workspace (11 крейтов):** `usb`, `daemon`, `audio`, `launcher`, `client`, `ipc`, `types`, `profile`, `initialiser`, `scribbles`, `defaults`.
- **Ядерный драйвер (`goxlr_audio.sys 5.57.0.26390`):** закрытый проприетарный WHQL-подписанный драйвер Thesycon TUSBAudio (`goxlr_audioapi_x64.dll`, интерфейс `{024D0372-641F-4B7B-8140-F4DFE458C982}`).
  - Не патчить/не переподписывать `.sys` и не включать Windows Test Signing Mode (ломает античиты и ослабляет защиту ядра).
  - Каноническая стабильная версия драйвера для продакшна — **`5.57.0`** (ветка `5.68` относится к бета-прошивке с переименованием `Broadcast Stream Mix` → `Stream Mix 1/2`, ломающей существующие сцены OBS).
  - Стабильность USB под KVM (монитор/хаб) обеспечивается отключением `USB Selective Suspend` во всех схемах питания Windows и `MSPower_DeviceEnable = False` на xHCI Root Hub и USB-хабах цепочки GoXLR.

## 3. Жёсткие инварианты безопасности, памяти и производительности (не ломать!)

### 3.1. Windows USB / FFI (`usb/src/device/tusb/`)
- **Ноль UB в FFI (`tusbaudio.rs`):**
  - Никогда не передавать `&vec as *const _ as *mut u8` (это указатель на 24-байтовый заголовок `Vec` на стеке!) — использовать `[0_u8; N]` / `vec![0_u8; N]` и `.as_mut_ptr()`.
  - Всегда проверять границы `read_len <= buffer.len()` перед чтением ответа драйвера.
  - В `CM_Get_Device_Interface_List_SizeA` передавать `&mut length` типа `u32` (никогда не кастовать неизменяемый `&u64` в `*mut u32`).
  - Разбор `REG_MULTI_SZ` (`parse_multi_sz_interfaces`) обязан останавливаться на первом двойном NUL (`\0\0`) и сравнивать полный отсортированный список путей интерфейсов, а не только их количество — иначе быстрый KVM-переподхват (`1 → 1`) не вызывает `detect_devices()`.
  - Все Win32 `HANDLE` (`CreateEventA`) и хэндлы TUSBAudio (`DeviceHandle`) обязаны освобождаться через RAII `Drop` (`EventHandleGuard`, `DeviceHandle::drop`).
- **Ноль busy-spin и безопасный тёплый перезапуск (`device.rs`):**
  - В `await_data()` и `await_ready()` запрещены циклы `try_recv()` без сна. Использовать `std::sync::mpsc::sync_channel` + `recv_timeout(1s)` + `Mutex::get_mut()` (нулевая стоимость доступа, 0% CPU в ожидании).
  - В `event_loop` отправка в `data_read` обязана быть неблокирующей (`try_send` с обработкой `Full` и `Disconnected`), чтобы поток уведомлений не мог зависнуть в deadlock.
  - Перед полной инициализацией вендор-интерфейса (`read_response(0, 0, 0, 24)` + soft reset) проверять `is_device_initialised()` через `Command::ResetCommandIndex`: при тёплом перезапуске демона пропускать переинициализацию аудио, чтобы Windows не рвала 8 аудиоустройств GoXLR у OBS/Discord/браузера. Проверять длину ответа USB и в release-сборке (не только `debug_assert!`).

### 3.2. Потоки, таймеры и фоновая нагрузка (`daemon/`, `audio/`, `launcher/`)
- **Проверка официального `GoXLR App` (`daemon/src/platform/windows.rs`):**
  - **Запрещено** вызывать `sysinfo::ProcessRefreshKind::everything()` в периодическом таймере (открывает все процессы Windows и сжигает ~10% ядра в простое).
  - Использовать нативный Win32 `CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)` с zero-alloc UTF-16 сравнением, запущенный в `tokio::task::spawn_blocking` не чаще 1 раза в 5 секунд.
- **Ограничение пулов потоков:**
  - `daemon/src/main.rs`: `#[tokio::main(worker_threads = 2)]`.
  - `daemon/src/servers/http_server.rs`: `.workers(2)` и не держать `app_data.write().await` вокруг отправки команд в `usb_tx`.
  - `launcher/src/main.rs`: `#[tokio::main(flavor = "current_thread")]`, `ProcessRefreshKind::nothing()`, проброс CLI-аргументов (`--config` и др.) при запуске `goxlr-daemon.exe`.
- **Таймеры, подключение устройств и diffing:**
  - `daemon/src/primary_worker.rs`: открывать и идентифицировать устройство (`from_device` + USB handshake) через `tokio::task::spawn_blocking` с прогрессивным retry (`1s → 2s → 5s → 10s`) и буферизацией `early_input`, не блокируя HTTP/WS/IPC при переключении KVM; пропускать `serde_json::to_value` + `json_patch::diff`, когда `broadcast_tx.receiver_count() == 0`; чистить истёкшие записи `ignore_list`; использовать адаптивный `update_sleep` (`50 мс` при нажатых кнопках/активном сэмплере, `250 мс` в простое).
  - `daemon/src/tray/windows.rs`: одиночный таймер `250 мс` с `KillTimer`, вызов `DestroyIcon` после `Shell_NotifyIconW`, `NIM_DELETE` без декодирования PNG и `WTSUnRegisterSessionNotification` в `WM_DESTROY`.
- **Аудио, файлы, снапшоты и профили (`audio/`, `profile/`, `daemon/`):**
  - Все сохранения профилей, микрофонных профилей и `settings.json` обязаны идти через `goxlr_profile_loader::atomic::atomic_write` (уникальный `.tmp` + `sync_all()` + один атомарный `rename`, без предварительного `remove_file`), с автобэкапом `settings.json.bak` и версионными снапшотами (`daemon/src/snapshots.rs`, 20 последних копий).
  - Валидировать имена профилей/mic-профилей/пресетов через `validate_file_stem` (без `..`/`/`/`\`), не менять `self.name` до успешного сохранения.
  - Не размещать крупные аудио-буферы (`768 КБ` и т.п.) на стеке потока — использовать `Box<[f32]>` (`cpal_record.rs`).
  - Не переаллоцировать буферы ресемплера на каждый чанк (`cpal_playback.rs`, использовать `as_chunks::<2>().0`).
  - В `audio/src/recorder.rs`: ограничивать float-сэмплы перед конвертацией в signed 24-bit (`to_i24`) и удалять `producer_id` через RAII `ProducerGuard` на любом выходе.
  - Не терять `restart_track` на границе `stop_sample`, EOF и во время `audio_output.flush()` (`player.rs`, баг `#273`); не паниковать через `.unwrap()` при чтении файла или закрытии WASAPI-потока.
  - Обновлять `self.encoder_states` при любой записи энкодера в железо и выставлять `state_updated = true` при удержании кнопки (`device.rs`, баг `#270` / PR `#271`).
  - В `daemon/src/files.rs`: экранировать метасимволы через `glob::Pattern::escape`, не паниковать на `.unwrap()` при обходе и блокировать `..`/абсолютные пути в `find_file_in_path`.

### 3.3. Безопасность локального HTTP, WebSocket и IPC API
- `daemon/src/servers/pipe_security.rs` + `ipc_server.rs`: на Windows именованный канал `\\.\pipe\goxlr.socket` обязан создаваться с SDDL `D:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;GA;;;{SID})` (доступ только текущему пользователю и SYSTEM, запрет сети и других локальных аккаунтов).
- `daemon/src/servers/http_server.rs`: проверять заголовок `Origin` на `/api/websocket`, `/api/command` и `/firmware-upload/{serial}` (разрешать отсутствие `Origin` для нативных клиентов вроде `DeskSwitch`/`goxlr-client`, `file://` для локальных Stream Deck-плагинов, точный loopback `localhost`/`127.0.0.1`/`[::1]`/`tauri.localhost`, и same-host при `0.0.0.0`; `null` и чужие домены резать `403 Forbidden`). В `websocket()` всегда завершать задачу при `None`/`Err` из `msg_stream.next()` и держать `.shutdown_timeout(2)`.
- `daemon/src/events.rs` и `primary_worker.rs`: `SetActivatorPath` и `EventTriggers::Activate` разрешают только бинарник UI-обёртки (`goxlr-utility-ui` / `goxlr-utility-ui.exe`, разбор имени через `rsplit(['/', '\\'])`) без лишних аргументов — блокировка RCE через HTTP или подмену `settings.json`. Не допускать `return` из `spawn_usb_handler` на ошибке валидации команды (`RecoverDefaults`).
- `/firmware-upload/{serial}` и `firmware_update.rs`: валидировать `serial` (только ASCII буквы/цифры/`-`/`_`, без path traversal `..`/`/`/`\`), ограничивать размер файла (`64 МБ`), удалять временный файл при ошибке записи/переполнении и всегда требовать явное подтверждение (`UpdateState::Pause`) для пользовательского локального файла прошивки (если не `force`).
- `/files/samples/{sample}`: обрабатывать ошибки `fs::read` без `.unwrap()`.

### 3.4. macOS 26 Tahoe CoreAudio и кроссплатформенный CI (Rust 1.100+)
- `daemon/src/platform/macos/core_audio.rs`: сохранять существующий поиск через `IOAudioEngine` (VID/PID) и fallback на CoreAudio HAL (`get_goxlr_core_audio_devices` + `is_physical_goxlr`) для user-space USB audio драйвера macOS Tahoe (`usbaudiod`), принимающий только физический USB `TC-Helicon` `GoXLR` / `GoXLR Mini` и исключающий агрегаты (`AGGREGATE_PREFIX` / `LEGACY_PREFIX`); не ломать юнит-тесты `tahoe_tests`.
- В `.github/workflows/build.yml` для `windows-latest` перед `cargo check --all-features` создавать `target/debug/examples` и `target/debug/build/examples` (обход бага `build.rs` крейта `tolk-sys 0.2.2` с новым layout Cargo).

## 4. Обязательные проверки перед коммитом и установкой

1. Форматирование: `cargo fmt --all -- --check`
2. Юнит-тесты Rust: `cargo test --workspace`
3. Строгий Clippy: `cargo clippy --all-targets --all-features -- -D warnings`
4. Тесты мониторинга экосистемы: `python -m unittest discover -s scripts -p "test_*.py"`
5. Релизная сборка (`[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`):
   `cargo build --release --all-features -p goxlr-daemon -p goxlr-launcher`
6. **Живая проверка на Windows (разделять unit-тесты и живое железо!):**
   - Перед заменой бинарников в `%LOCALAPPDATA%\Programs\GoXLR Utility` всегда проверять наличие бэкапа предыдущей рабочей версии.
   - Останавливать старый демон через `{"Daemon":"StopDaemon"}`, копировать собранные бинарники, сверять SHA-256.
   - Запускать `goxlr-daemon.exe --config "%USERPROFILE%\.deskswitch\GoXLR-Utility\settings.json"` в интерактивной сессии (вне Job Object оболочки агента, например через одноразовую задачу Task Scheduler) и в **отдельной** команде подтверждать:
     - процесс выжил,
     - `http://127.0.0.1:14564/api/get-devices` возвращает микшер и активные профили,
     - живой USB `SetVolume` отрабатывает за единицы миллисекунд,
     - `goxlr-launcher.exe` открывает/фокусирует нативное окно `goxlr-utility-ui.exe` (0 новых процессов браузера),
     - 10-секундный замер простоя: CPU < 1% одного ядра (~20–30 мс на 5 с), потоки ≤ 22, Private RAM ≤ 12 МБ, `DeskSwitch` без ошибок.

## 5. Мониторинг экосистемы GoXLR (форки, конкуренты, драйверы, прошивки)

- Конфигурация источников: `scripts/ecosystem-watchlist.json`.
- Скрипт мониторинга (stdlib Python 3, без внешних зависимостей): `scripts/monitor_ecosystem.py`.
- Локальный запуск на Windows: `powershell -ExecutionPolicy Bypass -File scripts/Monitor-GoXlrEcosystem.ps1`.
- Автоматический запуск в CI: `.github/workflows/ecosystem-monitor.yml` (ежедневно по cron и вручную через `workflow_dispatch`).
- Артефакты отчёта: `docs/ecosystem-status.json`, `docs/ECOSYSTEM-REPORT.md` и полный срез всех форков [`docs/FORKS-AUDIT.md`](docs/FORKS-AUDIT.md).
- Монитор обязан проверять **все страницы форков и не-дефолтные ветки** (`inspect_non_default_branches: true`), чтобы не пропускать форки, ведущие разработку в feature-ветках/PR (`7ejal`, `Yolo-TM`, `kajusnau`, `takashiski`, `AnthonyFuller`).
- **Регламент разбора находок мониторинга:**
  1. Новые коммиты/релизы в `upstream` (`GoXLR-on-Linux/goxlr-utility`): проверить `git fetch upstream`, оценить применимость и смержить/перенести без регрессий наших инвариантов.
  2. Новые коммиты в активных форках и конкурентных репозиториях (`SlopXLR`, `goxlr-excellent`, `GoXLR-Reviveware`, `NovaXLR`, `MyNamesEMurray`, `powange/goxlr-desk`, `nichtlegacy`, `sg448`, `pipeweaver`): проверять суть проблемы в нашем собственном коде; **не копировать слепо** чужой код без проверки лицензии и воспроизведения дефекта — перепроверять первопричину, писать чистый минимальный фикс с тестами и проверять совместимость с `DeskSwitch` и `goxlr-utility-ui`.
  3. Обновления драйверов / `UpdateManifest_v3.xml`: фиксировать изменения версий/хешей в отчёте; на бета-ветку драйвера/прошивки (`5.68` / `1.5.x`) автоматически не переходить, пока не подтверждена полная совместимость аудиоканалов OBS.
